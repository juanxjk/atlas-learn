//! The trash, and the ids of items that are gone.

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::format::{Item, MAX_DEPTH, MAX_TEXT};
use crate::{Db, Error, Result};

/// The views every read of items and topics goes through: what is not in the Trash. They are
/// temporary, so they are never stored in the file and a file from elsewhere cannot define them
/// (an unqualified name finds the temporary one first).
pub(crate) fn create_views(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TEMP VIEW IF NOT EXISTS live_items AS
           SELECT * FROM main.items WHERE trash_id IS NULL;
         CREATE TEMP VIEW IF NOT EXISTS live_topics AS
           SELECT * FROM main.topics WHERE trash_id IS NULL;",
    )?;
    Ok(())
}

/// Refuses an item that is in the Trash. An item that does not exist passes: the caller says so.
pub(crate) fn refuse_trashed(conn: &Connection, id: i64) -> Result<()> {
    let trashed: Option<bool> = conn
        .query_row(
            "SELECT trash_id IS NOT NULL FROM items WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if trashed == Some(true) {
        return Err(Error::Trashed);
    }
    Ok(())
}

impl Db {
    /// Moves one item to the Trash and returns the entry that holds it. The item keeps its id,
    /// schedule, history, highlights and transcripts.
    pub fn trash_item(&mut self, id: i64, now: i64) -> Result<i64> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        refuse_trashed(&tx, id)?;
        let entry = new_entry(&tx, None, now)?;
        let moved = tx.execute(
            "UPDATE items SET trash_id = ?1 WHERE id = ?2 AND trash_id IS NULL",
            params![entry, id],
        )?;
        if moved == 0 {
            return Err(Error::Rejected("this item no longer exists".into()));
        }
        tx.commit()?;
        Ok(entry)
    }

    /// Moves a topic, its subtopics and their items to the Trash under one new entry, and returns
    /// it. What was already there keeps its own entry.
    pub fn trash_topic(&mut self, id: i64, now: i64) -> Result<i64> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !is_live_topic(&tx, id)? {
            return Err(Error::Rejected("this topic no longer exists".into()));
        }
        let entry = new_entry(&tx, Some(id), now)?;
        // `UNION` stops at a loop of parents, which only a damaged file could hold.
        tx.execute(
            "WITH RECURSIVE sub(id) AS (
               SELECT ?2 UNION SELECT t.id FROM topics t JOIN sub ON t.parent_id = sub.id
               WHERE t.trash_id IS NULL)
             UPDATE topics SET trash_id = ?1 WHERE id IN sub",
            params![entry, id],
        )?;
        tx.execute(
            "UPDATE items SET trash_id = ?1 WHERE trash_id IS NULL
             AND topic_id IN (SELECT id FROM topics WHERE trash_id = ?1)",
            params![entry],
        )?;
        tx.commit()?;
        Ok(entry)
    }
}

/// Where a restored entry should go.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    /// Where it was.
    #[default]
    Original,
    /// The top level, for a topic only.
    Top,
    /// Into this topic.
    Topic(i64),
}

/// What [`Db::restore_entry`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Restored {
    /// Nothing changed: the place it was in is gone, or cannot take it. Ask where to put it.
    NeedsDestination,
    Item {
        id: i64,
        topic_id: i64,
        /// The new key, when the old one had been taken meanwhile.
        renamed_key: Option<String>,
        /// A renamed challenge: its solved mark and unsaved solution are gone.
        challenge_reset: bool,
    },
    Topic {
        id: i64,
        /// The new name, when a topic beside it had taken the old one meanwhile.
        renamed: Option<String>,
    },
}

/// One thing in the Trash, as its list shows it. Never a body, test or scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrashEntry {
    pub id: i64,
    pub at: i64,
    /// The kind of the item, or `topic`.
    pub kind: String,
    /// The title, front or prompt of the item, or the name of the topic, cut.
    pub title: String,
    /// Names of the topics above it, from the top.
    pub path: Vec<String>,
    /// Items inside a topic entry.
    pub items: i64,
    /// Subtopics inside a topic entry.
    pub subtopics: i64,
}

fn gone() -> Error {
    Error::Rejected("this is no longer in the Trash".into())
}

/// The topic of an entry still listed: `Some` for a topic entry, `None` for an item entry.
fn listed_entry(conn: &Connection, entry: i64) -> Result<Option<i64>> {
    conn.query_row(
        "SELECT topic_id FROM trash WHERE id = ?1 AND purged = 0",
        [entry],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(gone)
}

fn is_live_topic(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM live_topics WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?)
}

/// `text` followed by `suffix`, cut by whole characters so it stays within the limit of a text.
fn with_suffix(text: &str, suffix: &str) -> String {
    let room = MAX_TEXT - suffix.chars().count();
    let mut out: String = text.chars().take(room).collect();
    out.push_str(suffix);
    out
}

/// An entry for one item holds exactly one. A damaged file could hold more, and the list would
/// show only one of them, so such an entry is neither restored nor purged.
fn refuse_crowded(conn: &Connection, entry: i64) -> Result<()> {
    let held: i64 = conn.query_row(
        "SELECT count(*) FROM items WHERE trash_id = ?1",
        [entry],
        |r| r.get(0),
    )?;
    if held > 1 {
        return Err(Error::Rejected("this entry of the Trash is damaged".into()));
    }
    Ok(())
}

fn restore_item(
    tx: &Transaction,
    entry: i64,
    destination: Destination,
    now: i64,
) -> Result<Restored> {
    let (id, home, kind, key, revision): (i64, i64, String, Option<String>, i64) = tx
        .query_row(
            "SELECT id, topic_id, kind, key, revision FROM items WHERE trash_id = ?1",
            [entry],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(gone)?;
    let topic = match destination {
        Destination::Original if is_live_topic(tx, home)? => home,
        Destination::Original | Destination::Top => return Ok(Restored::NeedsDestination),
        Destination::Topic(topic) if is_live_topic(tx, topic)? => topic,
        Destination::Topic(_) => {
            return Err(Error::Rejected("this topic no longer exists".into()));
        }
    };
    let taken = |key: &str| -> Result<bool> {
        Ok(tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM live_items WHERE topic_id = ?1 AND key = ?2)",
            params![topic, key],
            |r| r.get(0),
        )?)
    };
    let mut renamed_key = None;
    if let Some(old) = key
        && taken(&old)?
    {
        let mut n = 2;
        let new = loop {
            let candidate = with_suffix(&old, &format!("-{n}"));
            if !taken(&candidate)? {
                break candidate;
            }
            n += 1;
        };
        // The key is part of the content, so changing it is a new revision, checked again.
        let content: String =
            tx.query_row("SELECT content FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })?;
        // Only the key changes, as for a merge. The content is not judged again: content that
        // today's rules refuse could then never be brought back.
        let mut value: serde_json::Value = serde_json::from_str(&content)?;
        value
            .as_object_mut()
            .ok_or_else(|| Error::Rejected("this entry of the Trash is damaged".into()))?
            .insert("key".into(), new.clone().into());
        let content = serde_json::to_string(&serde_json::from_value::<Item>(value)?)?;
        let batch = crate::items::edit_batch(tx, now)?;
        tx.execute(
            "UPDATE items SET key = ?1, content = ?2, revision = ?3 WHERE id = ?4",
            params![new, content, revision + 1, id],
        )?;
        crate::db::add_revision(tx, id, revision + 1, &content, batch)?;
        renamed_key = Some(new);
    }
    tx.execute(
        "UPDATE items SET topic_id = ?1, trash_id = NULL WHERE id = ?2",
        params![topic, id],
    )?;
    tx.execute("DELETE FROM trash WHERE id = ?1", [entry])?;
    Ok(Restored::Item {
        id,
        topic_id: topic,
        challenge_reset: renamed_key.is_some() && kind == "challenge",
        renamed_key,
    })
}

/// Levels from the top down to a live topic, counting it. A loop in a damaged file ends the walk.
fn depth_of(conn: &Connection, id: Option<i64>) -> Result<usize> {
    let mut levels = 0;
    let mut at = id;
    while let Some(id) = at {
        levels += 1;
        if levels > MAX_DEPTH {
            break;
        }
        at = conn.query_row("SELECT parent_id FROM topics WHERE id = ?1", [id], |r| {
            r.get(0)
        })?;
    }
    Ok(levels)
}

/// Levels in the tree under `id`, counting it, whatever is trashed included.
fn height_of(conn: &Connection, id: i64) -> Result<usize> {
    let levels: i64 = conn.query_row(
        "WITH RECURSIVE sub(id, level) AS (
           SELECT ?1, 1 UNION ALL
           SELECT t.id, sub.level + 1 FROM topics t JOIN sub ON t.parent_id = sub.id
           WHERE sub.level <= ?2)
         SELECT max(level) FROM sub",
        params![id, MAX_DEPTH as i64],
        |r| r.get(0),
    )?;
    Ok(levels as usize)
}

fn restore_topic(
    tx: &Transaction,
    entry: i64,
    id: i64,
    destination: Destination,
) -> Result<Restored> {
    let (home, name): (Option<i64>, String) = tx
        .query_row(
            "SELECT parent_id, name FROM topics WHERE id = ?1 AND trash_id = ?2",
            [id, entry],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(gone)?;
    let parent = match destination {
        Destination::Original => match home {
            Some(home) if !is_live_topic(tx, home)? => return Ok(Restored::NeedsDestination),
            home => home,
        },
        Destination::Top => None,
        Destination::Topic(topic) if is_live_topic(tx, topic)? => Some(topic),
        Destination::Topic(_) => {
            return Err(Error::Rejected("this topic no longer exists".into()));
        }
    };
    if depth_of(tx, parent)? + height_of(tx, id)? > MAX_DEPTH {
        if destination == Destination::Original {
            return Ok(Restored::NeedsDestination);
        }
        return Err(Error::Rejected(format!(
            "topics can be {MAX_DEPTH} levels deep at most"
        )));
    }
    let taken = |name: &str| -> Result<bool> {
        Ok(tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM live_topics
             WHERE ifnull(parent_id, 0) = ifnull(?1, 0) AND name_fold = ?2)",
            params![parent, name.to_lowercase()],
            |r| r.get(0),
        )?)
    };
    let mut renamed = None;
    if taken(&name)? {
        let mut n = 2;
        let new = loop {
            let candidate = with_suffix(&name, &format!(" ({n})"));
            if !taken(&candidate)? {
                break candidate;
            }
            n += 1;
        };
        renamed = Some(crate::format::topic_name(&new)?);
    }
    // The place among its siblings is kept when it goes back where it was.
    let position = if parent == home {
        None
    } else {
        Some(crate::topics::next_position(tx, parent)?)
    };
    // Still in the Trash here, so the name and place it has now cannot clash.
    let name = renamed.as_deref().unwrap_or(&name);
    tx.execute(
        "UPDATE topics SET parent_id = ?1, name = ?2, name_fold = ?3,
         position = ifnull(?4, position) WHERE id = ?5",
        params![parent, name, name.to_lowercase(), position, id],
    )?;
    tx.execute(
        "UPDATE items SET trash_id = NULL WHERE trash_id = ?1",
        [entry],
    )?;
    tx.execute(
        "UPDATE topics SET trash_id = NULL WHERE trash_id = ?1",
        [entry],
    )?;
    tx.execute("DELETE FROM trash WHERE id = ?1", [entry])?;
    Ok(Restored::Topic { id, renamed })
}

/// The names from the top down to `id`, hidden and trashed topics included. A file from elsewhere
/// could hold a loop, so the walk is bounded.
fn path_of(topics: &HashMap<i64, (Option<i64>, String)>, id: Option<i64>) -> Vec<String> {
    let mut path = Vec::new();
    let mut at = id;
    while let Some((parent, name)) = at.and_then(|id| topics.get(&id)) {
        path.push(crate::import_check::cut(name));
        if path.len() > MAX_DEPTH {
            break;
        }
        at = *parent;
    }
    path.reverse();
    path
}

impl Db {
    /// Brings an entry back with the same ids, history and order. `Restored::NeedsDestination`
    /// changes nothing.
    pub fn restore_entry(
        &mut self,
        entry: i64,
        destination: Destination,
        now: i64,
    ) -> Result<Restored> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let done = match listed_entry(&tx, entry)? {
            None => {
                refuse_crowded(&tx, entry)?;
                restore_item(&tx, entry, destination, now)?
            }
            Some(topic) => restore_topic(&tx, entry, topic, destination)?,
        };
        if done != Restored::NeedsDestination {
            // What was restored may have been all that held a hidden topic.
            sweep(&tx)?;
            tx.commit()?;
        }
        Ok(done)
    }

    /// Deletes entries of the Trash for good, with the history of their items, and returns the
    /// ids of the items. All or nothing: an id that is not listed any more (restored, purged or
    /// never there) refuses the whole call, so nothing unseen is removed. An id given twice counts
    /// once. Past exams lose the rows of those questions; their scores stay.
    pub fn purge_entries(&mut self, entries: &[i64]) -> Result<Vec<i64>> {
        let entries: BTreeSet<i64> = entries.iter().copied().collect();
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        // Overwrite what is freed, so it does not stay readable in the file.
        let before: i64 = self
            .conn
            .pragma_query_value(None, "secure_delete", |r| r.get(0))?;
        self.conn.pragma_update(None, "secure_delete", 1)?;
        let done = purge(&mut self.conn, &entries);
        self.conn.pragma_update(None, "secure_delete", before)?;
        let ids = done?;
        // Best effort: the pages are still in the log until it is cut. Another program reading
        // makes it wait and give up, and the deletion has happened either way.
        let _ = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        Ok(ids)
    }

    /// What is in the Trash, newest first.
    pub fn list_trash(&self) -> Result<Vec<TrashEntry>> {
        // One snapshot, so the entries and what they hold agree.
        let tx = self.conn.unchecked_transaction()?;
        let topics: HashMap<i64, (Option<i64>, String)> = tx
            .prepare("SELECT id, parent_id, name FROM topics")?
            .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        let count = |sql: &str| -> Result<HashMap<i64, i64>> {
            Ok(tx
                .prepare(sql)?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?)
        };
        let items = count(
            "SELECT trash_id, count(*) FROM items WHERE trash_id IS NOT NULL GROUP BY trash_id",
        )?;
        let inside = count(
            "SELECT trash_id, count(*) FROM topics WHERE trash_id IS NOT NULL GROUP BY trash_id",
        )?;
        // SQLite takes the title out, so no body or scene is brought into Rust.
        let mut titles: HashMap<i64, (String, i64, String)> = HashMap::new();
        let mut stmt = tx.prepare(
            "SELECT i.trash_id,
                    CASE WHEN i.kind IN ('note', 'card', 'multiple_choice', 'challenge', 'code', 'drawing')
                         THEN i.kind ELSE 'note' END,
                    i.topic_id,
                    CASE WHEN json_valid(i.content) THEN CAST(substr(coalesce(
                        json_extract(i.content, '$.title'), json_extract(i.content, '$.front'),
                        json_extract(i.content, '$.prompt'), ''), 1, 300) AS TEXT) ELSE '' END
             FROM items i JOIN trash t ON t.id = i.trash_id
             WHERE t.topic_id IS NULL AND t.purged = 0",
        )?;
        for row in stmt.query_map([], |r| {
            Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)))
        })? {
            let (entry, found) = row?;
            titles.insert(entry, found);
        }
        let mut stmt = tx.prepare(
            "SELECT id, at, topic_id FROM trash WHERE purged = 0 ORDER BY at DESC, id DESC",
        )?;
        let entries = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(entries
            .into_iter()
            .filter_map(|(id, at, topic)| {
                let (kind, title, path, held, subtopics) = match topic {
                    Some(topic) => {
                        let (parent, name) = topics.get(&topic)?;
                        (
                            "topic".to_string(),
                            crate::import_check::cut(name),
                            path_of(&topics, *parent),
                            items.get(&id).copied().unwrap_or(0),
                            (inside.get(&id).copied().unwrap_or(1) - 1).max(0),
                        )
                    }
                    None => {
                        let (kind, topic, title) = titles.remove(&id)?;
                        (
                            kind,
                            crate::import_check::cut(&title),
                            path_of(&topics, Some(topic)),
                            0,
                            0,
                        )
                    }
                };
                Some(TrashEntry {
                    id,
                    at,
                    kind,
                    title,
                    path,
                    items: held,
                    subtopics,
                })
            })
            .collect())
    }
}

fn purge(conn: &mut Connection, entries: &BTreeSet<i64>) -> Result<Vec<i64>> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for entry in entries {
        if listed_entry(&tx, *entry)?.is_none() {
            refuse_crowded(&tx, *entry)?;
        }
    }
    let list = serde_json::to_string(entries)?;
    let ids: Vec<i64> = tx
        .prepare(
            "SELECT id FROM items WHERE trash_id IN (SELECT value FROM json_each(?1)) ORDER BY id",
        )?
        .query_map([&list], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some(highest) = ids.last() {
        mark_removed(&tx, *highest)?;
    }
    // `learned`, `highlight_notes` and `video_transcripts` go with their item.
    for table in ["item_revisions", "schedule", "review_log", "exam_questions"] {
        tx.execute(
            &format!(
                "DELETE FROM {table} WHERE item_id IN (SELECT id FROM items
                 WHERE trash_id IN (SELECT value FROM json_each(?1)))"
            ),
            [&list],
        )?;
    }
    tx.execute(
        "DELETE FROM items WHERE trash_id IN (SELECT value FROM json_each(?1))",
        [&list],
    )?;
    tx.execute(
        "UPDATE trash SET purged = 1 WHERE id IN (SELECT value FROM json_each(?1))",
        [&list],
    )?;
    sweep(&tx)?;
    tx.commit()?;
    Ok(ids)
}

/// Removes, from the bottom up, the topics of purged entries that nothing refers to any more, and
/// then those entries. One that still holds something trashed earlier stays, hidden.
fn sweep(conn: &Connection) -> Result<()> {
    while conn.execute(
        "DELETE FROM topics WHERE trash_id IN (SELECT id FROM trash WHERE purged = 1)
         AND id NOT IN (SELECT topic_id FROM items)
         AND id NOT IN (SELECT parent_id FROM topics WHERE parent_id IS NOT NULL)",
        [],
    )? > 0
    {}
    conn.execute(
        "DELETE FROM trash WHERE purged = 1
         AND id NOT IN (SELECT trash_id FROM topics WHERE trash_id IS NOT NULL)
         AND id NOT IN (SELECT trash_id FROM items WHERE trash_id IS NOT NULL)",
        [],
    )?;
    Ok(())
}

fn new_entry(conn: &Connection, topic: Option<i64>, now: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO trash (at, topic_id) VALUES (?1, ?2)",
        params![now, topic],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The id for a new item: one more than the highest there is or ever was. SQLite alone gives the
/// id of a removed last row again, and things kept by id outside the database (the "I read the
/// code" tick, a solution being typed) must never pass to another item.
pub(crate) fn next_item_id(conn: &Connection) -> Result<i64> {
    let highest: i64 = conn.query_row(
        "SELECT max(ifnull((SELECT max(id) FROM items), 0),
                    ifnull((SELECT last FROM item_ids WHERE id = 1), 0))",
        [],
        |r| r.get(0),
    )?;
    highest
        .checked_add(1)
        .ok_or_else(|| Error::Rejected("this profile cannot take any more items".into()))
}

/// Remembers the id of an item about to be removed. Every removal calls this first.
pub(crate) fn mark_removed(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO item_ids (id, last) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET last = max(last, ?1)",
        params![id],
    )?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/trash/view_tests.rs"]
mod view_tests;

#[cfg(test)]
#[path = "../tests/unit/trash/source_tests.rs"]
mod source_tests;

#[cfg(test)]
#[path = "../tests/unit/trash/topic_source_tests.rs"]
mod topic_source_tests;

#[cfg(test)]
#[path = "../tests/unit/trash/purge_tests.rs"]
mod purge_tests;
