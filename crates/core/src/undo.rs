//! Taking back what an AI agent imported: one batch at a time, never at the cost of work the user
//! did afterwards.

use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use crate::agent::clean;
use crate::{Db, Error, Result};

/// Most batches listed at once.
pub const MAX_BATCHES: usize = 50;
/// Characters of a client name that reach the interface.
const MAX_SOURCE: usize = 200;

/// An import made through MCP, as the list in Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentBatch {
    pub id: i64,
    /// `mcp:<client name>`, cleaned and cut.
    pub source: String,
    pub created_at: i64,
    /// Items the batch created, counted from its revision 1 rows, whether or not they have been used since.
    pub added: i64,
    /// Items the batch replaced.
    pub updated: i64,
}

/// What an undo did. `kept` counts items it left alone because the user used or edited them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UndoReport {
    pub removed: i64,
    pub restored: i64,
    pub kept: i64,
    /// The ids of the removed items, so the app can drop what it keeps in memory for them.
    pub removed_items: Vec<i64>,
}

impl Db {
    /// The newest agent imports, newest first.
    pub fn agent_batches(&self) -> Result<Vec<AgentBatch>> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.source, b.created_at,
                    (SELECT COUNT(*) FROM item_revisions r WHERE r.batch_id = b.id AND r.revision = 1),
                    (SELECT COUNT(*) FROM item_revisions r WHERE r.batch_id = b.id AND r.revision > 1)
             FROM import_batches b
             WHERE b.source LIKE 'mcp:%'
               AND b.id IN (SELECT batch_id FROM item_revisions)
             ORDER BY b.id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([MAX_BATCHES as i64], |r| {
            Ok(AgentBatch {
                id: r.get(0)?,
                source: clean(&r.get::<_, String>(1)?, MAX_SOURCE),
                created_at: r.get(2)?,
                added: r.get(3)?,
                updated: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Removes what an agent batch added and puts back what it replaced, in one transaction.
    /// An item is left alone when it has a review or an exam answer, is marked as learned, has
    /// highlight notes or a video transcript, is in the Trash, was moved to another topic, or was
    /// changed after the batch; the batch stays listed while anything is left, so the rest can be
    /// dealt with later.
    pub fn undo_batch(&mut self, batch: i64) -> Result<UndoReport> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let source: Option<String> = tx
            .query_row(
                "SELECT source FROM import_batches WHERE id = ?1",
                [batch],
                |r| r.get(0),
            )
            .optional()?;
        match source {
            Some(s) if s.starts_with("mcp:") => {}
            _ => return Err(Error::Rejected("that import cannot be undone".into())),
        }
        let touched: Vec<(i64, i64)> = {
            let mut stmt = tx.prepare(
                "SELECT item_id, revision FROM item_revisions WHERE batch_id = ?1 ORDER BY item_id",
            )?;
            stmt.query_map([batch], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<std::result::Result<_, _>>()?
        };
        // One import covers one topic, so the topic most of its items are in is where it put them.
        // An item found elsewhere was moved by the user.
        let mut homes: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
        for (item, _) in &touched {
            let topic: i64 =
                tx.query_row("SELECT topic_id FROM items WHERE id = ?1", [item], |r| {
                    r.get(0)
                })?;
            *homes.entry(topic).or_default() += 1;
        }
        let home = homes.iter().max_by_key(|(_, n)| **n).map(|(t, _)| *t);
        let mut report = UndoReport::default();
        for (item, revision) in touched {
            let topic: i64 =
                tx.query_row("SELECT topic_id FROM items WHERE id = ?1", [item], |r| {
                    r.get(0)
                })?;
            let current: i64 =
                tx.query_row("SELECT revision FROM items WHERE id = ?1", [item], |r| {
                    r.get(0)
                })?;
            let used: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM review_log WHERE item_id = ?1 AND revision >= ?2)
                     OR EXISTS (SELECT 1 FROM exam_questions WHERE item_id = ?1 AND revision >= ?2)
                     OR EXISTS (SELECT 1 FROM learned WHERE item_id = ?1)
                     OR EXISTS (SELECT 1 FROM highlight_notes WHERE item_id = ?1)
                     OR EXISTS (SELECT 1 FROM video_transcripts WHERE item_id = ?1)",
                params![item, revision],
                |r| r.get(0),
            )?;
            // What the user put in the Trash is theirs to decide: it stays there.
            let trashed: bool = tx.query_row(
                "SELECT trash_id IS NOT NULL FROM items WHERE id = ?1",
                [item],
                |r| r.get(0),
            )?;
            if trashed || current != revision || used || Some(topic) != home {
                report.kept += 1;
            } else if revision == 1 {
                tx.execute("DELETE FROM schedule WHERE item_id = ?1", [item])?;
                tx.execute("DELETE FROM item_revisions WHERE item_id = ?1", [item])?;
                crate::trash::mark_removed(&tx, item)?;
                tx.execute("DELETE FROM items WHERE id = ?1", [item])?;
                report.removed += 1;
                report.removed_items.push(item);
            } else {
                let before: String = tx.query_row(
                    "SELECT content FROM item_revisions WHERE item_id = ?1 AND revision = ?2",
                    params![item, revision - 1],
                    |r| r.get(0),
                )?;
                tx.execute(
                    "UPDATE items SET content = ?1, revision = ?2 WHERE id = ?3",
                    params![before, revision - 1, item],
                )?;
                tx.execute(
                    "DELETE FROM item_revisions WHERE item_id = ?1 AND revision = ?2",
                    params![item, revision],
                )?;
                report.restored += 1;
            }
        }
        if report.kept == 0 {
            tx.execute("DELETE FROM import_batches WHERE id = ?1", [batch])?;
        }
        tx.commit()?;
        Ok(report)
    }
}

#[cfg(test)]
#[path = "../tests/unit/undo.rs"]
mod tests;
