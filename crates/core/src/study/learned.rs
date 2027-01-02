//! The learned flag: the user's own progress on a note, a card or a question.
//!
//! It lives in its own table, so setting it creates no revision, is never exported, and does not
//! touch the schedule or the review log. A row means learned; no row means active.

use rusqlite::params;

use crate::{Db, Error, Result};

/// Most items one call can change, so a request stays small.
pub const MAX_IDS: usize = 500;

/// Kinds that can be learned. Drawings and challenges are left out for now.
const LEARNABLE: &str = "('note', 'card', 'multiple_choice')";

impl Db {
    pub(crate) fn is_learned(&self, id: i64) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM learned WHERE item_id = ?1)",
            params![id],
            |r| r.get(0),
        )?)
    }

    /// Marks the items as learned (keeping the time of an earlier mark), or makes them active.
    /// All or nothing: an id that does not exist, or whose kind cannot be learned, changes nothing.
    pub fn set_learned(&mut self, ids: &[i64], learned: bool, now: i64) -> Result<()> {
        if ids.len() > MAX_IDS {
            return Err(Error::Rejected(format!(
                "at most {MAX_IDS} items can be changed at once"
            )));
        }
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for id in ids {
            crate::trash::refuse_trashed(&tx, *id)?;
            let found: i64 = tx.query_row(
                &format!("SELECT count(*) FROM live_items WHERE id = ?1 AND kind IN {LEARNABLE}"),
                params![id],
                |r| r.get(0),
            )?;
            if found == 0 {
                return Err(Error::Rejected(format!(
                    "item {id} does not exist or cannot be marked as learned"
                )));
            }
            if learned {
                tx.execute(
                    "INSERT INTO learned (item_id, at) VALUES (?1, ?2)
                     ON CONFLICT (item_id) DO NOTHING",
                    params![id, now],
                )?;
            } else {
                tx.execute("DELETE FROM learned WHERE item_id = ?1", params![id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/study/learned.rs"]
mod tests;
