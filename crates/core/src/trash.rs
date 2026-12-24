//! The trash, and the ids of items that are gone.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::format::{Item, MAX_DEPTH, MAX_TEXT};
use crate::{Db, Error, Result};

/// One repair at a time in this process. Another process cannot hold the same profile.
static REPAIR: Mutex<()> = Mutex::new(());

fn has_table(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM main.sqlite_schema WHERE type = 'table' AND name = ?1 COLLATE NOCASE)",
        [name],
        |r| r.get(0),
    )?)
}

/// The statements that bring a version 3 database of an earlier development build up to date.
/// Nothing is released with the older shape, so there is no version bump.
fn missing(conn: &Connection) -> Result<Vec<&'static str>> {
    let mut steps = Vec::new();
    if !has_table(conn, "item_ids")? {
        steps.push(
            "CREATE TABLE item_ids (\n  id INTEGER PRIMARY KEY CHECK (id = 1),\n  last INTEGER NOT NULL\n)",
        );
    }
    if !has_table(conn, "trash")? {
        steps.push(
            "CREATE TABLE trash (\n  id INTEGER PRIMARY KEY AUTOINCREMENT,\n  at INTEGER NOT NULL,\n  topic_id INTEGER,\n  purged INTEGER NOT NULL DEFAULT 0\n)",
        );
    }
    if !has_column(conn, "topics", "trash_id")? {
        steps.push("ALTER TABLE topics ADD COLUMN trash_id INTEGER");
    }
    if !has_column(conn, "items", "trash_id")? {
        steps.push("ALTER TABLE items ADD COLUMN trash_id INTEGER");
    }
    // `CREATE INDEX IF NOT EXISTS` would keep an old index, so the text of each is read.
    for (name, part, drop, create) in [
        (
            "topics_sibling",
            "trash_id IS NULL",
            "DROP INDEX IF EXISTS topics_sibling",
            "CREATE UNIQUE INDEX topics_sibling ON topics (ifnull(parent_id, 0), name_fold) WHERE trash_id IS NULL",
        ),
        (
            "items_key",
            "trash_id IS NULL",
            "DROP INDEX IF EXISTS items_key",
            "CREATE UNIQUE INDEX items_key ON items (topic_id, key) WHERE key IS NOT NULL AND trash_id IS NULL",
        ),
        // Without it, emptying the Trash reads every item once per entry.
        (
            "items_trash",
            "(trash_id)",
            "DROP INDEX IF EXISTS items_trash",
            "CREATE INDEX items_trash ON items (trash_id) WHERE trash_id IS NOT NULL",
        ),
        (
            "items_topic",
            "(topic_id)",
            "DROP INDEX IF EXISTS items_topic",
            "CREATE INDEX items_topic ON items (topic_id)",
        ),
        (
            "topics_parent",
            "(parent_id)",
            "DROP INDEX IF EXISTS topics_parent",
            "CREATE INDEX topics_parent ON topics (parent_id)",
        ),
        (
            "review_log_item",
            "(item_id)",
            "DROP INDEX IF EXISTS review_log_item",
            "CREATE INDEX review_log_item ON review_log (item_id)",
        ),
        (
            "exam_questions_item",
            "(item_id)",
            "DROP INDEX IF EXISTS exam_questions_item",
            "CREATE INDEX exam_questions_item ON exam_questions (item_id)",
        ),
    ] {
        let found: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM main.sqlite_schema
             WHERE type = 'index' AND name = ?1 COLLATE NOCASE AND instr(lower(sql), lower(?2)) > 0)",
            [name, part],
            |r| r.get(0),
        )?;
        if !found {
            steps.push(drop);
            steps.push(create);
        }
    }
    Ok(steps)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1, 'main') WHERE name = ?2 COLLATE NOCASE)",
        [table, column],
        |r| r.get(0),
    )?)
}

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
        // Only the key changes, as for a merge: content an earlier build stored is not judged
        // again, which would leave no way to bring it back.
        let mut value: serde_json::Value = serde_json::from_str(&content)?;
        value
            .as_object_mut()
            .ok_or_else(|| Error::Rejected("this entry of the Trash is damaged".into()))?
            .insert("key".into(), new.clone().into());
        let content = serde_json::to_string(&serde_json::from_value::<Item>(value)?)?;
        let batch = crate::notes::edit_batch(tx, now)?;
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

/// Whether [`repair`] would change anything. It writes nothing.
pub(crate) fn needs_repair(conn: &Connection) -> Result<bool> {
    Ok(!missing(conn)?.is_empty())
}

/// The steps of [`repair`]: what is [`missing`], and the one-video-per-note table of an earlier
/// development build to drop. That table alone does not make a program that cannot repair refuse
/// the file, so it is not part of [`needs_repair`].
fn pending(conn: &Connection) -> Result<Vec<&'static str>> {
    let mut steps = missing(conn)?;
    if has_table(conn, "note_videos")? {
        steps.push("DROP TABLE note_videos");
    }
    Ok(steps)
}

/// Adds what is missing and drops what is obsolete, in one transaction, after copying the database
/// to `backups/` beside `copy_from`. `None` when there is nothing to copy (memory) or this open already made a copy.
/// A copy that fails, or a step that fails, leaves the database as it was.
pub(crate) fn repair(conn: &Connection, copy_from: Option<&Path>) -> Result<()> {
    if pending(conn)?.is_empty() {
        return Ok(());
    }
    let _one = REPAIR.lock().unwrap_or_else(PoisonError::into_inner);
    if pending(conn)?.is_empty() {
        return Ok(());
    }
    if let Some(path) = copy_from {
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        crate::db::snapshot(conn, path, version, crate::db::unix_now())?;
    }
    conn.execute_batch("BEGIN IMMEDIATE")?;
    // Read again under the lock: another connection may have repaired it first.
    let done = pending(conn).and_then(|steps| {
        steps
            .into_iter()
            .try_for_each(|step| conn.execute_batch(step).map_err(Error::from))
    });
    match done.and_then(|()| Ok(conn.execute_batch("COMMIT")?)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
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
mod repair_tests {
    use std::path::PathBuf;

    use super::*;
    use crate::ImportOptions;

    const BEFORE_TRASH: &str = include_str!("../tests/fixtures/before_trash.sql");

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(label: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!("atlas-trash-{label}-{nanos}"));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// A file as an earlier development build left it, with a topic and one card.
        fn old(&self) -> PathBuf {
            let path = self.0.join("profile.db");
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(&format!(
                r#"BEGIN; {BEFORE_TRASH} PRAGMA user_version = 3;
                 INSERT INTO topics (id, name, name_fold) VALUES (1, 'Rust', 'rust');
                 INSERT INTO items (id, topic_id, kind, key, content, revision)
                   VALUES (7, 1, 'card', 'k', '{{"type":"card","key":"k","front":"f","back":"b"}}', 1);
                 COMMIT;"#
            ))
            .unwrap();
            path
        }

        fn backups(&self) -> usize {
            std::fs::read_dir(self.0.join("backups")).map_or(0, |d| d.count())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn card() -> &'static str {
        r#"{"version":1,"topic":["Rust"],"items":[{"type":"card","front":"g","back":"b"}]}"#
    }

    fn newest(db: &Db) -> i64 {
        db.conn
            .query_row("SELECT max(id) FROM items", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn an_older_file_is_repaired_once_with_one_copy_and_keeps_its_rows() {
        let scratch = Scratch::new("repair");
        let path = scratch.old();
        drop(Db::open(&path).unwrap());
        assert_eq!(scratch.backups(), 1);
        let db = Db::open(&path).unwrap();
        assert_eq!(scratch.backups(), 1, "a second open changes nothing");
        assert_eq!(newest(&db), 7);
        assert!(!needs_repair(&db.conn).unwrap());
    }

    #[test]
    fn a_shared_open_refuses_an_older_file_and_leaves_it_unchanged() {
        let scratch = Scratch::new("shared");
        let path = scratch.old();
        let before = std::fs::read(&path).unwrap();
        let refused = Db::open_shared(&path);
        assert!(matches!(refused, Err(Error::Rejected(m)) if m.contains("open it once")));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(scratch.backups(), 0);
    }

    #[test]
    fn a_copy_that_cannot_be_made_refuses_the_open_and_changes_nothing() {
        let scratch = Scratch::new("nocopy");
        let path = scratch.old();
        // A file where the folder of copies goes.
        std::fs::write(scratch.0.join("backups"), "x").unwrap();
        assert!(Db::open(&path).is_err());
        let conn = Connection::open(&path).unwrap();
        assert!(needs_repair(&conn).unwrap());
    }

    /// A database of this shape that still has the video table of an earlier build, with a row.
    fn with_note_videos(path: &std::path::Path) {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE note_videos (item_id INTEGER PRIMARY KEY, video_id TEXT NOT NULL);
             INSERT INTO note_videos VALUES (1, 'abcdefghijk');",
        )
        .unwrap();
    }

    fn videos(path: &std::path::Path) -> Option<i64> {
        Connection::open(path)
            .unwrap()
            .query_row("SELECT count(*) FROM note_videos", [], |r| r.get(0))
            .ok()
    }

    fn only_backup(scratch: &Scratch) -> std::path::PathBuf {
        assert_eq!(scratch.backups(), 1);
        let mut entries = std::fs::read_dir(scratch.0.join("backups")).unwrap();
        entries.next().unwrap().unwrap().path()
    }

    #[test]
    fn the_old_video_table_is_copied_before_it_is_dropped() {
        for old_trash_shape in [false, true] {
            let scratch = Scratch::new(if old_trash_shape {
                "videos-old"
            } else {
                "videos"
            });
            let path = if old_trash_shape {
                scratch.old()
            } else {
                let path = scratch.0.join("profile.db");
                drop(Db::open(&path).unwrap());
                path
            };
            with_note_videos(&path);

            drop(Db::open(&path).unwrap());
            assert_eq!(videos(&path), None);
            assert_eq!(videos(&only_backup(&scratch)), Some(1));

            drop(Db::open(&path).unwrap());
            assert_eq!(scratch.backups(), 1);
        }
    }

    #[test]
    fn the_old_video_table_stays_when_it_cannot_be_copied() {
        let scratch = Scratch::new("videos-nocopy");
        let path = scratch.0.join("profile.db");
        drop(Db::open(&path).unwrap());
        with_note_videos(&path);
        std::fs::write(scratch.0.join("backups"), "x").unwrap();
        assert!(Db::open(&path).is_err());
        assert_eq!(videos(&path), Some(1));
    }

    #[test]
    fn two_opens_at_once_both_work() {
        let scratch = Scratch::new("race");
        let path = scratch.old();
        let open = || {
            let path = path.clone();
            std::thread::spawn(move || newest(&Db::open(&path).unwrap()))
        };
        let (a, b) = (open(), open());
        assert_eq!((a.join().unwrap(), b.join().unwrap()), (7, 7));
    }

    #[test]
    fn ids_go_on_from_the_highest_ever_and_stop_at_the_largest() {
        let mut db = Db::in_memory().unwrap();
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        assert_eq!(next_item_id(&db.conn).unwrap(), 1, "nothing yet");
        db.import(card(), "t", options, 0).unwrap();
        mark_removed(&db.conn, 50).unwrap();
        mark_removed(&db.conn, 9).unwrap();
        assert_eq!(next_item_id(&db.conn).unwrap(), 51);

        mark_removed(&db.conn, i64::MAX).unwrap();
        let before = newest(&db);
        assert!(matches!(
            db.import(card(), "t", options, 0),
            Err(Error::Rejected(_))
        ));
        assert_eq!(newest(&db), before);

        db.conn.execute("DELETE FROM item_ids", []).unwrap();
        db.conn
            .execute(
                "INSERT INTO items (id, topic_id, kind, content, revision) VALUES (?1, 1, 'card', '{}', 1)",
                [i64::MAX],
            )
            .unwrap();
        assert!(next_item_id(&db.conn).is_err());
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    use crate::db::unix_now;

    const BEFORE_TRASH: &str = include_str!("../tests/fixtures/before_trash.sql");

    fn old(version: i64, cut: Option<&str>, extra: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("atlas-shape-{version}-{nanos}-{}", unix_now()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.db");
        let schema = match cut {
            Some(cut) => BEFORE_TRASH.split(cut).next().unwrap(),
            None => BEFORE_TRASH,
        };
        Connection::open(&path)
            .unwrap()
            .execute_batch(&format!(
                "BEGIN; {schema} PRAGMA user_version = {version};
                 INSERT INTO topics (id, name, name_fold) VALUES (1, 'Rust', 'rust');
                 INSERT INTO items (id, topic_id, kind, content, revision)
                   VALUES (7, 1, 'note', '{{}}', 1);
                 {extra} COMMIT;"
            ))
            .unwrap();
        path
    }

    fn check(path: &std::path::Path) {
        let db = Db::open(path).unwrap();
        assert!(!needs_repair(&db.conn).unwrap());
        let count = |sql: &str| -> i64 { db.conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(count("SELECT count(*) FROM live_items WHERE id = 7"), 1);
        assert_eq!(count("SELECT count(*) FROM live_topics"), 1);
        let dir = path.parent().unwrap();
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 1);
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_older_shape_is_brought_up_to_date_with_one_copy() {
        check(&old(1, Some("CREATE TABLE learned"), ""));
        check(&old(2, Some("CREATE TABLE highlight_notes"), ""));
        check(&old(3, None, ""));
        // Half way: one column and one new index are already there.
        check(&old(
            3,
            None,
            "ALTER TABLE items ADD COLUMN trash_id INTEGER;
             CREATE INDEX review_log_item ON review_log (item_id);",
        ));
    }

    #[test]
    fn a_table_in_the_file_named_like_a_view_is_not_read() {
        let path = old(
            3,
            None,
            "CREATE TABLE live_items (id INTEGER); INSERT INTO live_items VALUES (99);",
        );
        let db = Db::open(&path).unwrap();
        let id: i64 = db
            .conn
            .query_row("SELECT id FROM live_items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(id, 7);
        drop(db);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}

#[cfg(test)]
mod source_tests {
    /// How many times each file reads `items` itself, trashed rows included. A new read goes
    /// through `live_items`; if it must see the Trash, raise the number here and say why.
    const RAW_ITEMS: [(&str, usize); 5] = [
        // Figures of a file that may have no trash columns yet.
        ("profiles.rs", 1),
        // Moving content carries what is trashed.
        ("topics.rs", 3),
        // An item the user trashed counts as kept.
        ("undo.rs", 5),
        // The Trash itself.
        ("trash.rs", 12),
        // Counts what is in the Trash under each topic.
        ("study.rs", 1),
    ];

    #[test]
    fn items_are_read_through_the_view() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap();
            let words: Vec<&str> = code.split_whitespace().collect();
            let raw = words
                .windows(2)
                .filter(|w| {
                    (w[0].ends_with("FROM") || w[0].ends_with("JOIN"))
                        && w[1].strip_prefix("items").is_some_and(|rest| {
                            !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                        })
                })
                .count();
            let allowed = RAW_ITEMS
                .iter()
                .find(|(file, _)| *file == name)
                .map_or(0, |(_, n)| *n);
            assert_eq!(raw, allowed, "{name}");
        }
    }
}

#[cfg(test)]
mod topic_source_tests {
    /// How many times each file reads `topics` itself. A new read goes through `live_topics`.
    const RAW_TOPICS: [(&str, usize); 5] = [
        // Whether the library was ever used.
        ("db.rs", 1),
        // Figures of a file that may have no trash columns yet.
        ("profiles.rs", 1),
        // Counts what is in the Trash under each topic.
        ("study.rs", 1),
        // Moving content and checking a topic is empty see what is trashed.
        ("topics.rs", 6),
        // The Trash itself.
        ("trash.rs", 10),
    ];

    #[test]
    fn topics_are_read_through_the_view() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap();
            let words: Vec<&str> = code.split_whitespace().collect();
            let raw = words
                .windows(2)
                .filter(|w| {
                    (w[0].ends_with("FROM") || w[0].ends_with("JOIN"))
                        && w[1].strip_prefix("topics").is_some_and(|rest| {
                            !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                        })
                })
                .count();
            let allowed = RAW_TOPICS
                .iter()
                .find(|(file, _)| *file == name)
                .map_or(0, |(_, n)| *n);
            assert_eq!(raw, allowed, "{name}");
        }
    }
}

#[cfg(test)]
mod purge_tests {
    use super::*;
    use crate::ImportOptions;

    fn library() -> Db {
        let mut db = Db::in_memory().unwrap();
        db.import(
            r#"{"version":1,"topic":["T","U"],"items":[
              {"type":"card","front":"a","back":"b"},{"type":"card","front":"c","back":"d"}]}"#,
            "t",
            ImportOptions {
                create_topics: true,
                update_existing: false,
            },
            0,
        )
        .unwrap();
        db
    }

    fn count(db: &Db, table: &str) -> i64 {
        db.conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    const ROWS: [&str; 9] = [
        "items",
        "item_revisions",
        "schedule",
        "review_log",
        "exam_questions",
        "learned",
        "highlight_notes",
        "video_transcripts",
        "topics",
    ];

    fn everything(db: &Db) -> Vec<i64> {
        ROWS.iter().map(|table| count(db, table)).collect()
    }

    #[test]
    fn a_purge_leaves_no_row_behind() {
        let mut db = library();
        db.answer_card(1, true, 1, 10).unwrap();
        db.set_learned(&[1], true, 10).unwrap();
        db.conn
            .execute_batch(
                "INSERT INTO exams (id, started_at) VALUES (1, 0);
                 INSERT INTO exam_questions VALUES (1, 0, 1, 1, '[0]', NULL);
                 INSERT INTO highlight_notes (item_id, hid, note) VALUES (1, 'abcd', 'n');
                 INSERT INTO video_transcripts VALUES (1, 'abcdefghijk', '', '', 'pasted', '[]');",
            )
            .unwrap();
        let topic = db.topics(0).unwrap()[0].id;
        let entry = db.trash_topic(topic, 1).unwrap();
        assert_eq!(db.purge_entries(&[entry, entry]).unwrap(), [1, 2]);
        assert_eq!(everything(&db), [0; 9]);
        assert_eq!(count(&db, "trash"), 0);
        assert_eq!(count(&db, "exams"), 1);
        assert!(!db.is_empty().unwrap(), "emptied, not new");
        assert!(matches!(
            db.submit_exam(1, &[Some(0)], 2),
            Err(Error::Rejected(why)) if why.contains("deleted permanently")
        ));
    }

    #[test]
    fn one_bad_id_refuses_the_whole_list() {
        let mut db = library();
        let restored = db.trash_item(1, 1).unwrap();
        let listed = db.trash_item(2, 1).unwrap();
        db.restore_entry(restored, Destination::Original, 2)
            .unwrap();
        let purged = db.trash_item(1, 3).unwrap();
        db.purge_entries(&[purged]).unwrap();
        let before = everything(&db);
        for bad in [restored, purged, 0, -1, 999] {
            assert!(
                matches!(db.purge_entries(&[listed, bad]), Err(Error::Rejected(_))),
                "{bad}"
            );
            assert_eq!(everything(&db), before);
        }
        assert!(db.purge_entries(&[]).unwrap().is_empty());
    }

    #[test]
    fn a_failure_half_way_removes_nothing() {
        let mut db = library();
        db.answer_card(1, true, 1, 10).unwrap();
        let topic = db.topics(0).unwrap()[0].id;
        let entry = db.trash_topic(topic, 1).unwrap();
        db.conn
            .execute_batch(
                "CREATE TRIGGER stop BEFORE DELETE ON items BEGIN SELECT RAISE(ABORT, 'no'); END",
            )
            .unwrap();
        let before = everything(&db);
        assert!(db.purge_entries(&[entry]).is_err());
        assert_eq!(everything(&db), before);
    }

    #[test]
    fn a_hidden_topic_stays_while_something_trashed_earlier_is_in_it() {
        let mut db = library();
        let early = db.trash_item(1, 1).unwrap();
        let topic = db.topics(0).unwrap()[0].id;
        let entry = db.trash_topic(topic, 2).unwrap();
        db.purge_entries(&[entry]).unwrap();
        assert_eq!(count(&db, "topics"), 2, "both hold or lead to the item");
        let list = db.list_trash().unwrap();
        assert_eq!((list.len(), list[0].id), (1, early));
        assert_eq!(list[0].path, ["T", "U"]);
        assert_eq!(
            db.restore_entry(early, Destination::Original, 3).unwrap(),
            Restored::NeedsDestination
        );
        let other = db.create_topic(None, "T").unwrap();
        db.restore_entry(early, Destination::Topic(other), 3)
            .unwrap();
        assert_eq!(count(&db, "topics"), 1, "the hidden ones are swept");
        assert_eq!(count(&db, "trash"), 0);
    }

    /// A new table that refers to items or topics must be handled by `purge` and `sweep`, or by a
    /// cascade, before it is added here.
    #[test]
    fn every_reference_to_an_item_or_topic_is_known() {
        let db = Db::in_memory().unwrap();
        let mut stmt = db
            .conn
            .prepare(
                "SELECT m.name, f.\"table\" FROM main.sqlite_schema m,
                   pragma_foreign_key_list(m.name) f
                 WHERE m.type = 'table' AND f.\"table\" IN ('items', 'topics')
                 ORDER BY 1, 2",
            )
            .unwrap();
        let found: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let known = [
            ("exam_questions", "items"),
            ("exam_topics", "topics"),
            ("highlight_notes", "items"),
            ("item_revisions", "items"),
            ("items", "topics"),
            ("learned", "items"),
            ("review_log", "items"),
            ("schedule", "items"),
            ("topics", "topics"),
            ("video_transcripts", "items"),
        ];
        let found: Vec<(&str, &str)> = found
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        assert_eq!(found, known);
    }

    #[test]
    fn the_history_of_a_purged_item_is_found_by_index() {
        let db = Db::in_memory().unwrap();
        for table in ["review_log", "exam_questions"] {
            let plan: String = db
                .conn
                .query_row(
                    &format!("EXPLAIN QUERY PLAN DELETE FROM {table} WHERE item_id = 1"),
                    [],
                    |r| r.get(3),
                )
                .unwrap();
            assert!(plan.contains(&format!("{table}_item")), "{plan}");
        }
    }
}
