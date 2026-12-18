//! Phrases a person marked as learned in a note, and the note's language.
//!
//! Like the learned flag, this is the user's own progress: it lives in its own tables, creates no
//! revision, is never exported and never reaches the import format or the MCP server. Phrases are
//! kept as text, not as positions, so editing the note or updating it by key leaves them alone; a
//! phrase that is no longer in the text simply matches nothing.

use rusqlite::{OptionalExtension, Transaction, params};
use unicode_normalization::UnicodeNormalization;

use crate::format::invisible;
use crate::{Db, Error, Result};

/// Longest phrase, in characters. There is no limit on words: a person can mark a whole sentence, and
/// words are not a unit in every language (Chinese and Japanese have no spaces).
pub const MAX_PHRASE_CHARS: usize = 200;
/// Most phrases one note can keep.
pub const MAX_PHRASES_PER_NOTE: usize = 2000;
/// Most phrases one call can change, so a request stays small.
pub const MAX_PHRASES_PER_CALL: usize = 500;
/// Longest language tag, in characters.
pub const MAX_LANG_CHARS: usize = 20;
/// Longest meaning of a phrase, in characters.
pub const MAX_MEANING_CHARS: usize = 500;

/// The colors a highlight can have, besides none (the empty text). The interface draws each one.
pub const COLORS: [&str; 6] = ["yellow", "green", "blue", "pink", "orange", "purple"];

/// The most places one phrase keeps when it does not repeat everywhere.
pub const MAX_PLACES_PER_PHRASE: usize = 200;
/// The most places a note keeps in all.
pub const MAX_PLACES_PER_NOTE: usize = 2000;
/// The most characters of context kept on each side of a place.
pub const MAX_CONTEXT_CHARS: usize = 64;

/// Most notes one `note_highlights_of` call can ask about.
pub const MAX_HIGHLIGHT_IDS: usize = 500;

/// A note with phrase highlights switched on, and its language, which is empty when none was set.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NoteHighlights {
    pub item_id: i64,
    pub lang: String,
}

/// The meaning to set for one marked phrase of a note.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PhraseMeaning {
    pub norm: String,
    pub meaning: String,
}

/// A marked phrase: as the person selected it, and the key it is kept under.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NotePhrase {
    pub shown: String,
    pub norm: String,
    /// The translation or meaning the person wrote, or empty.
    pub meaning: String,
    /// One of [`COLORS`], or empty for the default look.
    pub color: String,
    /// Where it is marked when it does not repeat everywhere. Empty: every place the text appears.
    pub places: Vec<PhrasePlace>,
}

/// One place of a phrase in a note: which match of the phrase it is (counted from 0, in reading
/// order) and the text around it, so it can be found again after the note was edited. The context
/// is kept as the interface made it; the core only limits it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PhrasePlace {
    pub nth: u32,
    pub before: String,
    pub after: String,
}

/// One highlight to remove: a whole phrase wherever it applies (`place` is `None`), or one place of it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Removal {
    pub norm: String,
    pub place: Option<PhrasePlace>,
}

/// What a removal took from one phrase, exactly, so `restore_phrases` can put it back: the phrase as it
/// was, and the places that went (all of them when `whole`, the phrase going with them).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RemovedPhrase {
    pub norm: String,
    pub shown: String,
    pub meaning: String,
    pub color: String,
    pub at: i64,
    pub places: Vec<PhrasePlace>,
    pub whole: bool,
}

/// What `restore_phrases` did: how many it put back, and how many it left because the note changed meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct RestoreReport {
    pub restored: usize,
    pub skipped: usize,
}

/// A stored place and what it should be from now on: the same place with its number and surroundings
/// brought up to date after the note was edited.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct PlaceUpdate {
    pub norm: String,
    pub old: PhrasePlace,
    pub new: PhrasePlace,
}

/// The key a phrase is stored under, so the same phrase typed in another form is one phrase:
/// compatibility forms folded (NFKC), lowercase, one kind of apostrophe and hyphen, invisible
/// characters dropped, any spacing as one space. The interface matches with the language of the
/// note, which can differ for a few letters (Turkish dotted i), so this is a storage key only.
pub fn normalize(phrase: &str) -> String {
    let folded: String = phrase
        .nfkc()
        .filter(|c| !invisible(*c))
        .map(|c| match c {
            '\u{2019}' | '\u{02bc}' => '\'',
            '\u{2010}' | '\u{2011}' => '-',
            other => other,
        })
        .collect();
    folded
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Checks one phrase and returns it as stored: NFC, spacing as one space.
fn clean(phrase: &str) -> Result<String> {
    let text: String = phrase.nfc().collect();
    if text.chars().any(|c| c.is_control() && !c.is_whitespace()) || text.chars().any(invisible) {
        return Err(Error::Rejected(
            "a phrase cannot contain control or invisible characters".into(),
        ));
    }
    if text.chars().any(|c| c == '\n' || c == '\r') {
        return Err(Error::Rejected("a phrase must be on one line".into()));
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars = text.chars().count();
    if chars == 0 || chars > MAX_PHRASE_CHARS {
        return Err(Error::Rejected(format!(
            "a phrase must have 1 to {MAX_PHRASE_CHARS} characters"
        )));
    }
    Ok(text)
}

/// Checks a meaning and returns it as stored: NFC, trimmed, on one line, within the limit.
fn clean_meaning(meaning: &str) -> Result<String> {
    let text: String = meaning.nfc().collect();
    if text.chars().any(|c| c.is_control()) || text.chars().any(invisible) {
        return Err(Error::Rejected(
            "a meaning cannot contain control or invisible characters".into(),
        ));
    }
    let text = text.trim();
    if text.chars().count() > MAX_MEANING_CHARS {
        return Err(Error::Rejected(format!(
            "a meaning has at most {MAX_MEANING_CHARS} characters"
        )));
    }
    Ok(text.to_string())
}

/// Checks the context of a place: no control characters, within the limit. Spacing is kept as given.
fn check_place(place: &PhrasePlace) -> Result<()> {
    for text in [&place.before, &place.after] {
        if text.chars().count() > MAX_CONTEXT_CHARS {
            return Err(Error::Rejected(format!(
                "the text around a place has at most {MAX_CONTEXT_CHARS} characters"
            )));
        }
        if text.chars().any(|c| c.is_control()) {
            return Err(Error::Rejected(
                "the text around a place cannot contain control characters".into(),
            ));
        }
    }
    Ok(())
}

fn check_lang(lang: &str) -> Result<()> {
    let ok = !lang.is_empty()
        && lang.chars().count() <= MAX_LANG_CHARS
        && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(Error::Rejected(format!(
            "a language tag has 1 to {MAX_LANG_CHARS} letters, digits or hyphens"
        )))
    }
}

fn require_note(tx: &Transaction, id: i64) -> Result<()> {
    let found: i64 = tx.query_row(
        "SELECT count(*) FROM items WHERE id = ?1 AND kind = 'note'",
        params![id],
        |r| r.get(0),
    )?;
    if found == 0 {
        return Err(Error::Rejected(format!(
            "item {id} does not exist or is not a note"
        )));
    }
    Ok(())
}

impl Db {
    /// Marks the phrases in a note everywhere they appear, or unmarks them with `mark` false. Marking a
    /// phrase that is already marked changes nothing: the time of the first mark, its note, color and
    /// places stay. All or nothing: any phrase that is not valid, a note that is full or an item that is
    /// not a note changes nothing.
    pub fn set_note_phrases(
        &mut self,
        item_id: i64,
        phrases: &[String],
        mark: bool,
        now: i64,
    ) -> Result<()> {
        if phrases.len() > MAX_PHRASES_PER_CALL {
            return Err(Error::Rejected(format!(
                "at most {MAX_PHRASES_PER_CALL} phrases can be changed at once"
            )));
        }
        let cleaned = phrases
            .iter()
            .map(|p| clean(p))
            .collect::<Result<Vec<_>>>()?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        for shown in cleaned {
            let norm = normalize(&shown);
            if norm.is_empty() {
                return Err(Error::Rejected("a phrase has nothing to match".into()));
            }
            if mark {
                tx.execute(
                    "INSERT INTO note_phrases (item_id, norm, shown, at)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (item_id, norm) DO NOTHING",
                    params![item_id, norm, shown, now],
                )?;
            } else {
                tx.execute(
                    "DELETE FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                    params![item_id, norm],
                )?;
            }
        }
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrases WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if count as usize > MAX_PHRASES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_PHRASES_PER_NOTE} phrases"
            )));
        }
        tx.commit()?;
        Ok(())
    }

    /// The phrases marked as learned in a note, oldest mark first.
    pub fn note_phrases(&self, item_id: i64) -> Result<Vec<NotePhrase>> {
        let mut statement = self.conn.prepare(
            "SELECT shown, norm, meaning, color FROM note_phrases WHERE item_id = ?1 ORDER BY at, norm",
        )?;
        let rows = statement.query_map(params![item_id], |r| {
            Ok(NotePhrase {
                shown: r.get(0)?,
                norm: r.get(1)?,
                meaning: r.get(2)?,
                color: r.get(3)?,
                places: Vec::new(),
            })
        })?;
        let mut phrases: Vec<NotePhrase> = rows.collect::<std::result::Result<_, _>>()?;
        // One query for every place of the note, in the order they were made.
        let mut statement = self.conn.prepare(
            "SELECT norm, nth, before, after FROM note_phrase_places WHERE item_id = ?1 ORDER BY rowid",
        )?;
        let places = statement.query_map(params![item_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                PhrasePlace {
                    nth: r.get(1)?,
                    before: r.get(2)?,
                    after: r.get(3)?,
                },
            ))
        })?;
        let index: std::collections::HashMap<String, usize> = phrases
            .iter()
            .enumerate()
            .map(|(i, p)| (p.norm.clone(), i))
            .collect();
        for place in places {
            let (norm, place) = place?;
            if let Some(&i) = index.get(&norm) {
                phrases[i].places.push(place);
            }
        }
        Ok(phrases)
    }

    /// Marks one place of a phrase, so the phrase is highlighted there and nowhere else. A phrase that
    /// is not marked yet is marked with this place alone; one that already has places gets another
    /// (its note, color and first time stay). A phrase that is marked everywhere
    /// is refused: change it with `set_phrase_scope`. All or nothing.
    pub fn add_phrase_place(
        &mut self,
        item_id: i64,
        phrase: &str,
        place: &PhrasePlace,
        now: i64,
    ) -> Result<()> {
        let shown = clean(phrase)?;
        let norm = normalize(&shown);
        if norm.is_empty() {
            return Err(Error::Rejected("a phrase has nothing to match".into()));
        }
        check_place(place)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        let existing: Option<i64> = tx
            .query_row(
                "SELECT (SELECT count(*) FROM note_phrase_places WHERE item_id = ?1 AND norm = ?2)
                 FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                params![item_id, norm],
                |r| r.get(0),
            )
            .optional()?;
        if existing == Some(0) {
            return Err(Error::Rejected(
                "this phrase is highlighted everywhere: change it to one place first".into(),
            ));
        }
        tx.execute(
            "INSERT INTO note_phrases (item_id, norm, shown, at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (item_id, norm) DO NOTHING",
            params![item_id, norm, shown, now],
        )?;
        // The same match marked again (an edit moved it) replaces its old anchor.
        tx.execute(
            "DELETE FROM note_phrase_places
             WHERE item_id = ?1 AND norm = ?2 AND nth = ?3 AND (before = ?4 OR after = ?5)",
            params![item_id, norm, place.nth, place.before, place.after],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO note_phrase_places (item_id, norm, nth, before, after)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![item_id, norm, place.nth, place.before, place.after],
        )?;
        let per_phrase: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrase_places WHERE item_id = ?1 AND norm = ?2",
            params![item_id, norm],
            |r| r.get(0),
        )?;
        if per_phrase as usize > MAX_PLACES_PER_PHRASE {
            return Err(Error::Rejected(format!(
                "a phrase can keep at most {MAX_PLACES_PER_PHRASE} places"
            )));
        }
        let per_note: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrase_places WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if per_note as usize > MAX_PLACES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_PLACES_PER_NOTE} places"
            )));
        }
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrases WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if count as usize > MAX_PHRASES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_PHRASES_PER_NOTE} phrases"
            )));
        }
        tx.commit()?;
        Ok(())
    }

    /// Takes one place off a phrase. The phrase goes with its last place (and its note with it): a
    /// phrase with places never turns into one that repeats everywhere. A place that is not there
    /// changes nothing.
    pub fn remove_phrase_place(
        &mut self,
        item_id: i64,
        norm: &str,
        place: &PhrasePlace,
    ) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let removed = tx.execute(
            "DELETE FROM note_phrase_places
             WHERE item_id = ?1 AND norm = ?2 AND nth = ?3 AND before = ?4 AND after = ?5",
            params![item_id, norm, place.nth, place.before, place.after],
        )?;
        if removed > 0 {
            tx.execute(
                "DELETE FROM note_phrases WHERE item_id = ?1 AND norm = ?2
                 AND NOT EXISTS (SELECT 1 FROM note_phrase_places WHERE item_id = ?1 AND norm = ?2)",
                params![item_id, norm],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Removes many highlights at once, all or none, and returns what it took so it can be put back with
    /// [`Db::restore_phrases`]. A `Removal` without a place takes the whole phrase (its places go with it);
    /// one with a place takes that place, and the phrase goes with its last place. A phrase or place that is
    /// not there is skipped. Refused, changing nothing: more than 500 items, a place of a phrase that is
    /// highlighted everywhere (it has none), and the same phrase removed whole and by place in one call.
    pub fn remove_highlights(
        &mut self,
        item_id: i64,
        items: &[Removal],
    ) -> Result<Vec<RemovedPhrase>> {
        if items.len() > MAX_PHRASES_PER_CALL {
            return Err(Error::Rejected(format!(
                "at most {MAX_PHRASES_PER_CALL} phrases can be changed at once"
            )));
        }
        let mut by_norm: std::collections::BTreeMap<&str, Vec<&Option<PhrasePlace>>> =
            Default::default();
        for item in items {
            by_norm
                .entry(item.norm.as_str())
                .or_default()
                .push(&item.place);
        }
        for places in by_norm.values() {
            if places.iter().any(|p| p.is_none()) && places.iter().any(|p| p.is_some()) {
                return Err(Error::Rejected(
                    "a phrase cannot be removed whole and by place in one call".into(),
                ));
            }
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        let mut removed = Vec::new();
        for (norm, wanted) in by_norm {
            let row: Option<(String, String, String, i64)> = tx
                .query_row(
                    "SELECT shown, meaning, color, at FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                    params![item_id, norm],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let Some((shown, meaning, color, at)) = row else {
                continue;
            };
            let mut statement = tx.prepare(
                "SELECT nth, before, after FROM note_phrase_places WHERE item_id = ?1 AND norm = ?2 ORDER BY rowid",
            )?;
            let all: Vec<PhrasePlace> = statement
                .query_map(params![item_id, norm], |r| {
                    Ok(PhrasePlace {
                        nth: r.get(0)?,
                        before: r.get(1)?,
                        after: r.get(2)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
            drop(statement);
            if wanted.iter().all(|p| p.is_none()) {
                tx.execute(
                    "DELETE FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                    params![item_id, norm],
                )?;
                removed.push(RemovedPhrase {
                    norm: norm.into(),
                    shown,
                    meaning,
                    color,
                    at,
                    places: all,
                    whole: true,
                });
                continue;
            }
            if all.is_empty() {
                return Err(Error::Rejected(
                    "this phrase is highlighted everywhere: change it to one place first".into(),
                ));
            }
            let mut taken = Vec::new();
            for place in wanted.into_iter().flatten() {
                let n = tx.execute(
                    "DELETE FROM note_phrase_places
                     WHERE item_id = ?1 AND norm = ?2 AND nth = ?3 AND before = ?4 AND after = ?5",
                    params![item_id, norm, place.nth, place.before, place.after],
                )?;
                if n > 0 && !taken.contains(place) {
                    taken.push(place.clone());
                }
            }
            if taken.is_empty() {
                continue;
            }
            let whole = taken.len() == all.len();
            if whole {
                tx.execute(
                    "DELETE FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                    params![item_id, norm],
                )?;
            }
            removed.push(RemovedPhrase {
                norm: norm.into(),
                shown,
                meaning,
                color,
                at,
                places: taken,
                whole,
            });
        }
        tx.commit()?;
        Ok(removed)
    }

    /// Puts back what [`Db::remove_highlights`] took, all or none: a phrase that was removed whole comes back as it
    /// was (its first time, note, color and places) unless the note has a phrase with that text again, which is
    /// left as it is; places that were taken from a phrase that still has places come back to it. A phrase that
    /// is gone, or is now highlighted everywhere, is skipped and counted. The limits are checked again.
    pub fn restore_phrases(
        &mut self,
        item_id: i64,
        removed: &[RemovedPhrase],
    ) -> Result<RestoreReport> {
        if removed.len() > MAX_PHRASES_PER_CALL {
            return Err(Error::Rejected(format!(
                "at most {MAX_PHRASES_PER_CALL} phrases can be changed at once"
            )));
        }
        // What is stored is the cleaned text, never the raw text of a snapshot the client sent back.
        let mut cleaned = Vec::with_capacity(removed.len());
        for r in removed {
            let shown = clean(&r.shown)?;
            if normalize(&shown) != r.norm {
                return Err(Error::Rejected("a phrase has nothing to match".into()));
            }
            let meaning = clean_meaning(&r.meaning)?;
            if !r.color.is_empty() && !COLORS.contains(&r.color.as_str()) {
                return Err(Error::Rejected("unknown highlight color".into()));
            }
            for place in &r.places {
                check_place(place)?;
            }
            cleaned.push((shown, meaning));
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        let mut report = RestoreReport {
            restored: 0,
            skipped: 0,
        };
        for (r, (shown, meaning)) in removed.iter().zip(&cleaned) {
            let count = |tx: &Transaction| -> Result<i64> {
                Ok(tx.query_row(
                    "SELECT count(*) FROM note_phrase_places WHERE item_id = ?1 AND norm = ?2",
                    params![item_id, r.norm],
                    |row| row.get(0),
                )?)
            };
            if r.whole {
                let added = tx.execute(
                    "INSERT INTO note_phrases (item_id, norm, shown, at, meaning, color)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT (item_id, norm) DO NOTHING",
                    params![item_id, r.norm, shown, r.at, meaning, r.color],
                )?;
                if added == 0 {
                    report.skipped += 1;
                    continue;
                }
            } else {
                let exists: i64 = tx.query_row(
                    "SELECT count(*) FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                    params![item_id, r.norm],
                    |row| row.get(0),
                )?;
                // The phrase is gone, or now applies everywhere: its places are not put back.
                if exists == 0 || count(&tx)? == 0 {
                    report.skipped += 1;
                    continue;
                }
            }
            for place in &r.places {
                tx.execute(
                    "INSERT OR IGNORE INTO note_phrase_places (item_id, norm, nth, before, after)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![item_id, r.norm, place.nth, place.before, place.after],
                )?;
            }
            if count(&tx)? as usize > MAX_PLACES_PER_PHRASE {
                return Err(Error::Rejected(format!(
                    "a phrase can keep at most {MAX_PLACES_PER_PHRASE} places"
                )));
            }
            report.restored += 1;
        }
        let places: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrase_places WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        let phrases: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrases WHERE item_id = ?1",
            params![item_id],
            |r| r.get(0),
        )?;
        if places as usize > MAX_PLACES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_PLACES_PER_NOTE} places"
            )));
        }
        if phrases as usize > MAX_PHRASES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_PHRASES_PER_NOTE} phrases"
            )));
        }
        tx.commit()?;
        Ok(report)
    }

    /// Brings stored places up to date: each `old` place of a phrase becomes its `new` one, all or none. A
    /// phrase or place that is not there, a new place that is not valid or one that would be a second copy of
    /// another place of the phrase changes nothing at all. It never adds or removes a place.
    pub fn reanchor_places(&mut self, item_id: i64, updates: &[PlaceUpdate]) -> Result<()> {
        if updates.len() > MAX_PLACES_PER_NOTE {
            return Err(Error::Rejected(format!(
                "a note can keep at most {MAX_PLACES_PER_NOTE} places"
            )));
        }
        for update in updates {
            check_place(&update.new)?;
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for update in updates {
            if update.old == update.new {
                continue;
            }
            let changed = tx.execute(
                "UPDATE note_phrase_places SET nth = ?6, before = ?7, after = ?8
                 WHERE item_id = ?1 AND norm = ?2 AND nth = ?3 AND before = ?4 AND after = ?5",
                params![
                    item_id,
                    update.norm,
                    update.old.nth,
                    update.old.before,
                    update.old.after,
                    update.new.nth,
                    update.new.before,
                    update.new.after
                ],
            );
            match changed {
                Ok(1) => {}
                // The place is not there, or the new one is already another place of the phrase.
                Ok(_)
                | Err(rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error {
                        code: rusqlite::ErrorCode::ConstraintViolation,
                        ..
                    },
                    _,
                )) => {
                    return Err(Error::Rejected("that place is not in this note".into()));
                }
                Err(e) => return Err(e.into()),
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Changes where a marked phrase is highlighted: with `None` everywhere it appears (its places
    /// are forgotten), with a place only there (its other places are forgotten). The note
    /// and the first time stay. A phrase that is not marked is refused.
    pub fn set_phrase_scope(
        &mut self,
        item_id: i64,
        norm: &str,
        place: Option<&PhrasePlace>,
    ) -> Result<()> {
        if let Some(place) = place {
            check_place(place)?;
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let found: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
            params![item_id, norm],
            |r| r.get(0),
        )?;
        if found == 0 {
            return Err(Error::Rejected(
                "that phrase is not marked in this note".into(),
            ));
        }
        tx.execute(
            "DELETE FROM note_phrase_places WHERE item_id = ?1 AND norm = ?2",
            params![item_id, norm],
        )?;
        if let Some(place) = place {
            tx.execute(
                "INSERT INTO note_phrase_places (item_id, norm, nth, before, after)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![item_id, norm, place.nth, place.before, place.after],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Renames a marked phrase: its text, and the key it is found by, change; its note, color, places and
    /// first time stay. A text that is
    /// another highlighted phrase of the note is refused; the same text in another case or spacing only
    /// changes how it is shown.
    pub fn rename_phrase(&mut self, item_id: i64, norm: &str, new_text: &str) -> Result<()> {
        let shown = clean(new_text)?;
        let new_norm = normalize(&shown);
        if new_norm.is_empty() {
            return Err(Error::Rejected("a phrase has nothing to match".into()));
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let found: i64 = tx.query_row(
            "SELECT count(*) FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
            params![item_id, norm],
            |r| r.get(0),
        )?;
        if found == 0 {
            return Err(Error::Rejected(
                "that phrase is not marked in this note".into(),
            ));
        }
        if new_norm != norm {
            let taken: i64 = tx.query_row(
                "SELECT count(*) FROM note_phrases WHERE item_id = ?1 AND norm = ?2",
                params![item_id, new_norm],
                |r| r.get(0),
            )?;
            if taken > 0 {
                return Err(Error::Rejected(
                    "a phrase with that text is already highlighted in this note".into(),
                ));
            }
        }
        // The places follow the new key by the foreign key's cascade.
        tx.execute(
            "UPDATE note_phrases SET norm = ?3, shown = ?4 WHERE item_id = ?1 AND norm = ?2",
            params![item_id, norm, new_norm, shown],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Sets the color of a phrase marked in a note: one of [`COLORS`], or an empty text for none. The
    /// note, the places and the first time stay. A phrase that is not marked is refused.
    pub fn set_phrase_color(&mut self, item_id: i64, norm: &str, color: &str) -> Result<()> {
        if !color.is_empty() && !COLORS.contains(&color) {
            return Err(Error::Rejected("unknown highlight color".into()));
        }
        let changed = self.conn.execute(
            "UPDATE note_phrases SET color = ?3 WHERE item_id = ?1 AND norm = ?2",
            params![item_id, norm, color],
        )?;
        if changed == 0 {
            return Err(Error::Rejected(
                "that phrase is not marked in this note".into(),
            ));
        }
        Ok(())
    }

    /// Sets the color of several marked phrases at once, all or none: a color outside the palette, a
    /// phrase that is not marked in this note or too many phrases changes nothing. An empty text is none.
    pub fn set_phrase_colors(&mut self, item_id: i64, norms: &[String], color: &str) -> Result<()> {
        if !color.is_empty() && !COLORS.contains(&color) {
            return Err(Error::Rejected("unknown highlight color".into()));
        }
        if norms.len() > MAX_PHRASES_PER_CALL {
            return Err(Error::Rejected(format!(
                "at most {MAX_PHRASES_PER_CALL} phrases can be changed at once"
            )));
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for norm in norms {
            let changed = tx.execute(
                "UPDATE note_phrases SET color = ?3 WHERE item_id = ?1 AND norm = ?2",
                params![item_id, norm, color],
            )?;
            if changed == 0 {
                return Err(Error::Rejected(
                    "that phrase is not marked in this note".into(),
                ));
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Sets the meaning (translation) of a phrase marked in a note, or clears it with an empty text.
    pub fn set_phrase_meaning(&mut self, item_id: i64, norm: &str, meaning: &str) -> Result<()> {
        self.set_phrase_meanings(
            item_id,
            &[PhraseMeaning {
                norm: norm.into(),
                meaning: meaning.into(),
            }],
        )
    }

    /// Sets the meanings of several marked phrases of a note at once, all or none: one phrase that is
    /// not marked, or one meaning that is not valid, changes nothing. At most
    /// [`MAX_PHRASES_PER_CALL`] at a time.
    pub fn set_phrase_meanings(&mut self, item_id: i64, meanings: &[PhraseMeaning]) -> Result<()> {
        if meanings.len() > MAX_PHRASES_PER_CALL {
            return Err(Error::Rejected(format!(
                "at most {MAX_PHRASES_PER_CALL} phrases can be changed at once"
            )));
        }
        let cleaned = meanings
            .iter()
            .map(|m| clean_meaning(&m.meaning))
            .collect::<Result<Vec<_>>>()?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        for (m, text) in meanings.iter().zip(&cleaned) {
            let changed = tx.execute(
                "UPDATE note_phrases SET meaning = ?3 WHERE item_id = ?1 AND norm = ?2",
                params![item_id, m.norm, text],
            )?;
            if changed == 0 {
                return Err(Error::Rejected(
                    "that phrase is not marked in this note".into(),
                ));
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Switches the phrase highlights of a note on or off. `None` is off, `Some("")` is on without a
    /// language, and `Some(tag)` is on with that language (such as `ja` or `pt-BR`). Switching off
    /// keeps the phrases.
    pub fn set_note_highlights(&mut self, item_id: i64, highlights: Option<&str>) -> Result<()> {
        if let Some(lang) = highlights.filter(|l| !l.is_empty()) {
            check_lang(lang)?;
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        require_note(&tx, item_id)?;
        match highlights {
            Some(lang) => tx.execute(
                "INSERT INTO note_highlights (item_id, lang) VALUES (?1, ?2)
                 ON CONFLICT (item_id) DO UPDATE SET lang = excluded.lang",
                params![item_id, lang],
            )?,
            None => tx.execute(
                "DELETE FROM note_highlights WHERE item_id = ?1",
                params![item_id],
            )?,
        };
        tx.commit()?;
        Ok(())
    }

    /// The notes among `ids` that have highlights on, with their language (empty when none), in one
    /// query. Items with highlights off, and ids that are not notes, are left out.
    pub fn note_highlights_of(&self, ids: &[i64]) -> Result<Vec<NoteHighlights>> {
        if ids.len() > MAX_HIGHLIGHT_IDS {
            return Err(Error::Rejected(format!(
                "at most {MAX_HIGHLIGHT_IDS} notes can be asked about at once"
            )));
        }
        let list = serde_json::to_string(ids)?;
        let mut statement = self.conn.prepare(
            "SELECT item_id, lang FROM note_highlights
             WHERE item_id IN (SELECT value FROM json_each(?1)) ORDER BY item_id",
        )?;
        let rows = statement.query_map(params![list], |r| {
            Ok(NoteHighlights {
                item_id: r.get(0)?,
                lang: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The highlights of a note: `None` when off, `Some("")` when on without a language.
    pub fn note_highlights(&self, item_id: i64) -> Result<Option<String>> {
        let mut statement = self
            .conn
            .prepare("SELECT lang FROM note_highlights WHERE item_id = ?1")?;
        let mut rows = statement.query(params![item_id])?;
        Ok(match rows.next()? {
            Some(row) => Some(row.get(0)?),
            None => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportOptions;

    fn setup() -> (Db, i64, i64) {
        let mut db = Db::in_memory().unwrap();
        let json = r#"{"version":1,"topic":["T"],"items":[
            {"type":"note","key":"n","title":"N","body":"b"},
            {"type":"card","key":"c","front":"f","back":"b"}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        db.import(json, "test", options, 1).unwrap();
        let id = |key: &str| -> i64 {
            db.conn
                .query_row("SELECT id FROM items WHERE key = ?1", [key], |r| r.get(0))
                .unwrap()
        };
        let (note, card) = (id("n"), id("c"));
        (db, note, card)
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn place(nth: u32, before: &str, after: &str) -> PhrasePlace {
        PhrasePlace {
            nth,
            before: before.into(),
            after: after.into(),
        }
    }

    #[test]
    fn a_phrase_marked_in_one_place_keeps_only_that_place() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "the Bus", &place(1, "wait for ", " now"), 5)
            .unwrap();
        let phrases = db.note_phrases(note).unwrap();
        assert_eq!(phrases.len(), 1);
        assert_eq!(phrases[0].places, vec![place(1, "wait for ", " now")]);
        // Another place of the same phrase, found by its text however it is written.
        db.add_phrase_place(note, "the  bus", &place(3, "x", "y"), 9)
            .unwrap();
        let phrases = db.note_phrases(note).unwrap();
        assert_eq!(phrases.len(), 1);
        assert_eq!(phrases[0].places.len(), 2);
        assert_eq!(phrases[0].shown, "the Bus");
        let at: i64 = db
            .conn
            .query_row(
                "SELECT at FROM note_phrases WHERE item_id = ?1",
                [note],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(at, 5);
    }

    #[test]
    fn a_phrase_marked_everywhere_has_no_places_and_refuses_one() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["bus"]), true, 1)
            .unwrap();
        assert!(db.note_phrases(note).unwrap()[0].places.is_empty());
        let err = db
            .add_phrase_place(note, "bus", &place(0, "", ""), 2)
            .unwrap_err();
        assert!(err.to_string().contains("everywhere"), "{err}");
        assert!(db.note_phrases(note).unwrap()[0].places.is_empty());
    }

    #[test]
    fn marking_the_same_match_again_replaces_its_anchor() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(2, "old ", " a"), 1)
            .unwrap();
        // An edit changed the text before it: same match number, same text after.
        db.add_phrase_place(note, "bus", &place(2, "new ", " a"), 2)
            .unwrap();
        assert_eq!(
            db.note_phrases(note).unwrap()[0].places,
            vec![place(2, "new ", " a")]
        );
        // The very same place twice is one place.
        db.add_phrase_place(note, "bus", &place(2, "new ", " a"), 3)
            .unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].places.len(), 1);
    }

    #[test]
    fn removing_the_last_place_removes_the_phrase_and_its_note() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(0, "a", "b"), 1)
            .unwrap();
        db.add_phrase_place(note, "bus", &place(1, "c", "d"), 1)
            .unwrap();
        db.set_phrase_meaning(note, "bus", "ônibus").unwrap();
        db.remove_phrase_place(note, "bus", &place(0, "a", "b"))
            .unwrap();
        let phrases = db.note_phrases(note).unwrap();
        assert_eq!(phrases[0].places, vec![place(1, "c", "d")]);
        assert_eq!(phrases[0].meaning, "ônibus");
        // A place that is not there changes nothing.
        db.remove_phrase_place(note, "bus", &place(9, "z", "z"))
            .unwrap();
        assert_eq!(db.note_phrases(note).unwrap().len(), 1);
        db.remove_phrase_place(note, "bus", &place(1, "c", "d"))
            .unwrap();
        assert!(db.note_phrases(note).unwrap().is_empty());
        let left: i64 = db
            .conn
            .query_row("SELECT count(*) FROM note_phrase_places", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn places_are_brought_up_to_date_all_or_none() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(0, "a", "b"), 1)
            .unwrap();
        db.add_phrase_place(note, "bus", &place(1, "c", "d"), 2)
            .unwrap();
        db.set_phrase_meaning(note, "bus", "ônibus").unwrap();
        let update = |old: PhrasePlace, new: PhrasePlace| PlaceUpdate {
            norm: "bus".into(),
            old,
            new,
        };
        db.reanchor_places(note, &[update(place(0, "a", "b"), place(2, "aa", "bb"))])
            .unwrap();
        let p = &db.note_phrases(note).unwrap()[0];
        assert_eq!(p.places, vec![place(2, "aa", "bb"), place(1, "c", "d")]);
        assert_eq!(p.meaning, "ônibus");
        // One that cannot be applied (the place is not there) leaves the others unapplied.
        let err = db
            .reanchor_places(
                note,
                &[
                    update(place(1, "c", "d"), place(1, "cc", "dd")),
                    update(place(9, "x", "y"), place(9, "z", "z")),
                ],
            )
            .unwrap_err();
        assert!(err.to_string().contains("not in this note"), "{err}");
        assert_eq!(
            db.note_phrases(note).unwrap()[0].places[1],
            place(1, "c", "d")
        );
        // Becoming a second copy of another place of the phrase is refused too, and a bad context.
        assert!(
            db.reanchor_places(note, &[update(place(1, "c", "d"), place(2, "aa", "bb"))])
                .is_err()
        );
        assert!(
            db.reanchor_places(note, &[update(place(1, "c", "d"), place(1, "c\u{7}", "d"))])
                .is_err()
        );
        assert_eq!(db.note_phrases(note).unwrap()[0].places.len(), 2);
        // The same place again changes nothing.
        db.reanchor_places(note, &[update(place(1, "c", "d"), place(1, "c", "d"))])
            .unwrap();
    }

    fn whole(norm: &str) -> Removal {
        Removal {
            norm: norm.into(),
            place: None,
        }
    }

    fn at_place(norm: &str, p: PhrasePlace) -> Removal {
        Removal {
            norm: norm.into(),
            place: Some(p),
        }
    }

    #[test]
    fn many_highlights_are_removed_at_once_and_what_went_is_returned() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["one", "two"]), true, 1)
            .unwrap();
        db.set_phrase_meaning(note, "one", "um").unwrap();
        db.set_phrase_color(note, "two", "pink").unwrap();
        db.add_phrase_place(note, "three", &place(0, "a", "b"), 2)
            .unwrap();
        db.add_phrase_place(note, "three", &place(1, "c", "d"), 2)
            .unwrap();
        db.add_phrase_place(note, "four", &place(0, "e", "f"), 3)
            .unwrap();
        let gone = db
            .remove_highlights(
                note,
                &[
                    whole("one"),
                    whole("two"),
                    at_place("three", place(1, "c", "d")),
                    at_place("four", place(0, "e", "f")),
                    whole("missing"),
                ],
            )
            .unwrap();
        // The whole ones, the place of "three" (the phrase stays with its other place) and "four", which went with its last place.
        let by = |n: &str| gone.iter().find(|r| r.norm == n).unwrap();
        assert_eq!(gone.len(), 4);
        assert!(by("one").whole && by("one").meaning == "um" && by("one").places.is_empty());
        assert!(by("two").whole && by("two").color == "pink");
        assert!(!by("three").whole && by("three").places == vec![place(1, "c", "d")]);
        assert!(by("four").whole && by("four").places == vec![place(0, "e", "f")]);
        let left = db.note_phrases(note).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(
            (left[0].norm.as_str(), left[0].places.clone()),
            ("three", vec![place(0, "a", "b")])
        );
    }

    #[test]
    fn removing_many_is_all_or_none_and_refuses_what_could_remove_too_much() {
        let (mut db, note, card) = setup();
        db.set_note_phrases(note, &words(&["one", "two"]), true, 1)
            .unwrap();
        db.add_phrase_place(note, "three", &place(0, "a", "b"), 2)
            .unwrap();
        // A place of a phrase that applies everywhere is refused, and nothing else is removed either.
        let err = db
            .remove_highlights(note, &[whole("one"), at_place("two", place(0, "x", "y"))])
            .unwrap_err();
        assert!(err.to_string().contains("everywhere"), "{err}");
        // The same phrase whole and by place in one call is refused.
        assert!(
            db.remove_highlights(
                note,
                &[whole("three"), at_place("three", place(0, "a", "b"))]
            )
            .is_err()
        );
        assert_eq!(db.note_phrases(note).unwrap().len(), 3);
        // More than the limit, and an item that is not a note.
        let many: Vec<Removal> = (0..=MAX_PHRASES_PER_CALL)
            .map(|i| whole(&format!("w{i}")))
            .collect();
        assert!(db.remove_highlights(note, &many).is_err());
        assert!(db.remove_highlights(card, &[whole("one")]).is_err());
        // A place that is not there changes nothing and is not returned.
        let none = db
            .remove_highlights(note, &[at_place("three", place(9, "z", "z"))])
            .unwrap();
        assert!(none.is_empty());
        assert_eq!(db.note_phrases(note).unwrap().len(), 3);
    }

    #[test]
    fn what_was_removed_comes_back_exactly_and_never_over_a_newer_phrase() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(0, "a", "b"), 5)
            .unwrap();
        db.add_phrase_place(note, "bus", &place(1, "c", "d"), 5)
            .unwrap();
        db.set_phrase_meaning(note, "bus", "ônibus").unwrap();
        db.set_phrase_color(note, "bus", "blue").unwrap();
        db.set_note_phrases(note, &words(&["tram"]), true, 9)
            .unwrap();
        let before = db.note_phrases(note).unwrap();
        let gone = db
            .remove_highlights(note, &[whole("bus"), whole("tram")])
            .unwrap();
        assert!(db.note_phrases(note).unwrap().is_empty());
        let report = db.restore_phrases(note, &gone).unwrap();
        assert_eq!((report.restored, report.skipped), (2, 0));
        let mut after = db.note_phrases(note).unwrap();
        let mut expected = before;
        after.sort_by(|a, b| a.norm.cmp(&b.norm));
        expected.sort_by(|a, b| a.norm.cmp(&b.norm));
        assert_eq!(after, expected);
        let at: i64 = db
            .conn
            .query_row("SELECT at FROM note_phrases WHERE norm = 'bus'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(at, 5);
        // A phrase marked again meanwhile is left as it is.
        let gone = db.remove_highlights(note, &[whole("tram")]).unwrap();
        db.set_note_phrases(note, &words(&["tram"]), true, 20)
            .unwrap();
        db.set_phrase_color(note, "tram", "green").unwrap();
        let report = db.restore_phrases(note, &gone).unwrap();
        assert_eq!((report.restored, report.skipped), (0, 1));
        assert_eq!(
            db.note_phrases(note)
                .unwrap()
                .iter()
                .find(|p| p.norm == "tram")
                .unwrap()
                .color,
            "green"
        );
    }

    #[test]
    fn places_taken_from_a_phrase_come_back_to_it_unless_it_changed() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(0, "a", "b"), 1)
            .unwrap();
        db.add_phrase_place(note, "bus", &place(1, "c", "d"), 1)
            .unwrap();
        let gone = db
            .remove_highlights(note, &[at_place("bus", place(1, "c", "d"))])
            .unwrap();
        assert!(!gone[0].whole);
        let report = db.restore_phrases(note, &gone).unwrap();
        assert_eq!(report.restored, 1);
        assert_eq!(
            db.note_phrases(note).unwrap()[0].places,
            vec![place(0, "a", "b"), place(1, "c", "d")]
        );
        // The phrase became one that applies everywhere: its places are not put back.
        let gone = db
            .remove_highlights(note, &[at_place("bus", place(1, "c", "d"))])
            .unwrap();
        db.set_phrase_scope(note, "bus", None).unwrap();
        let report = db.restore_phrases(note, &gone).unwrap();
        assert_eq!((report.restored, report.skipped), (0, 1));
        assert!(db.note_phrases(note).unwrap()[0].places.is_empty());
    }

    #[test]
    fn a_restore_checks_what_it_is_given_and_the_limits() {
        let (mut db, note, card) = setup();
        let bad = |f: &dyn Fn(&mut RemovedPhrase)| {
            let mut r = RemovedPhrase {
                norm: "bus".into(),
                shown: "bus".into(),
                meaning: String::new(),
                color: String::new(),
                at: 1,
                places: vec![],
                whole: true,
            };
            f(&mut r);
            r
        };
        for r in [
            bad(&|r| r.norm = "other".into()),
            bad(&|r| r.color = "red".into()),
            bad(&|r| r.meaning = "a\nb".into()),
            bad(&|r| r.places = vec![place(0, "a\u{7}", "b")]),
        ] {
            assert!(db.restore_phrases(note, &[r]).is_err());
        }
        assert!(db.restore_phrases(card, &[bad(&|_| {})]).is_err());
        assert!(db.note_phrases(note).unwrap().is_empty());
        // More places than a phrase can keep is refused, and the phrase is not left half restored.
        let too_many = bad(&|r| {
            r.places = (0..=MAX_PLACES_PER_PHRASE as u32)
                .map(|n| place(n, "", ""))
                .collect()
        });
        assert!(db.restore_phrases(note, &[too_many]).is_err());
        assert!(db.note_phrases(note).unwrap().is_empty());
    }

    #[test]
    fn the_scope_switches_both_ways_keeping_note_and_time() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(0, "a", "b"), 7)
            .unwrap();
        db.add_phrase_place(note, "bus", &place(1, "c", "d"), 8)
            .unwrap();
        db.set_phrase_meaning(note, "bus", "ônibus").unwrap();
        // To one place only: the others are forgotten.
        db.set_phrase_scope(note, "bus", Some(&place(1, "c", "d")))
            .unwrap();
        let p = &db.note_phrases(note).unwrap()[0];
        assert_eq!(p.places, vec![place(1, "c", "d")]);
        // To everywhere: no places at all.
        db.set_phrase_scope(note, "bus", None).unwrap();
        let p = &db.note_phrases(note).unwrap()[0];
        assert!(p.places.is_empty());
        assert_eq!(p.meaning, "ônibus");
        let at: i64 = db
            .conn
            .query_row(
                "SELECT at FROM note_phrases WHERE item_id = ?1",
                [note],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(at, 7);
        assert!(db.set_phrase_scope(note, "nothing", None).is_err());
    }

    #[test]
    fn places_go_with_the_phrase_when_it_is_unmarked() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus", &place(0, "a", "b"), 1)
            .unwrap();
        db.set_note_phrases(note, &words(&["bus"]), false, 2)
            .unwrap();
        let n: i64 = db
            .conn
            .query_row("SELECT count(*) FROM note_phrase_places", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn places_have_limits_and_a_refusal_changes_nothing() {
        let (mut db, note, card) = setup();
        assert!(db.add_phrase_place(note, "", &place(0, "", ""), 1).is_err());
        assert!(
            db.add_phrase_place(card, "bus", &place(0, "", ""), 1)
                .is_err()
        );
        let long = "x".repeat(MAX_CONTEXT_CHARS + 1);
        assert!(
            db.add_phrase_place(note, "bus", &place(0, &long, ""), 1)
                .is_err()
        );
        assert!(
            db.add_phrase_place(note, "bus", &place(0, "", "a\u{7}b"), 1)
                .is_err()
        );
        assert!(db.note_phrases(note).unwrap().is_empty());
        let ok = "y".repeat(MAX_CONTEXT_CHARS);
        db.add_phrase_place(note, "bus", &place(0, &ok, &ok), 1)
            .unwrap();
        for nth in 1..MAX_PLACES_PER_PHRASE as u32 {
            db.add_phrase_place(note, "bus", &place(nth, "", ""), 1)
                .unwrap();
        }
        assert_eq!(
            db.note_phrases(note).unwrap()[0].places.len(),
            MAX_PLACES_PER_PHRASE
        );
        let err = db
            .add_phrase_place(note, "bus", &place(999, "", ""), 1)
            .unwrap_err();
        assert!(err.to_string().contains("at most"), "{err}");
        // Refused as a whole: the place that would have been the 201st is not there.
        assert_eq!(
            db.note_phrases(note).unwrap()[0].places.len(),
            MAX_PLACES_PER_PHRASE
        );
    }

    #[test]
    fn a_phrase_has_no_color_until_one_is_set_and_keeps_it() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["bus"]), true, 1)
            .unwrap();
        db.set_phrase_meaning(note, "bus", "ônibus").unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].color, "");
        for color in COLORS {
            db.set_phrase_color(note, "bus", color).unwrap();
            assert_eq!(db.note_phrases(note).unwrap()[0].color, color);
        }
        // Status, note and places do not touch the color, and the color touches none of them.
        db.set_note_phrases(note, &words(&["bus"]), true, 2)
            .unwrap();
        db.add_phrase_place(note, "tram", &place(0, "a", "b"), 3)
            .unwrap();
        db.set_phrase_color(note, "tram", "pink").unwrap();
        let phrases = db.note_phrases(note).unwrap();
        let bus = phrases.iter().find(|p| p.norm == "bus").unwrap();
        assert_eq!(
            (bus.color.as_str(), bus.meaning.as_str()),
            ("purple", "ônibus")
        );
        let tram = phrases.iter().find(|p| p.norm == "tram").unwrap();
        assert_eq!((tram.color.as_str(), tram.places.len()), ("pink", 1));
        // None again.
        db.set_phrase_color(note, "bus", "").unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].color, "");
    }

    #[test]
    fn several_phrases_get_a_color_at_once_or_none_do() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["bus", "tram", "train"]), true, 1)
            .unwrap();
        let norms = words(&["bus", "train"]);
        db.set_phrase_colors(note, &norms, "green").unwrap();
        let colors = |db: &Db| -> Vec<(String, String)> {
            db.note_phrases(note)
                .unwrap()
                .into_iter()
                .map(|p| (p.norm, p.color))
                .collect()
        };
        assert!(colors(&db).contains(&("bus".into(), "green".into())));
        assert!(colors(&db).contains(&("tram".into(), "".into())));
        // A phrase that is not marked, or a bad color, changes nothing at all.
        assert!(
            db.set_phrase_colors(note, &words(&["tram", "boat"]), "blue")
                .is_err()
        );
        assert!(
            db.set_phrase_colors(note, &words(&["tram"]), "red")
                .is_err()
        );
        assert!(colors(&db).contains(&("tram".into(), "".into())));
        let many: Vec<String> = (0..=MAX_PHRASES_PER_CALL)
            .map(|i| format!("w{i}"))
            .collect();
        assert!(db.set_phrase_colors(note, &many, "blue").is_err());
        db.set_phrase_colors(note, &norms, "").unwrap();
        assert!(colors(&db).iter().all(|(_, c)| c.is_empty()));
    }

    #[test]
    fn the_database_itself_refuses_a_color_outside_the_palette() {
        let (db, note, _) = setup();
        let insert = |color: &str| {
            db.conn.execute(
                "INSERT INTO note_phrases (item_id, norm, shown, at, color) VALUES (?1, ?2, ?2, 1, ?3)",
                params![note, color, color],
            )
        };
        // Every palette color and the empty one are accepted, anything else is not, even by raw SQL.
        assert!(insert("").is_ok());
        for color in COLORS {
            assert!(insert(color).is_ok(), "{color}");
        }
        for bad in ["red", "Yellow", "#fff", "yellow "] {
            assert!(insert(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn renaming_keeps_everything() {
        let (mut db, note, _) = setup();
        db.add_phrase_place(note, "bus stop", &place(0, "a", "b"), 7)
            .unwrap();
        db.set_phrase_meaning(note, "bus stop", "ponto").unwrap();
        db.set_phrase_color(note, "bus stop", "pink").unwrap();
        db.rename_phrase(note, "bus stop", "Bus Stops").unwrap();
        let p = &db.note_phrases(note).unwrap()[0];
        assert_eq!(
            (p.shown.as_str(), p.norm.as_str()),
            ("Bus Stops", "bus stops")
        );
        assert_eq!((p.meaning.as_str(), p.color.as_str()), ("ponto", "pink"));
        // The place followed the key, and the time of the first mark stayed.
        assert_eq!(p.places, vec![place(0, "a", "b")]);
        let at: i64 = db
            .conn
            .query_row("SELECT at FROM note_phrases", [], |r| r.get(0))
            .unwrap();
        assert_eq!(at, 7);
    }

    #[test]
    fn renaming_refuses_a_text_already_highlighted_a_missing_phrase_and_a_bad_text() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["bus", "tram"]), true, 1)
            .unwrap();
        let err = db.rename_phrase(note, "bus", "Tram").unwrap_err();
        assert!(err.to_string().contains("already highlighted"), "{err}");
        assert!(db.rename_phrase(note, "boat", "ship").is_err());
        assert!(db.rename_phrase(note, "bus", "").is_err());
        assert!(db.rename_phrase(note, "bus", "line\nbreak").is_err());
        assert_eq!(db.note_phrases(note).unwrap().len(), 2);
        // The same text in another case changes only how it is shown.
        db.rename_phrase(note, "bus", "BUS").unwrap();
        let p = db
            .note_phrases(note)
            .unwrap()
            .into_iter()
            .find(|p| p.norm == "bus")
            .unwrap();
        assert_eq!(p.shown, "BUS");
    }

    #[test]
    fn a_color_outside_the_palette_or_for_a_phrase_not_marked_is_refused() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["bus"]), true, 1)
            .unwrap();
        for bad in ["red", "Yellow", " yellow", "#fff", "yellow\n"] {
            let err = db.set_phrase_color(note, "bus", bad).unwrap_err();
            assert!(
                err.to_string().contains("unknown highlight color"),
                "{bad}: {err}"
            );
        }
        assert_eq!(db.note_phrases(note).unwrap()[0].color, "");
        let err = db.set_phrase_color(note, "tram", "blue").unwrap_err();
        assert!(err.to_string().contains("not marked"), "{err}");
    }

    #[test]
    fn marking_keeps_the_first_time_and_unmarking_removes() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["Good morning"]), true, 5)
            .unwrap();
        db.set_note_phrases(note, &words(&["good  MORNING"]), true, 9)
            .unwrap();
        let kept = db.note_phrases(note).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].shown, "Good morning");
        assert_eq!(kept[0].norm, "good morning");
        let at: i64 = db
            .conn
            .query_row("SELECT at FROM note_phrases", [], |r| r.get(0))
            .unwrap();
        assert_eq!(at, 5);
        db.set_note_phrases(note, &words(&["GOOD MORNING"]), false, 10)
            .unwrap();
        assert!(db.note_phrases(note).unwrap().is_empty());
    }

    #[test]
    fn only_notes_take_phrases_and_a_failure_changes_nothing() {
        let (mut db, note, card) = setup();
        assert!(
            db.set_note_phrases(card, &words(&["hello"]), true, 1)
                .is_err()
        );
        assert!(
            db.set_note_phrases(999, &words(&["hello"]), true, 1)
                .is_err()
        );
        // The second phrase is not valid, so the first is not kept either.
        assert!(
            db.set_note_phrases(note, &words(&["fine", "bad\u{200b}"]), true, 1)
                .is_err()
        );
        assert!(db.note_phrases(note).unwrap().is_empty());
        assert!(db.set_note_highlights(card, Some("en")).is_err());
    }

    #[test]
    fn phrase_limits_hold_at_the_edge() {
        let (mut db, note, _) = setup();
        let longest = "あ".repeat(MAX_PHRASE_CHARS);
        db.set_note_phrases(note, std::slice::from_ref(&longest), true, 1)
            .unwrap();
        assert!(
            db.set_note_phrases(note, &[format!("{longest}あ")], true, 1)
                .is_err()
        );
        assert!(db.set_note_phrases(note, &words(&[""]), true, 1).is_err());
        assert!(db.set_note_phrases(note, &words(&["  "]), true, 1).is_err());

        // Many words are fine while the phrase is within the limit of characters: a sentence can be marked.
        let sentence = "the quick brown fox jumps over the lazy dog and then runs away";
        assert!(sentence.split(' ').count() > 8);
        db.set_note_phrases(note, &words(&[sentence]), true, 1)
            .unwrap();
        let edge = "a ".repeat(MAX_PHRASE_CHARS / 2 - 1) + "a";
        assert_eq!(edge.chars().count(), MAX_PHRASE_CHARS - 1);
        db.set_note_phrases(note, &words(&[&edge]), true, 1)
            .unwrap();
        let over = "a ".repeat(MAX_PHRASE_CHARS / 2) + "a";
        assert!(
            db.set_note_phrases(note, &words(&[&over]), true, 1)
                .is_err()
        );
    }

    #[test]
    fn control_invisible_and_multiline_phrases_are_refused() {
        let (mut db, note, _) = setup();
        for bad in ["a\u{0}b", "a\u{200b}b", "a\u{202e}b", "a\nb", "a\u{7}b"] {
            assert!(
                db.set_note_phrases(note, &words(&[bad]), true, 1).is_err(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn call_and_note_limits_hold_at_the_edge() {
        let (mut db, note, _) = setup();
        let many = |from: usize, to: usize| -> Vec<String> {
            (from..to).map(|n| format!("word{n}")).collect()
        };
        db.set_note_phrases(note, &many(0, MAX_PHRASES_PER_CALL), true, 1)
            .unwrap();
        assert!(
            db.set_note_phrases(note, &many(0, MAX_PHRASES_PER_CALL + 1), true, 1)
                .is_err()
        );
        for start in (MAX_PHRASES_PER_CALL..MAX_PHRASES_PER_NOTE).step_by(MAX_PHRASES_PER_CALL) {
            db.set_note_phrases(note, &many(start, start + MAX_PHRASES_PER_CALL), true, 1)
                .unwrap();
        }
        assert_eq!(db.note_phrases(note).unwrap().len(), MAX_PHRASES_PER_NOTE);
        // One more is over the limit, and nothing of that call is kept.
        assert!(
            db.set_note_phrases(note, &words(&["one more"]), true, 1)
                .is_err()
        );
        assert_eq!(db.note_phrases(note).unwrap().len(), MAX_PHRASES_PER_NOTE);
        // A phrase already marked does not count twice.
        db.set_note_phrases(note, &words(&["word0"]), true, 1)
            .unwrap();
    }

    #[test]
    fn a_phrase_keeps_a_meaning() {
        let (mut db, note, card) = setup();
        db.set_note_phrases(note, &words(&["Good morning"]), true, 1)
            .unwrap();
        db.set_phrase_meaning(note, "good morning", "  bom dia ")
            .unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].meaning, "bom dia");
        // Marking again keeps it.
        db.set_note_phrases(note, &words(&["good morning"]), true, 2)
            .unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].meaning, "bom dia");
        // At and over the limit.
        let edge = "あ".repeat(MAX_MEANING_CHARS);
        db.set_phrase_meaning(note, "good morning", &edge).unwrap();
        assert!(
            db.set_phrase_meaning(note, "good morning", &format!("{edge}あ"))
                .is_err()
        );
        assert_eq!(db.note_phrases(note).unwrap()[0].meaning, edge);
        for bad in ["a\nb", "a\u{0}b", "a\u{200b}b", "a\u{202e}b"] {
            assert!(
                db.set_phrase_meaning(note, "good morning", bad).is_err(),
                "{bad:?}"
            );
        }
        // Clearing.
        db.set_phrase_meaning(note, "good morning", "  ").unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].meaning, "");
        // Refusals.
        assert!(db.set_phrase_meaning(note, "unmarked", "x").is_err());
        assert!(db.set_phrase_meaning(card, "good morning", "x").is_err());
        assert!(db.set_phrase_meaning(999, "good morning", "x").is_err());
        // Unmarking removes it with the phrase.
        db.set_phrase_meaning(note, "good morning", "bom dia")
            .unwrap();
        db.set_note_phrases(note, &words(&["good morning"]), false, 3)
            .unwrap();
        db.set_note_phrases(note, &words(&["good morning"]), true, 4)
            .unwrap();
        assert_eq!(db.note_phrases(note).unwrap()[0].meaning, "");
    }

    #[test]
    fn meanings_of_several_phrases_are_set_all_or_none() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["one", "two"]), true, 1)
            .unwrap();
        let set = |norm: &str, meaning: &str| PhraseMeaning {
            norm: norm.into(),
            meaning: meaning.into(),
        };
        db.set_phrase_meanings(note, &[set("one", " uno "), set("two", "dos")])
            .unwrap();
        let got = db.note_phrases(note).unwrap();
        assert_eq!(
            got.iter().map(|p| p.meaning.as_str()).collect::<Vec<_>>(),
            ["uno", "dos"]
        );
        // One bad meaning, or one unmarked phrase, and nothing changes.
        assert!(
            db.set_phrase_meanings(note, &[set("one", "changed"), set("two", "bad\u{200b}")])
                .is_err()
        );
        assert!(
            db.set_phrase_meanings(note, &[set("one", "changed"), set("three", "tres")])
                .is_err()
        );
        assert_eq!(db.note_phrases(note).unwrap()[0].meaning, "uno");
        let many: Vec<PhraseMeaning> = (0..=MAX_PHRASES_PER_CALL)
            .map(|n| set("one", &n.to_string()))
            .collect();
        assert!(db.set_phrase_meanings(note, &many).is_err());
        assert!(
            db.set_phrase_meanings(note, &many[..MAX_PHRASES_PER_CALL])
                .is_ok()
        );
    }

    #[test]
    fn a_phrase_of_another_note_is_refused() {
        let (mut db, note, _) = setup();
        let json = r#"{"version":1,"topic":["T"],"items":[{"type":"note","key":"m","title":"M","body":"b"}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        db.import(json, "test", options, 1).unwrap();
        let other: i64 = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'm'", [], |r| r.get(0))
            .unwrap();
        db.set_note_phrases(other, &words(&["mine"]), true, 1)
            .unwrap();
        // A phrase marked in another note is not marked in this one.
        assert!(db.set_phrase_color(note, "mine", "pink").is_err());
        db.set_phrase_color(other, "mine", "pink").unwrap();
        assert!(db.note_phrases(note).unwrap().is_empty());
    }

    #[test]
    fn a_bad_phrase_changes_nothing() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["a"]), true, 1).unwrap();
        assert!(
            db.set_note_phrases(note, &words(&["a", "bad\u{200b}"]), true, 2)
                .is_err()
        );
        assert_eq!(db.note_phrases(note).unwrap().len(), 1);
    }

    #[test]
    fn highlight_language_tags_are_checked() {
        let (mut db, note, _) = setup();
        assert_eq!(db.note_highlights(note).unwrap(), None);
        db.set_note_highlights(note, Some("pt-BR")).unwrap();
        assert_eq!(db.note_highlights(note).unwrap().as_deref(), Some("pt-BR"));
        db.set_note_highlights(note, Some("ja")).unwrap();
        assert_eq!(db.note_highlights(note).unwrap().as_deref(), Some("ja"));
        for bad in ["a b", "en_US", "x'y", "é", &"a".repeat(MAX_LANG_CHARS + 1)] {
            assert!(db.set_note_highlights(note, Some(bad)).is_err(), "{bad:?}");
        }
        db.set_note_highlights(note, Some(&"a".repeat(MAX_LANG_CHARS)))
            .unwrap();
        db.set_note_highlights(note, None).unwrap();
        assert_eq!(db.note_highlights(note).unwrap(), None);
    }

    #[test]
    fn highlights_can_be_on_without_a_language() {
        let (mut db, note, card) = setup();
        db.set_note_highlights(note, Some("")).unwrap();
        assert_eq!(db.note_highlights(note).unwrap().as_deref(), Some(""));
        assert_eq!(
            db.note_highlights_of(&[note]).unwrap(),
            vec![NoteHighlights {
                item_id: note,
                lang: String::new()
            }]
        );
        db.set_note_highlights(note, Some("es")).unwrap();
        assert_eq!(db.note_highlights(note).unwrap().as_deref(), Some("es"));
        db.set_note_highlights(note, None).unwrap();
        assert_eq!(db.note_highlights(note).unwrap(), None);
        assert!(db.set_note_highlights(card, Some("")).is_err());
        assert!(db.set_note_highlights(card, Some("en")).is_err());
        assert!(db.set_note_highlights(999, Some("")).is_err());
        assert!(db.set_note_highlights(note, Some(" ")).is_err());
    }

    #[test]
    fn highlights_of_many_notes_come_in_one_call() {
        let (mut db, note, card) = setup();
        assert!(
            db.note_highlights_of(&[note, card, 999])
                .unwrap()
                .is_empty()
        );
        db.set_note_highlights(note, Some("ja")).unwrap();
        assert_eq!(
            db.note_highlights_of(&[card, note, 999]).unwrap(),
            vec![NoteHighlights {
                item_id: note,
                lang: "ja".into()
            }]
        );
        assert!(db.note_highlights_of(&[]).unwrap().is_empty());
        let edge: Vec<i64> = (0..MAX_HIGHLIGHT_IDS as i64).collect();
        assert!(db.note_highlights_of(&edge).is_ok());
        let over: Vec<i64> = (0..=MAX_HIGHLIGHT_IDS as i64).collect();
        assert!(db.note_highlights_of(&over).is_err());
    }

    #[test]
    fn deleting_a_note_removes_its_phrases_and_language() {
        let (mut db, note, _) = setup();
        db.set_note_phrases(note, &words(&["hello"]), true, 1)
            .unwrap();
        db.add_phrase_place(note, "world", &place(0, "a", "b"), 1)
            .unwrap();
        db.set_note_highlights(note, Some("en")).unwrap();
        // As the undo does: revisions and schedule go first, then the item.
        for sql in [
            "DELETE FROM schedule WHERE item_id = ?1",
            "DELETE FROM item_revisions WHERE item_id = ?1",
            "DELETE FROM items WHERE id = ?1",
        ] {
            db.conn.execute(sql, [note]).unwrap();
        }
        for table in ["note_phrases", "note_phrase_places", "note_highlights"] {
            let n: i64 = db
                .conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table}");
        }
    }

    #[test]
    fn normalize_folds_forms_that_mean_the_same_phrase() {
        assert_eq!(normalize("L\u{2019}Homme"), "l'homme");
        assert_eq!(normalize("e\u{2011}mail"), "e-mail");
        assert_eq!(normalize("ＡＢＣ"), "abc");
        assert_eq!(normalize("a\u{a0}\u{a0}b"), "a b");
        assert_ne!(normalize("avó"), normalize("avô"));
    }
}
