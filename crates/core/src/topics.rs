//! Changing the topic tree. Items keep their ids, so history and schedules follow them.

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::format::{self, Item, MAX_DEPTH};
use crate::{Db, Error, Result};

/// Which way to move a topic among its siblings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
}

/// The position after the last sibling under `parent`, for a topic that goes at the end.
pub(crate) fn next_position(conn: &Connection, parent: Option<i64>) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT ifnull(max(position) + 1, 0) FROM live_topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0)",
        params![parent],
        |r| r.get(0),
    )?)
}

#[derive(Debug, Default, Serialize)]
pub struct MergeReport {
    pub items_moved: usize,
    /// Keys changed because both topics used them, as "old -> new".
    pub renamed_keys: Vec<String>,
}

impl Db {
    pub fn create_topic(&mut self, parent: Option<i64>, name: &str) -> Result<i64> {
        let name = format::topic_name(name)?;
        let tx = self.write()?;
        if let Some(parent) = parent {
            exists(&tx, parent)?;
        }
        check_depth(depth(&tx, parent)? + 1)?;
        check_free(&tx, parent, &name, None)?;
        let position = next_position(&tx, parent)?;
        tx.execute(
            "INSERT INTO topics (parent_id, name, name_fold, position) VALUES (?1, ?2, ?3, ?4)",
            params![parent, name, name.to_lowercase(), position],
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
        let position = next_position(&tx, parent)?;
        tx.execute(
            "UPDATE topics SET parent_id = ?1, position = ?2 WHERE id = ?3",
            params![parent, position, id],
        )?;
        Ok(tx.commit()?)
    }

    /// Moves a topic one place up or down among its siblings. At either end nothing changes.
    /// Siblings are renumbered first, so topics that never had an order (all at 0, shown
    /// alphabetically) get one that matches what the user sees.
    pub fn reorder_topic(&mut self, id: i64, direction: Direction) -> Result<()> {
        let tx = self.write()?;
        let parent = exists(&tx, id)?;
        let siblings: Vec<i64> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM live_topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0)
                 ORDER BY position, name_fold",
            )?;
            stmt.query_map(params![parent], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let at = siblings.iter().position(|s| *s == id).expect("sibling");
        let mut order = siblings;
        let to = match direction {
            Direction::Up if at > 0 => at - 1,
            Direction::Down if at + 1 < order.len() => at + 1,
            _ => return Ok(()),
        };
        order.swap(at, to);
        for (position, sibling) in order.iter().enumerate() {
            tx.execute(
                "UPDATE topics SET position = ?1 WHERE id = ?2",
                params![position as i64, sibling],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// Moves everything in `source` into `target`, then removes `source`.
    pub fn merge_topic(&mut self, source: i64, target: i64, now: i64) -> Result<MergeReport> {
        let tx = self.write()?;
        exists(&tx, source)?;
        exists(&tx, target)?;
        if is_within(&tx, target, source)? {
            return Err(Error::Rejected(
                "a topic cannot be merged into itself or its own subtopics".into(),
            ));
        }
        let mut report = MergeReport::default();
        merge(&tx, source, target, now, &mut report)?;
        tx.commit()?;
        Ok(report)
    }

    /// Removes a topic. Content is never destroyed: unless the topic is empty,
    /// it moves to `destination`.
    pub fn delete_topic(
        &mut self,
        id: i64,
        destination: Option<i64>,
        now: i64,
    ) -> Result<MergeReport> {
        if let Some(destination) = destination {
            return self.merge_topic(id, destination, now);
        }
        let tx = self.write()?;
        exists(&tx, id)?;
        let used: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM items WHERE topic_id = ?1)
                 OR EXISTS (SELECT 1 FROM topics WHERE parent_id = ?1)",
            params![id],
            |r| r.get(0),
        )?;
        if used {
            return Err(Error::Rejected(
                "choose where this topic's content should go".into(),
            ));
        }
        tx.execute("DELETE FROM topics WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(MergeReport::default())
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
        "SELECT parent_id FROM live_topics WHERE id = ?1",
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
        "SELECT EXISTS (SELECT 1 FROM live_topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0)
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

/// Merges `source` into `target`, joining subtopics that share a name.
fn merge(
    conn: &Connection,
    source: i64,
    target: i64,
    now: i64,
    report: &mut MergeReport,
) -> Result<()> {
    // Frees the source's name, in case one of its subtopics has the same one and moves beside it.
    conn.execute(
        "UPDATE topics SET name_fold = char(1) || id WHERE id = ?1",
        params![source],
    )?;
    move_items(conn, source, target, now, report)?;

    // Trashed subtopics come along too, so none is left under a topic that is gone.
    let children = {
        let mut stmt = conn.prepare(
            "SELECT id, name_fold, trash_id IS NOT NULL FROM topics WHERE parent_id = ?1",
        )?;
        stmt.query_map(params![source], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (child, fold, trashed) in children {
        // A trashed one is never joined with a live topic of the same name.
        let twin: Option<i64> = if trashed {
            None
        } else {
            conn.query_row(
                "SELECT id FROM live_topics WHERE parent_id = ?1 AND name_fold = ?2",
                params![target, fold],
                |r| r.get(0),
            )
            .optional()?
        };
        match twin {
            Some(twin) => merge(conn, child, twin, now, report)?,
            None => {
                check_depth(depth(conn, Some(target))? + height(conn, child)?)?;
                let position = next_position(conn, Some(target))?;
                conn.execute(
                    "UPDATE topics SET parent_id = ?1, position = ?2 WHERE id = ?3",
                    params![target, position, child],
                )?;
            }
        }
    }
    // Past exams follow the content. One that had chosen both keeps the target once: its other
    // row goes with the source.
    conn.execute(
        "UPDATE OR IGNORE exam_topics SET topic_id = ?1 WHERE topic_id = ?2",
        params![target, source],
    )?;
    conn.execute("DELETE FROM topics WHERE id = ?1", params![source])?;
    Ok(())
}

fn move_items(
    conn: &Connection,
    source: i64,
    target: i64,
    now: i64,
    report: &mut MergeReport,
) -> Result<()> {
    let items = {
        let mut stmt = conn.prepare(
            "SELECT id, key, revision, trash_id IS NOT NULL FROM items WHERE topic_id = ?1",
        )?;
        stmt.query_map(params![source], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let used = |key: &str| -> Result<bool> {
        Ok(conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM live_items WHERE topic_id IN (?1, ?2) AND key = ?3)",
            params![source, target, key],
            |r| r.get(0),
        )?)
    };
    let mut batch = None;
    for (id, key, revision, trashed) in items {
        // What is in the Trash goes along quietly: no clash, no rename, not counted as moved.
        if trashed {
            conn.execute(
                "UPDATE items SET topic_id = ?1 WHERE id = ?2",
                params![target, id],
            )?;
            continue;
        }
        let clash = match &key {
            Some(key) => conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM live_items WHERE topic_id = ?1 AND key = ?2)",
                params![target, key],
                |r| r.get::<_, bool>(0),
            )?,
            None => false,
        };
        if let (true, Some(old)) = (clash, key) {
            let mut n = 2;
            while used(&format!("{old}-{n}"))? {
                n += 1;
            }
            let new = format!("{old}-{n}");
            // The key is part of the content, so changing it is a new revision.
            // Read only now: contents can be large, and most items do not clash.
            let content: String = conn.query_row(
                "SELECT content FROM items WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )?;
            let mut value: serde_json::Value = serde_json::from_str(&content)?;
            value
                .as_object_mut()
                .ok_or_else(|| Error::Rejected("an item to be merged is damaged".into()))?
                .insert("key".into(), new.clone().into());
            let content = serde_json::to_string(&serde_json::from_value::<Item>(value)?)?;
            let batch = match batch {
                Some(id) => id,
                None => *batch.insert(crate::notes::edit_batch(conn, now)?),
            };
            conn.execute(
                "UPDATE items SET topic_id = ?1, key = ?2, content = ?3, revision = ?4 WHERE id = ?5",
                params![target, new, content, revision + 1, id],
            )?;
            conn.execute(
                "INSERT INTO item_revisions (item_id, revision, content, batch_id) VALUES (?1, ?2, ?3, ?4)",
                params![id, revision + 1, content, batch],
            )?;
            report.renamed_keys.push(format!("{old} -> {new}"));
        } else {
            conn.execute(
                "UPDATE items SET topic_id = ?1 WHERE id = ?2",
                params![target, id],
            )?;
        }
        report.items_moved += 1;
    }
    Ok(())
}
