//! What an import would do, found by running it and rolling it back, so the check and the import are
//! the same code. The result carries a seal of the outcome, which the import can be held to.

use std::hash::{DefaultHasher, Hash, Hasher};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use crate::db::{ImportOptions, ImportReport};
use crate::format::{self, Item};
use crate::{Db, Error, Result};

/// Most replaced items and type clashes listed. The totals always count all of them.
pub const MAX_LISTED: usize = 20;
/// Characters of a title or key sent to the interface.
const MAX_LABEL: usize = 200;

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
    /// The user changed it in the app at some point.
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
    /// Replaced notes of the user's own whose code will ask for consent from now on.
    pub own_code_notes: usize,
    pub clashes: Vec<Clash>,
    /// Challenges and code items.
    pub code_items: usize,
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
        // Every revision of the item: was any written in the app, and did all of it come from the
        // user or the app (what `note_own` asks).
        let (edited, own): (bool, bool) = conn.query_row(
            "SELECT ifnull(max(b.source = 'edit'), 0), ifnull(min(b.source IN ('edit', 'seed')), 0)
             FROM item_revisions r LEFT JOIN import_batches b ON b.id = r.batch_id
             WHERE r.item_id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        self.edited += usize::from(edited);
        if matches!(item, Item::Note { .. }) && own && old.contains("```") {
            self.own_code_notes += 1;
        }
        if matches!(item, Item::Challenge { .. }) {
            let solved: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM review_log WHERE item_id = ?1 AND revision = ?2
                       AND source = 'challenge' AND rating >= 3 LIMIT 1",
                    params![id, revision],
                    |r| r.get(0),
                )
                .optional()?;
            self.solved_lost += usize::from(solved.is_some());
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

impl Db {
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
        Ok(ImportCheck {
            seal: trace.seal(payload, report.duplicates)?,
            levels: trace.levels,
            topic_id,
            similar: Vec::new(),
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
            code_items,
        })
    }
}
