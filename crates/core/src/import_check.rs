//! What an import would do, found by running it and rolling it back, so the check and the import are
//! the same code. The result carries a seal of the outcome, which the import can be held to.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::db::{ImportOptions, ImportReport};
use crate::format::{self, Item};
use crate::{Db, Error, Result};

/// Most replaced items and type clashes listed. The totals always count all of them.
pub const MAX_LISTED: usize = 20;
/// Characters of a title or key sent to the interface.
const MAX_LABEL: usize = 200;
/// Characters of one line that explains a refusal.
const MAX_LINE: usize = 300;
/// Most existing topics suggested for a new one.
const MAX_SIMILAR: usize = 5;
/// A longer name is only compared whole, so a huge one costs little.
const MAX_COMPARED: usize = 100;

/// One name of the destination path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Level {
    /// As stored for a topic that exists, as written in the payload for a new one.
    pub name: String,
    pub new: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KindCount {
    pub kind: &'static str,
    pub count: usize,
}

/// A stored item whose content the import would replace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Replacement {
    pub kind: &'static str,
    /// The stored title, front or prompt, and the new one.
    pub old: String,
    pub new: String,
    /// The user saved it in the app since it was last imported (a renamed key alone is not that).
    pub edited: bool,
}

/// A key that belongs to an item of another type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Clash {
    pub key: String,
    pub from: String,
    pub to: &'static str,
}

/// What replacing notes would delete from the highlights, and no revision keeps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
pub struct Lost {
    pub notes: usize,
    pub statuses: usize,
    pub cards: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ImportCheck {
    pub levels: Vec<Level>,
    /// The destination, when every level of it exists.
    pub topic_id: Option<i64>,
    /// Existing topics that resemble a new one, as lists of names.
    pub similar: Vec<Vec<String>>,
    pub kinds: Vec<KindCount>,
    pub added: usize,
    pub replaced: usize,
    pub unchanged: usize,
    /// Added items whose content the topic already had.
    pub duplicates: usize,
    pub replacements: Vec<Replacement>,
    /// Replaced items the user had edited in the app.
    pub edited: usize,
    pub lost: Lost,
    /// Replaced challenges that lose their solved mark.
    pub solved_lost: usize,
    /// Replaced notes, until now the user's or the app's, whose new code will ask for consent.
    pub own_code_notes: usize,
    pub clashes: Vec<Clash>,
    /// Every key of another type, listed or not.
    pub clash_count: usize,
    /// Challenges and code items.
    pub code_items: usize,
    /// For keys of another type: what to tell the AI.
    pub fix: Option<String>,
    pub seal: String,
}

/// What happens to one item, as far as the seal cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Action {
    Add,
    Keep,
    Replace { id: i64, revision: i64 },
    Clash { id: i64 },
}

/// Collected while an import runs.
#[derive(Default)]
pub(crate) struct Trace {
    pub levels: Vec<Level>,
    /// The id of each level that existed before the import.
    pub ids: Vec<Option<i64>>,
    pub actions: Vec<Action>,
    pub replacements: Vec<Replacement>,
    pub edited: usize,
    pub lost: Lost,
    pub solved_lost: usize,
    pub own_code_notes: usize,
    pub clashes: Vec<Clash>,
    pub clash_count: usize,
    /// The content and highlight rows of everything replaced, for the seal.
    stored: DefaultHasher,
    /// The solved challenge revisions, read once rather than for each challenge replaced.
    solved: Option<HashSet<(i64, i64)>>,
}

impl Trace {
    /// A fingerprint of the content and of what it does here. It is only compared with another made
    /// by the same running program, never stored.
    pub(crate) fn seal(&self, payload: &format::Payload, duplicates: usize) -> Result<String> {
        let mut hasher = DefaultHasher::new();
        serde_json::to_string(payload)?.hash(&mut hasher);
        self.ids.hash(&mut hasher);
        self.actions.hash(&mut hasher);
        self.lost.hash(&mut hasher);
        (self.edited, self.solved_lost, self.own_code_notes).hash(&mut hasher);
        self.stored.finish().hash(&mut hasher);
        duplicates.hash(&mut hasher);
        Ok(format!("{:016x}", hasher.finish()))
    }

    /// Called before an item is replaced.
    pub(crate) fn replacing(
        &mut self,
        conn: &Connection,
        id: i64,
        revision: i64,
        item: &Item,
        old: &str,
    ) -> Result<()> {
        self.actions.push(Action::Replace { id, revision });
        old.hash(&mut self.stored);
        let mut rows = conn.prepare_cached(
            "SELECT hid, note, status, card_key FROM highlight_notes WHERE item_id = ?1 ORDER BY hid",
        )?;
        let mut rows = rows.query(params![id])?;
        while let Some(row) = rows.next()? {
            for column in 0..4 {
                row.get::<_, String>(column)?.hash(&mut self.stored);
            }
        }
        // `edited`: the app saved a change since the last import, so that work is what is lost.
        // A revision that only renames the key (a topic merge, a restore) is not such a change.
        // `own`: all of it came from the user or the app (what `note_own` asks).
        let (edited, own): (bool, bool) = conn.query_row(
            "SELECT ifnull(max(CASE
                        WHEN b.source = 'edit' AND r.revision > (
                            SELECT ifnull(max(n.revision), 0)
                            FROM item_revisions n LEFT JOIN import_batches nb ON nb.id = n.batch_id
                            WHERE n.item_id = ?1 AND nb.source IS NOT 'edit')
                        THEN CASE
                            -- Damaged or missing content counts as a change.
                            WHEN NOT (json_valid(r.content) AND ifnull(json_valid(p.content), 0))
                                THEN r.revision
                            WHEN NOT (json_extract(r.content, '$.key') IS NOT
                                          json_extract(p.content, '$.key')
                                      AND json_remove(r.content, '$.key') IS
                                          json_remove(p.content, '$.key'))
                                THEN r.revision
                        END END), 0)
                      > ifnull(max(CASE WHEN b.source IS NOT 'edit' THEN r.revision END), 0),
                    ifnull(min(b.source IN ('edit', 'seed')), 0)
             FROM item_revisions r LEFT JOIN import_batches b ON b.id = r.batch_id
             LEFT JOIN item_revisions p ON p.item_id = r.item_id AND p.revision = r.revision - 1
             WHERE r.item_id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        self.edited += usize::from(edited);
        if let Item::Note { body, .. } = item
            && own
            && format::has_code(body)
        {
            self.own_code_notes += 1;
        }
        if matches!(item, Item::Challenge { .. }) {
            if self.solved.is_none() {
                let solved = conn
                    .prepare(
                        "SELECT item_id, revision FROM review_log
                         WHERE source = 'challenge' AND rating >= 3",
                    )?
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                self.solved = Some(solved);
            }
            let solved = self.solved.as_ref();
            self.solved_lost += usize::from(solved.is_some_and(|s| s.contains(&(id, revision))));
        }
        if self.replacements.len() < MAX_LISTED {
            self.replacements.push(Replacement {
                kind: item.kind(),
                old: label(&serde_json::from_str(old)?),
                new: label(&serde_json::to_value(item)?),
                edited,
            });
        }
        Ok(())
    }
}

/// A name without case, accents or odd spaces, for comparing how it looks.
fn plain(name: &str) -> Vec<char> {
    let spaced = name.split_whitespace().collect::<Vec<_>>().join(" ");
    spaced
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// Whether two plain names are likely the same name mistyped: one change for a short name, two for
/// a longer one. Names of one or two characters must be equal.
fn close(a: &[char], b: &[char]) -> bool {
    if a == b {
        return true;
    }
    let shortest = a.len().min(b.len());
    let allowed = match shortest {
        0..=2 => 0,
        3..=4 => 1,
        _ => 2,
    };
    if allowed == 0 || a.len().abs_diff(b.len()) > allowed || a.len().max(b.len()) > MAX_COMPARED {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = previous + usize::from(x != y);
            previous = row[j + 1];
            row[j + 1] = cost.min(row[j] + 1).min(previous + 1);
        }
    }
    row[b.len()] <= allowed
}

/// Existing topics a new destination may have meant, as lists of names: close spellings beside the
/// first new level, then the same name anywhere else. Empty when nothing is new.
fn similar_topics(
    conn: &Connection,
    wanted: &[String],
    ids: &[Option<i64>],
) -> Result<Vec<Vec<String>>> {
    let Some(first_new) = ids.iter().position(Option::is_none) else {
        return Ok(Vec::new());
    };
    let parent = first_new.checked_sub(1).and_then(|i| ids[i]);
    let topics: Vec<(i64, Option<i64>, String)> = conn
        .prepare("SELECT id, parent_id, name FROM live_topics ORDER BY name_fold, id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let by_id: HashMap<i64, (Option<i64>, &str)> = topics
        .iter()
        .map(|(id, parent, name)| (*id, (*parent, name.as_str())))
        .collect();
    let new_name = plain(&wanted[first_new]);
    let leaf = wanted.last().map(|name| plain(name)).unwrap_or_default();
    let beside = topics
        .iter()
        .filter(|(_, above, name)| *above == parent && close(&plain(name), &new_name));
    let elsewhere = topics.iter().filter(|(_, above, name)| {
        let name = plain(name);
        *above != parent && (name == new_name || name == leaf)
    });
    Ok(beside
        .chain(elsewhere)
        .take(MAX_SIMILAR)
        .map(|(id, _, _)| {
            let mut names = Vec::new();
            let mut at = Some(*id);
            // A profile from elsewhere could hold a loop; no real path is longer than the limit.
            while let Some((above, name)) = at.and_then(|id| by_id.get(&id)) {
                names.push(cut(name));
                if names.len() == format::MAX_DEPTH {
                    break;
                }
                at = *above;
            }
            names.reverse();
            names
        })
        .collect())
}

/// How many highlights of an item have a note, a status and a card.
pub(crate) fn highlight_rows(conn: &Connection, item: i64) -> Result<Lost> {
    Ok(conn.query_row(
        "SELECT ifnull(sum(note <> ''), 0), ifnull(sum(status <> ''), 0), ifnull(sum(card_key <> ''), 0)
         FROM highlight_notes WHERE item_id = ?1",
        params![item],
        |r| {
            Ok(Lost {
                notes: r.get::<_, i64>(0)? as usize,
                statuses: r.get::<_, i64>(1)? as usize,
                cards: r.get::<_, i64>(2)? as usize,
            })
        },
    )?)
}

/// What names an item in a list: its title, front or prompt.
fn label(content: &serde_json::Value) -> String {
    ["title", "front", "prompt"]
        .iter()
        .find_map(|field| content.get(field).and_then(|v| v.as_str()))
        .map(cut)
        .unwrap_or_default()
}

pub(crate) fn cut(text: &str) -> String {
    match text.char_indices().nth(MAX_LABEL) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

/// A refusal with each of its lines cut: a line can quote a field name of any length.
fn bounded(error: Error) -> Error {
    let short = |line: String| match line.char_indices().nth(MAX_LINE) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    };
    match error {
        Error::Invalid(lines) => Error::Invalid(lines.into_iter().map(short).collect()),
        other => other,
    }
}

impl Db {
    /// Checks pasted text: the import is found in it, parsed and checked, as an import would read it.
    pub fn check_text(&mut self, text: &str) -> Result<ImportCheck> {
        let payload = format::extract(text)
            .and_then(format::parse)
            .map_err(bounded)?;
        self.check_import(&payload)
    }

    /// Imports a payload only if it still does what [`Db::check_import`] said, by the seal of that
    /// check. Any difference, in the profile or in the payload, saves nothing.
    pub fn import_checked(
        &mut self,
        payload: &format::Payload,
        source: &str,
        options: ImportOptions,
        seal: &str,
        now: i64,
    ) -> Result<ImportReport> {
        let shared = self.shared;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut trace = Trace::default();
        // A missing topic or a refusal here is a difference too: the check would have said it.
        let applied =
            crate::db::apply(&tx, shared, payload, source, options, now, Some(&mut trace))
                .map_err(|error| match error {
                    Error::MissingTopic { .. } | Error::Rejected(_) => Error::Changed,
                    other => other,
                })?;
        if !applied.blocked.is_empty() || trace.seal(payload, applied.report.duplicates)? != seal {
            return Err(Error::Changed);
        }
        if !trace.clashes.is_empty() {
            return Err(Error::Rejected(
                "a key belongs to an item of another type".into(),
            ));
        }
        tx.commit()?;
        Ok(applied.report)
    }

    /// What importing the payload would do if missing topics were created and existing keys
    /// replaced. It runs the import and rolls it back, so it takes the write lock as long as an
    /// import would, and nothing is ever saved.
    pub fn check_import(&mut self, payload: &format::Payload) -> Result<ImportCheck> {
        let options = ImportOptions {
            create_topics: true,
            update_existing: true,
        };
        let shared = self.shared;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut trace = Trace::default();
        // The source and time are of rows that are rolled back.
        let applied = crate::db::apply(&tx, shared, payload, "app", options, 0, Some(&mut trace))?;
        tx.rollback()?;
        // Read after the rollback, so the topics the check made for a moment are not among them.
        let similar = similar_topics(&self.conn, &payload.topic, &trace.ids)?;

        let report = applied.report;
        let mut kinds: Vec<KindCount> = Vec::new();
        for item in &payload.items {
            match kinds.iter_mut().find(|k| k.kind == item.kind()) {
                Some(found) => found.count += 1,
                None => kinds.push(KindCount {
                    kind: item.kind(),
                    count: 1,
                }),
            }
        }
        let topic_id = match trace.ids.last() {
            Some(id) => *id,
            None => None,
        };
        let code_items = payload
            .items
            .iter()
            .filter(|i| matches!(i, Item::Challenge { .. } | Item::Code { .. }))
            .count();
        let fix = (!trace.clashes.is_empty()).then(|| {
            let mut lines: Vec<String> = trace
                .clashes
                .iter()
                .map(|c| {
                    format!(
                        "key \"{}\" belongs to a {} and cannot become a {}; use another key",
                        c.key, c.from, c.to
                    )
                })
                .collect();
            let hidden = trace.clash_count - trace.clashes.len();
            if hidden > 0 {
                lines.push(format!("and {hidden} more"));
            }
            crate::prompt::fix_request(&lines)
        });
        Ok(ImportCheck {
            fix,
            seal: trace.seal(payload, report.duplicates)?,
            levels: trace.levels,
            topic_id,
            similar,
            kinds,
            added: report.added,
            replaced: report.updated,
            unchanged: report.unchanged,
            duplicates: report.duplicates,
            replacements: trace.replacements,
            edited: trace.edited,
            lost: trace.lost,
            solved_lost: trace.solved_lost,
            own_code_notes: trace.own_code_notes,
            clashes: trace.clashes,
            clash_count: trace.clash_count,
            code_items,
        })
    }
}
