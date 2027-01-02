//! Cards made from the highlights of a note, and the list of highlighted words across notes.
//!
//! A card is keyed by the folded text of its highlight (`ph-<note id>-<hash>`), so the same word
//! highlighted twice in a note has one card, and asking again never makes a second one. The folded
//! text is kept in the highlight's row (`card_key`), so a card stays its highlight's card after the
//! highlight's text is edited. None of this reaches an export, search or the MCP server.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::db::add_revision;
use crate::format::{Item, invisible};
use crate::highlight_notes::{MAX_HIGHLIGHT_NOTES_PER_NOTE, require_note};
use crate::highlights::{Marker, formula_at, parse_markers, repeated_ids};
use crate::items::{edit_batch, validate};
use crate::{Db, Error, Result};

/// Most cards one `create_highlight_cards` call can add.
pub const MAX_HIGHLIGHT_CARDS: usize = 500;
/// Most highlighted words one page of `highlight_words` holds.
pub const MAX_WORDS_PER_PAGE: usize = 500;
/// The longest text of a highlight a page of words carries, in characters.
pub const MAX_WORD_CHARS: usize = 200;

/// A card to make from a highlight: the highlight's id in the text, and the two sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightCard {
    pub id: String,
    pub front: String,
    pub back: String,
}

/// What `create_highlight_cards` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightCards {
    pub added: usize,
    pub skipped: usize,
}

/// The text of a highlight cut into its inline formulas (`true`) and the rest. An escaped `\$` and a
/// `$$` start no formula.
fn split_formulas(inner: &str) -> Vec<(bool, String)> {
    let s: Vec<char> = inner.chars().collect();
    let mut out = Vec::new();
    let (mut from, mut i) = (0, 0);
    while i < s.len() {
        if s[i] == '\\' || (s[i] == '$' && s.get(i + 1) == Some(&'$')) {
            i += 2;
            continue;
        }
        let end = (s[i] == '$').then(|| formula_at(&s, i)).flatten();
        let Some(end) = end else {
            i += 1;
            continue;
        };
        if i > from {
            out.push((false, s[from..i].iter().collect()));
        }
        out.push((true, s[i..end].iter().collect()));
        (from, i) = (end, end);
    }
    if from < s.len() {
        out.push((false, s[from..].iter().collect()));
    }
    out
}

/// A stretch of text outside formulas without the inline formatting marks and escapes.
fn unmarked(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    let mut chars = part.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '*' | '~' => {}
            other => out.push(other),
        }
    }
    out
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of a highlight as a person reads it: without the inline formatting marks and escapes,
/// with its formulas as they are written.
pub fn highlight_text(inner: &str) -> String {
    let joined: String = split_formulas(inner)
        .into_iter()
        .map(|(tex, part)| if tex { part } else { unmarked(&part) })
        .collect();
    one_line(&joined)
}

/// The key a card is made under for a highlight's text: NFKC, lowercase, one kind of apostrophe and
/// hyphen, no invisible characters, one space. Formulas are not folded: `$X$` is not `$x$`. Two
/// highlights with the same folded text share a card.
pub fn fold_text(text: &str) -> String {
    let joined: String = split_formulas(text)
        .into_iter()
        .map(|(tex, part)| {
            if tex {
                part
            } else {
                fold_plain(&unmarked(&part))
            }
        })
        .collect();
    one_line(&joined)
}

fn fold_plain(part: &str) -> String {
    let folded: String = part
        .nfkc()
        .filter(|c| !invisible(*c))
        .map(|c| match c {
            '\u{2019}' | '\u{2018}' | '\u{02bc}' => '\'',
            '\u{2010}' | '\u{2011}' => '-',
            other => other,
        })
        .collect();
    folded.to_lowercase()
}

/// The text of a highlight for a page of words, at most [`MAX_WORD_CHARS`] long without splitting a
/// formula (a first formula longer than that is kept whole); the same stretch as it is written, for
/// a list that draws the formulas; and whether it was cut.
fn word_text(inner: &str) -> (String, String, bool) {
    let full = highlight_text(inner);
    if full.chars().count() <= MAX_WORD_CHARS {
        return (full, inner.to_string(), false);
    }
    let mut out = String::new();
    let mut source = String::new();
    let mut used = 0;
    for (tex, raw) in split_formulas(inner) {
        let part = if tex { raw.clone() } else { unmarked(&raw) };
        let size = part.chars().count();
        if used + size <= MAX_WORD_CHARS {
            out.push_str(&part);
            source.push_str(&raw);
            used += size;
            continue;
        }
        if !tex {
            out.extend(part.chars().take(MAX_WORD_CHARS - used));
            source.extend(raw.chars().take(MAX_WORD_CHARS - used));
        } else if out.trim().is_empty() {
            out.push_str(&part);
            source.push_str(&raw);
        }
        break;
    }
    (one_line(&out), one_line(&source), true)
}

/// The key of the card made from a highlight: stable forever, so asking again finds the same card.
pub fn card_key(item_id: i64, folded: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in folded.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("ph-{item_id}-{hash:016x}")
}

/// The topic and body of a note, refused for anything else.
fn note_body(conn: &rusqlite::Connection, item_id: i64) -> Result<(i64, String)> {
    crate::trash::refuse_trashed(conn, item_id)?;
    let found: Option<(i64, String)> = conn
        .query_row(
            "SELECT topic_id, content FROM live_items WHERE id = ?1 AND kind = 'note'",
            params![item_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((topic, content)) = found else {
        let id = item_id;
        return Err(Error::Rejected(format!(
            "item {id} does not exist or is not a note"
        )));
    };
    let value: serde_json::Value = serde_json::from_str(&content)?;
    let body = value.get("body").and_then(|b| b.as_str()).unwrap_or("");
    Ok((topic, body.to_string()))
}

/// The card keys kept for the highlights of a note, by id.
fn card_keys(conn: &rusqlite::Connection, item_id: i64) -> Result<HashMap<String, String>> {
    let mut statement = conn.prepare(
        "SELECT hid, card_key FROM highlight_notes WHERE item_id = ?1 AND card_key <> ''",
    )?;
    let rows = statement
        .query_map(params![item_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

/// The folded text a highlight's card is keyed by: the one kept when its card was made, else its text now.
fn folded_of(body: &str, marker: &Marker, kept: &HashMap<String, String>) -> String {
    match kept.get(&marker.id) {
        Some(key) if !marker.id.is_empty() => key.clone(),
        _ => fold_text(&body[marker.text_from..marker.text_to]),
    }
}

/// Keeps the folded text of a highlight's card in its row. A key already kept stays, unless
/// `replace` says its card is gone and the highlight now holds another word.
fn keep_card_key(
    tx: &Transaction,
    item_id: i64,
    id: &str,
    folded: &str,
    replace: bool,
) -> Result<()> {
    tx.execute(
        "INSERT INTO highlight_notes (item_id, hid, note, status, card_key) VALUES (?1, ?2, '', '', ?3)
         ON CONFLICT (item_id, hid) DO UPDATE
         SET card_key = CASE WHEN card_key = '' OR ?4 THEN excluded.card_key ELSE card_key END",
        params![item_id, id, folded, replace],
    )?;
    Ok(())
}

/// Whether a card with this key is in the topic.
fn card_exists(conn: &rusqlite::Connection, topic: i64, key: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM live_items WHERE topic_id = ?1 AND kind = 'card' AND key = ?2",
            params![topic, key],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// One highlight that carries a status or a note, with where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightWord {
    pub item_id: i64,
    pub topic_id: i64,
    pub title: String,
    /// Its number in the note's text (from 0, in reading order): what names it when it has no id.
    pub index: usize,
    /// The id it carries in the text: empty when it has none (it carries no data) or the text repeats it.
    pub id: String,
    pub text: String,
    /// `text` as it is written, for a list and a card front that draw the formulas.
    pub source: String,
    /// Whether `text` is not the whole highlight.
    pub cut: bool,
    pub note: String,
    pub status: String,
    /// Its card exists in the note's topic (a key kept for a card that is gone does not count).
    pub card: bool,
}

/// Where the next page of words starts: the note, and how many of its words were already given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordsCursor {
    pub item_id: i64,
    pub skip: usize,
}

/// A page of highlighted words, and where the next one starts (`None` at the end).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordsPage {
    pub words: Vec<HighlightWord>,
    pub next: Option<WordsCursor>,
}

impl Db {
    /// Makes a card for each highlight given, in the topic of the note, keyed by [`card_key`] of the
    /// highlight's folded text and tagged `phrase`. A highlight whose card exists is skipped, never
    /// changed, so asking twice is harmless and a card edited in the app is kept. The highlight must
    /// be in the note's stored text, and keeps the key of its card. The cards go through the same
    /// checks as any card, and all are added or none.
    pub fn create_highlight_cards(
        &mut self,
        item_id: i64,
        cards: &[HighlightCard],
        now: i64,
    ) -> Result<HighlightCards> {
        if cards.len() > MAX_HIGHLIGHT_CARDS {
            return Err(Error::Rejected(format!(
                "at most {MAX_HIGHLIGHT_CARDS} cards can be made at once"
            )));
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        let (topic, body) = note_body(&tx, item_id)?;
        let markers = parse_markers(&body);
        // Saving a note keeps each id on one marker; a body stored otherwise never keys a card by
        // the wrong word.
        let repeated = repeated_ids(&markers);
        let kept = card_keys(&tx, item_id)?;
        let mut batch = None;
        let mut report = HighlightCards {
            added: 0,
            skipped: 0,
        };
        for card in cards {
            let marker = markers
                .iter()
                .find(|m| !card.id.is_empty() && m.id == card.id)
                .ok_or_else(|| Error::Rejected("that highlight is not in this note".into()))?;
            if repeated.contains(card.id.as_str()) {
                return Err(Error::Rejected(
                    "that highlight is in this note more than once; edit the note and save it again"
                        .into(),
                ));
            }
            let mut folded = folded_of(&body, marker, &kept);
            // A kept key whose card is gone, on a highlight that now holds another word, is let go:
            // the new word gets its own card. While the card exists, a small edit keeps it.
            let current = fold_text(&body[marker.text_from..marker.text_to]);
            let replace =
                folded != current && !card_exists(&tx, topic, &card_key(item_id, &folded))?;
            if replace {
                folded = current;
            }
            if folded.is_empty() {
                return Err(Error::Rejected("that highlight is not in this note".into()));
            }
            let key = card_key(item_id, &folded);
            let item = Item::Card {
                key: Some(key.clone()),
                tags: vec!["phrase".into()],
                front: card.front.clone(),
                back: card.back.clone(),
            };
            let content = serde_json::to_string(&validate(&item, Some(key.clone()))?)?;
            let exists: Option<String> = tx
                .query_row(
                    "SELECT kind FROM live_items WHERE topic_id = ?1 AND key = ?2",
                    params![topic, key],
                    |r| r.get(0),
                )
                .optional()?;
            keep_card_key(&tx, item_id, &card.id, &folded, replace)?;
            match exists.as_deref() {
                Some("card") => {
                    report.skipped += 1;
                    continue;
                }
                Some(_) => {
                    return Err(Error::Rejected(
                        "the key of that card is taken by another item".into(),
                    ));
                }
                None => {}
            }
            let batch = match batch {
                Some(b) => b,
                None => *batch.insert(edit_batch(&tx, now)?),
            };
            let id = crate::trash::next_item_id(&tx)?;
            tx.execute(
                "INSERT INTO items (id, topic_id, kind, key, content, revision)
                 VALUES (?1, ?2, 'card', ?3, ?4, 1)",
                params![id, topic, key, content],
            )?;
            add_revision(&tx, id, 1, &content, batch)?;
            report.added += 1;
        }
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM highlight_notes WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if count as usize > MAX_HIGHLIGHT_NOTES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_HIGHLIGHT_NOTES_PER_NOTE} highlight notes"
            )));
        }
        tx.commit()?;
        Ok(report)
    }

    /// The highlights of a note's stored text whose card exists in the note's topic, by their number
    /// in the text (from 0, in reading order): by the key kept for it, or else by its text now (a
    /// kept key whose card is gone is let go the next time cards are made). One query, whatever the
    /// number of highlights.
    pub fn highlight_cards_made(&self, item_id: i64) -> Result<Vec<usize>> {
        let (topic, body) = note_body(&self.conn, item_id)?;
        let markers = parse_markers(&body);
        if markers.is_empty() {
            return Ok(Vec::new());
        }
        let kept = card_keys(&self.conn, item_id)?;
        // A repeated id is not trusted: each of its markers is looked up by its own text.
        let repeated = repeated_ids(&markers);
        let none = HashMap::new();
        let keys: Vec<[String; 2]> = markers
            .iter()
            .map(|m| {
                let kept = if repeated.contains(m.id.as_str()) {
                    &none
                } else {
                    &kept
                };
                [
                    card_key(item_id, &folded_of(&body, m, kept)),
                    card_key(item_id, &fold_text(&body[m.text_from..m.text_to])),
                ]
            })
            .collect();
        let mut found = self.conn.prepare(
            "SELECT key FROM live_items
             WHERE topic_id = ?1 AND kind = 'card' AND key IN (SELECT value FROM json_each(?2))",
        )?;
        let have: std::collections::HashSet<String> = found
            .query_map(
                params![topic, serde_json::to_string(&keys.concat())?],
                |r| r.get(0),
            )?
            .collect::<std::result::Result<_, _>>()?;
        Ok(keys
            .iter()
            .enumerate()
            .filter(|(_, pair)| pair.iter().any(|key| have.contains(key)))
            .map(|(i, _)| i)
            .collect())
    }

    /// Every highlight of the notes of a topic (or of all topics), with its text, note, status and
    /// card, in note order and then reading order: those that carry nothing are listed too, with
    /// an empty note and status. Only the notes whose text holds `==` are read, one page at a time:
    /// at most `limit` highlights ([`MAX_WORDS_PER_PAGE`] at most), and `next` says where the following page starts.
    /// A highlight whose id the text repeats is listed with no id, note or status: which one the
    /// kept data belongs to is unclear. A note kept for an id that is no longer in the text is
    /// not listed.
    pub fn highlight_words(
        &self,
        topic: Option<i64>,
        after: Option<WordsCursor>,
        limit: usize,
    ) -> Result<WordsPage> {
        let limit = limit.clamp(1, MAX_WORDS_PER_PAGE);
        let (start, mut skip) = after.map_or((0, 0), |c| (c.item_id, c.skip));
        let mut notes = self.conn.prepare(
            "SELECT id FROM live_items
             WHERE id >= ?1 AND kind = 'note' AND (?2 IS NULL OR topic_id = ?2)
               AND content LIKE '%==%'
             ORDER BY id",
        )?;
        // Read one note at a time, so a page that fills early never reads the notes after it.
        let ids = notes.query_map(params![start, topic], |r| r.get::<_, i64>(0))?;
        let mut rows = self.conn.prepare(
            "SELECT hid, note, status, card_key FROM highlight_notes WHERE item_id = ?1",
        )?;
        let mut words = Vec::new();
        for id in ids {
            let id = id?;
            if id != start {
                skip = 0;
            }
            let (topic_id, content): (i64, String) = self.conn.query_row(
                "SELECT topic_id, content FROM live_items WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let value: serde_json::Value = serde_json::from_str(&content)?;
            let body = value.get("body").and_then(|b| b.as_str()).unwrap_or("");
            let title = value.get("title").and_then(|b| b.as_str()).unwrap_or("");
            let kept: HashMap<String, (String, String, String)> = rows
                .query_map(params![id], |r| {
                    Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?)))
                })?
                .collect::<std::result::Result<_, _>>()?;
            let markers = parse_markers(body);
            // An id written on more than one marker is not listed: which word it belongs to is unclear.
            let repeated: std::collections::HashSet<String> = repeated_ids(&markers)
                .into_iter()
                .map(str::to_string)
                .collect();
            let listed = markers
                .into_iter()
                .enumerate()
                .map(|(index, m)| {
                    let data = if repeated.contains(&m.id) {
                        None
                    } else {
                        kept.get(&m.id).cloned()
                    };
                    (index, m, data.unwrap_or_default())
                })
                .skip(skip);
            for (taken, (index, m, (note, status, key))) in listed.enumerate() {
                if words.len() == limit {
                    return Ok(WordsPage {
                        words,
                        next: Some(WordsCursor {
                            item_id: id,
                            skip: skip + taken,
                        }),
                    });
                }
                let inner = &body[m.text_from..m.text_to];
                let (text, source, cut) = word_text(inner);
                // Made by the key kept for it, or by its text now (as `highlight_cards_made` does): two highlights
                // of one word share their card.
                let card = (!key.is_empty()
                    && card_exists(&self.conn, topic_id, &card_key(id, &key))?)
                    || card_exists(
                        &self.conn,
                        topic_id,
                        &card_key(id, &fold_text(&body[m.text_from..m.text_to])),
                    )?;
                words.push(HighlightWord {
                    item_id: id,
                    topic_id,
                    title: title.chars().take(MAX_WORD_CHARS).collect(),
                    index,
                    id: if repeated.contains(&m.id) {
                        String::new()
                    } else {
                        m.id
                    },
                    text,
                    source,
                    cut,
                    note,
                    status,
                    card,
                });
            }
        }
        Ok(WordsPage { words, next: None })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/notes/highlight_cards.rs"]
mod tests;
