//! Changing the topic tree. Items keep their ids, so history and schedules follow them.

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::format::{self, MAX_DEPTH};
use crate::{Db, Error, Result};

impl Db {
    pub fn create_topic(&mut self, parent: Option<i64>, name: &str) -> Result<i64> {
        let name = format::topic_name(name)?;
        let tx = self.write()?;
        if let Some(parent) = parent {
            exists(&tx, parent)?;
        }
        check_depth(depth(&tx, parent)? + 1)?;
        check_free(&tx, parent, &name, None)?;
        tx.execute(
            "INSERT INTO topics (parent_id, name, name_fold) VALUES (?1, ?2, ?3)",
            params![parent, name, name.to_lowercase()],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    pub fn rename_topic(&mut self, id: i64, name: &str) -> Result<()> {
        let name = format::topic_name(name)?;
        let tx = self.write()?;
        let parent = exists(&tx, id)?;
        check_free(&tx, parent, &name, Some(id))?;
        tx.execute(
            "UPDATE topics SET name = ?1, name_fold = ?2 WHERE id = ?3",
            params![name, name.to_lowercase(), id],
        )?;
        Ok(tx.commit()?)
    }

    /// Moves a topic and everything under it. `None` is the top level.
    pub fn move_topic(&mut self, id: i64, parent: Option<i64>) -> Result<()> {
        let tx = self.write()?;
        exists(&tx, id)?;
        if let Some(parent) = parent {
            exists(&tx, parent)?;
            if is_within(&tx, parent, id)? {
                return Err(Error::Rejected("a topic cannot move into itself".into()));
            }
        }
        let name: String =
            tx.query_row("SELECT name FROM topics WHERE id = ?1", params![id], |r| {
                r.get(0)
            })?;
        check_free(&tx, parent, &name, Some(id))?;
        check_depth(depth(&tx, parent)? + height(&tx, id)?)?;
        tx.execute(
            "UPDATE topics SET parent_id = ?1 WHERE id = ?2",
            params![parent, id],
        )?;
        Ok(tx.commit()?)
    }

    fn write(&mut self) -> Result<Transaction<'_>> {
        Ok(self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?)
    }
}

/// The parent of an existing topic.
fn exists(conn: &Connection, id: i64) -> Result<Option<i64>> {
    conn.query_row(
        "SELECT parent_id FROM topics WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| Error::Rejected("this topic no longer exists".into()))
}

/// Levels from the top down to `id`, counting it. Zero for the top level.
fn depth(conn: &Connection, id: Option<i64>) -> Result<usize> {
    let mut count = 0;
    let mut current = id;
    while let Some(id) = current {
        current = exists(conn, id)?;
        count += 1;
    }
    Ok(count)
}

fn check_depth(levels: usize) -> Result<()> {
    if levels > MAX_DEPTH {
        return Err(Error::Rejected(format!(
            "topics can be {MAX_DEPTH} levels deep at most"
        )));
    }
    Ok(())
}

/// Sibling names are unique, ignoring case.
fn check_free(
    conn: &Connection,
    parent: Option<i64>,
    name: &str,
    except: Option<i64>,
) -> Result<()> {
    let taken: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0)
         AND name_fold = ?2 AND id != ifnull(?3, 0))",
        params![parent, name.to_lowercase(), except],
        |r| r.get(0),
    )?;
    if taken {
        return Err(Error::Rejected(format!(
            "a topic named \"{name}\" is already there; merge them instead"
        )));
    }
    Ok(())
}

/// Whether `id` is `root` or sits somewhere under it.
fn is_within(conn: &Connection, id: i64, root: i64) -> Result<bool> {
    let mut current = Some(id);
    while let Some(id) = current {
        if id == root {
            return Ok(true);
        }
        current = exists(conn, id)?;
    }
    Ok(false)
}

/// Levels in the subtree starting at `id`, counting it.
fn height(conn: &Connection, id: i64) -> Result<usize> {
    let levels: i64 = conn.query_row(
        "WITH RECURSIVE sub(id, level) AS (
           SELECT ?1, 1 UNION ALL
           SELECT t.id, sub.level + 1 FROM topics t JOIN sub ON t.parent_id = sub.id)
         SELECT max(level) FROM sub",
        params![id],
        |r| r.get(0),
    )?;
    Ok(levels as usize)
}
