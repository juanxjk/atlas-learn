//! SQLite storage: topics, items, revisions and import.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::format::{self, Item};
use crate::{Error, Result};

pub(crate) const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE topics (
  id INTEGER PRIMARY KEY,
  parent_id INTEGER REFERENCES topics(id),
  name TEXT NOT NULL,
  name_fold TEXT NOT NULL
);
CREATE UNIQUE INDEX topics_sibling ON topics (ifnull(parent_id, 0), name_fold);
CREATE TABLE import_batches (
  id INTEGER PRIMARY KEY,
  source TEXT NOT NULL,
  format_version INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE items (
  id INTEGER PRIMARY KEY,
  topic_id INTEGER NOT NULL REFERENCES topics(id),
  kind TEXT NOT NULL,
  key TEXT,
  content TEXT NOT NULL,
  revision INTEGER NOT NULL
);
CREATE UNIQUE INDEX items_key ON items (topic_id, key) WHERE key IS NOT NULL;
CREATE TABLE item_revisions (
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  content TEXT NOT NULL,
  batch_id INTEGER NOT NULL REFERENCES import_batches(id),
  PRIMARY KEY (item_id, revision)
);
CREATE TABLE schedule (
  item_id INTEGER PRIMARY KEY REFERENCES items(id),
  stability REAL NOT NULL,
  difficulty REAL NOT NULL,
  stability_fast REAL NOT NULL,
  last_review INTEGER NOT NULL,
  due INTEGER NOT NULL,
  introduced_at INTEGER
);
CREATE TABLE review_log (
  id INTEGER PRIMARY KEY,
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  at INTEGER NOT NULL,
  rating INTEGER NOT NULL,
  response_ms INTEGER,
  chosen_option INTEGER,
  source TEXT NOT NULL
);
CREATE TABLE exams (
  id INTEGER PRIMARY KEY,
  started_at INTEGER NOT NULL,
  finished_at INTEGER,
  correct INTEGER
);
CREATE TABLE exam_questions (
  exam_id INTEGER NOT NULL REFERENCES exams(id),
  position INTEGER NOT NULL,
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  option_order TEXT NOT NULL,
  chosen INTEGER,
  PRIMARY KEY (exam_id, position)
);
";

#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct ImportOptions {
    pub create_topics: bool,
    pub update_existing: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Added items whose content already existed in the topic.
    pub duplicates: usize,
}

/// Where the database lives. Every program must use this, so they agree.
/// `ATLAS_LEARN_DB` overrides it, for development.
/// This is the default profile; the others are kept beside it (see `profiles`).
pub fn default_path() -> Option<PathBuf> {
    match std::env::var_os("ATLAS_LEARN_DB") {
        Some(path) => Some(path.into()),
        None => Some(dirs::data_dir()?.join("atlas-learn").join("atlas.db")),
    }
}

pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        // A profile folder can come from elsewhere. Its schema is never trusted to run functions, and
        // defensive mode blocks the ways a crafted file could damage itself or the process.
        conn.pragma_update(None, "trusted_schema", false)?;
        conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            0 => conn.execute_batch(&format!(
                "BEGIN; {SCHEMA} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
            ))?,
            SCHEMA_VERSION => {}
            other => {
                return Err(Error::Rejected(format!(
                    "the database has schema version {other}, which this app cannot open"
                )));
            }
        }
        Ok(Self { conn })
    }

    pub fn is_empty(&self) -> Result<bool> {
        let n: i64 = self
            .conn
            .query_row("SELECT count(*) FROM topics", [], |r| r.get(0))?;
        Ok(n == 0)
    }

    /// Validates and stores one payload. Nothing is stored if any part fails.
    pub fn import(
        &mut self,
        json: &str,
        source: &str,
        options: ImportOptions,
        now: i64,
    ) -> Result<ImportReport> {
        let payload = format::parse(json)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;

        let mut parent: Option<i64> = None;
        for name in &payload.topic {
            let fold = name.to_lowercase();
            let found: Option<i64> = tx
                .query_row(
                    "SELECT id FROM topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0) AND name_fold = ?2",
                    params![parent, fold],
                    |r| r.get(0),
                )
                .optional()?;
            parent = Some(match found {
                Some(id) => id,
                None if options.create_topics => {
                    tx.execute(
                        "INSERT INTO topics (parent_id, name, name_fold) VALUES (?1, ?2, ?3)",
                        params![parent, name, fold],
                    )?;
                    tx.last_insert_rowid()
                }
                None => {
                    return Err(Error::MissingTopic {
                        path: payload.topic.join(" > "),
                        similar: similar_paths(&tx, &payload.topic)?,
                    });
                }
            });
        }
        let topic_id = parent.expect("validation guarantees a topic");

        tx.execute(
            "INSERT INTO import_batches (source, format_version, created_at) VALUES (?1, ?2, ?3)",
            params![source, payload.version, now],
        )?;
        let batch = tx.last_insert_rowid();

        let mut report = ImportReport::default();
        let mut blocked = Vec::new();
        for item in &payload.items {
            let content = serde_json::to_string(item)?;
            let existing: Option<(i64, String, i64, String)> = match item.key() {
                Some(key) => tx
                    .query_row(
                        "SELECT id, content, revision, kind FROM items WHERE topic_id = ?1 AND key = ?2",
                        params![topic_id, key],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()?,
                None => None,
            };
            match existing {
                Some((_, old, _, _)) if old == content => report.unchanged += 1,
                Some((_, _, _, kind)) if kind != item.kind() => {
                    return Err(Error::Rejected(format!(
                        "key \"{}\" belongs to a {kind} and cannot become a {}",
                        item.key().unwrap_or_default(),
                        item.kind()
                    )));
                }
                Some(_) if !options.update_existing => {
                    blocked.push(item.key().unwrap_or_default().to_string())
                }
                Some((id, _, revision, _)) => {
                    tx.execute(
                        "UPDATE items SET content = ?1, revision = ?2 WHERE id = ?3",
                        params![content, revision + 1, id],
                    )?;
                    add_revision(&tx, id, revision + 1, &content, batch)?;
                    report.updated += 1;
                }
                None => {
                    if is_duplicate(&tx, topic_id, item, &content)? {
                        report.duplicates += 1;
                    }
                    tx.execute(
                        "INSERT INTO items (topic_id, kind, key, content, revision) VALUES (?1, ?2, ?3, ?4, 1)",
                        params![topic_id, item.kind(), item.key(), content],
                    )?;
                    add_revision(&tx, tx.last_insert_rowid(), 1, &content, batch)?;
                    report.added += 1;
                }
            }
        }
        if !blocked.is_empty() {
            return Err(Error::ExistingKeys(blocked));
        }
        tx.commit()?;
        Ok(report)
    }
}

fn add_revision(
    conn: &Connection,
    id: i64,
    revision: i64,
    content: &str,
    batch: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO item_revisions (item_id, revision, content, batch_id) VALUES (?1, ?2, ?3, ?4)",
        params![id, revision, content, batch],
    )?;
    Ok(())
}

/// Same content apart from the key.
fn is_duplicate(conn: &Connection, topic_id: i64, item: &Item, content: &str) -> Result<bool> {
    // Drawings can be large, so SQLite compares them without bringing any scene into Rust. A
    // stored item is serialized as `{"type":…,"key":"…",…}`, so `"key":` plus the quoted key
    // plus a comma (7 bytes and the quoted key) is all that sets two same-content drawings apart
    // in length. Rows of another length are skipped before any JSON is parsed. `octet_length`
    // (SQLite 3.43+) reads a text's size from the row header, where `length(CAST(… AS BLOB))`
    // would read every scene in full.
    if matches!(item, Item::Drawing { .. }) {
        let key_bytes =
            |key: &str| -> Result<i64> { Ok(serde_json::to_string(key)?.len() as i64 + 7) };
        let bare = content.len() as i64 - item.key().map(key_bytes).transpose()?.unwrap_or(0);
        let found = conn
            .query_row(
                "SELECT 1 FROM items WHERE topic_id = ?1 AND kind = 'drawing'
                   AND octet_length(content)
                       - CASE WHEN key IS NULL THEN 0
                              ELSE octet_length(json_quote(key)) + 7 END = ?2
                   AND json_remove(content, '$.key') = json_remove(?3, '$.key')
                 LIMIT 1",
                params![topic_id, bare, content],
                |_| Ok(()),
            )
            .optional()?;
        return Ok(found.is_some());
    }
    let strip = |json: &str| -> Result<serde_json::Value> {
        let mut value: serde_json::Value = serde_json::from_str(json)?;
        if let Some(object) = value.as_object_mut() {
            object.remove("key");
        }
        Ok(value)
    };
    let wanted = strip(content)?;
    let mut stmt = conn.prepare("SELECT content FROM items WHERE topic_id = ?1 AND kind = ?2")?;
    for row in stmt.query_map(params![topic_id, item.kind()], |r| r.get::<_, String>(0))? {
        if strip(&row?)? == wanted {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Existing paths whose last name resembles the requested one.
fn similar_paths(conn: &Connection, wanted: &[String]) -> Result<Vec<String>> {
    let last = wanted.last().map(|s| s.to_lowercase()).unwrap_or_default();
    let mut stmt = conn.prepare(
        "WITH RECURSIVE tree(id, path, fold) AS (
           SELECT id, name, name_fold FROM topics WHERE parent_id IS NULL
           UNION ALL
           SELECT t.id, tree.path || ' > ' || t.name, t.name_fold FROM topics t JOIN tree ON t.parent_id = tree.id
         )
         SELECT path, fold FROM tree ORDER BY path",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (path, fold) = row?;
        if fold.contains(&last) || last.contains(&fold) {
            out.push(path);
        }
    }
    out.truncate(5);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_sqlite_counts_text_bytes_with_octet_length() {
        let db = Db::in_memory().unwrap();
        let bytes: i64 = db
            .conn
            .query_row("SELECT octet_length('é\"')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(bytes, 3);
    }
}

#[cfg(test)]
mod hardening {
    use super::*;

    #[test]
    fn a_profile_connection_never_trusts_its_schema_and_is_defensive() {
        let db = Db::in_memory().unwrap();
        let trusted: i64 = db
            .conn
            .pragma_query_value(None, "trusted_schema", |r| r.get(0))
            .unwrap();
        assert_eq!(trusted, 0);
        let defensive = db
            .conn
            .db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE)
            .unwrap();
        assert!(defensive);
    }
}
