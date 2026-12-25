//! The app's own database: which profiles exist and where each one lives.
//!
//! It sits in the system data folder, never moves, and holds no study data. Every profile
//! keeps its data in its own folder (see [`crate::profile_folder`]).

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::{Error, Result};

/// Tries again, for a short while, when SQLite answers that the database is busy.
fn retry_busy(mut attempt: impl FnMut() -> rusqlite::Result<()>) -> rusqlite::Result<()> {
    let mut tries = 0;
    loop {
        match attempt() {
            Err(rusqlite::Error::SqliteFailure(e, _))
                if matches!(
                    e.code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                ) && tries < 100 =>
            {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

/// `PRAGMA user_version` this build writes and understands.
pub const VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE profile (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL COLLATE NOCASE UNIQUE,
  folder TEXT COLLATE NOCASE UNIQUE,
  created_at INTEGER NOT NULL,
  last_opened_at INTEGER
);
CREATE TABLE meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);";

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    /// The profile folder, canonical. `None` means its own place in the data root.
    pub folder: Option<String>,
    pub created_at: i64,
    pub last_opened_at: Option<i64>,
}

fn newer() -> Error {
    Error::Rejected("the list of profiles was written by a newer version of the app".into())
}

#[derive(Debug)]
pub struct AppDb {
    conn: Connection,
}

impl AppDb {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        if crate::db::refuse_cut_off(path, 1, VERSION).is_some() {
            return Err(newer());
        }
        let mut conn = Connection::open(path)?;
        // Long, because another copy may hold the lock while it sets the list up.
        conn.busy_timeout(Duration::from_secs(60))?;
        // Before anything that writes, the change of journal mode included.
        let mut found = 0;
        retry_busy(|| {
            found = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
            Ok(())
        })?;
        if found > VERSION {
            crate::db::leave_untouched(&conn)?;
            return Err(newer());
        }
        // Switching to WAL ignores the busy timeout when another copy is doing it at the same moment.
        retry_busy(|| conn.pragma_update(None, "journal_mode", "WAL"))?;
        // Two copies of the app may both find a new file: one creates the tables, the other waits.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            0 => {
                tx.execute_batch(SCHEMA)?;
                tx.pragma_update(None, "user_version", VERSION)?;
            }
            VERSION => {}
            _ => return Err(newer()),
        }
        tx.commit()?;
        Ok(Self { conn })
    }

    /// Runs `work` in one write transaction, taking the write lock at the start.
    pub fn immediate<T>(&mut self, work: impl FnOnce(&Transaction) -> Result<T>) -> Result<T> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = work(&tx)?;
        tx.commit()?;
        Ok(value)
    }

    /// The default profile first, then in the order they were made.
    pub fn list(&self) -> Result<Vec<Row>> {
        list(&self.conn)
    }

    pub fn get(&self, id: &str) -> Result<Option<Row>> {
        Ok(self.list()?.into_iter().find(|r| r.id == id))
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        meta(&self.conn, key)
    }

    pub fn agents_access(&self, id: &str) -> Result<Access> {
        agents_access(&self.conn, id)
    }
}

pub fn list(conn: &Connection) -> Result<Vec<Row>> {
    let mut statement = conn.prepare(
        "SELECT id, name, folder, created_at, last_opened_at FROM profile
         ORDER BY id <> 'default', created_at, rowid",
    )?;
    let rows = statement.query_map([], |r| {
        Ok(Row {
            id: r.get(0)?,
            name: r.get(1)?,
            folder: r.get(2)?,
            created_at: r.get(3)?,
            last_opened_at: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn meta(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

/// The `meta` keys that start with `prefix`.
pub fn meta_keys(conn: &Connection, prefix: &str) -> Result<Vec<String>> {
    let mut statement =
        conn.prepare("SELECT key FROM meta WHERE substr(key, 1, length(?1)) = ?1")?;
    let keys = statement.query_map([prefix], |r| r.get(0))?;
    Ok(keys.collect::<rusqlite::Result<_>>()?)
}

pub fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn delete_meta(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM meta WHERE key = ?1", [key])?;
    Ok(())
}

/// A refused duplicate says which rule it broke.
fn duplicate(error: rusqlite::Error, name: &str) -> Error {
    match &error {
        rusqlite::Error::SqliteFailure(e, Some(message))
            if e.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            if message.contains("profile.folder") {
                Error::Rejected("that folder is already used by another profile".into())
            } else if message.contains("profile.name") {
                Error::Rejected(format!("a profile named \"{name}\" already exists"))
            } else {
                error.into()
            }
        }
        _ => error.into(),
    }
}

/// What AI agents may do in one profile. A profile with nothing stored allows both, so a profile
/// that existed before the switches keeps working as it did. A new one starts with writing stored
/// as off (`insert_new`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Access {
    pub read: bool,
    pub write: bool,
}

fn access_key(what: &str, id: &str) -> String {
    format!("agents_{what}:{id}")
}

pub fn agents_access(conn: &Connection, id: &str) -> Result<Access> {
    let on = |what: &str| -> Result<bool> {
        Ok(meta(conn, &access_key(what, id))?.as_deref() != Some("0"))
    };
    Ok(Access {
        read: on("read")?,
        write: on("write")?,
    })
}

/// Sets either switch, leaving a `None` as it is. The profile must exist.
pub fn set_agents_access(
    conn: &Connection,
    id: &str,
    read: Option<bool>,
    write: Option<bool>,
) -> Result<Access> {
    if !list(conn)?.iter().any(|r| r.id == id) {
        return Err(Error::Rejected("this profile does not exist".into()));
    }
    for (what, value) in [("read", read), ("write", write)] {
        if let Some(on) = value {
            set_meta(conn, &access_key(what, id), if on { "1" } else { "0" })?;
        }
    }
    agents_access(conn, id)
}

/// A new profile, made or added by the user or the default one of a new install: agents may read it,
/// and may not write until the user says so. One found again after this database was lost gets
/// neither.
pub fn insert_new(conn: &Connection, row: &Row) -> Result<()> {
    insert(conn, row)?;
    set_meta(conn, &access_key("write", &row.id), "0")
}

pub fn insert(conn: &Connection, row: &Row) -> Result<()> {
    conn.execute(
        "INSERT INTO profile (id, name, folder, created_at, last_opened_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            row.id,
            row.name,
            row.folder,
            row.created_at,
            row.last_opened_at
        ],
    )
    .map_err(|e| duplicate(e, &row.name))?;
    Ok(())
}

pub fn rename(conn: &Connection, id: &str, name: &str) -> Result<()> {
    let changed = conn
        .execute(
            "UPDATE profile SET name = ?2 WHERE id = ?1",
            params![id, name],
        )
        .map_err(|e| duplicate(e, name))?;
    if changed == 0 {
        return Err(Error::Rejected("this profile does not exist".into()));
    }
    Ok(())
}

pub fn set_folder(conn: &Connection, id: &str, folder: Option<&str>) -> Result<()> {
    let changed = conn
        .execute(
            "UPDATE profile SET folder = ?2 WHERE id = ?1",
            params![id, folder],
        )
        .map_err(|e| duplicate(e, ""))?;
    if changed == 0 {
        return Err(Error::Rejected("this profile does not exist".into()));
    }
    Ok(())
}

/// Takes the row off the list. Nothing on disk is touched.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM profile WHERE id = ?1", [id])?;
    // A profile added again later is a new one as far as the switches go.
    for what in ["read", "write"] {
        delete_meta(conn, &access_key(what, id))?;
    }
    Ok(())
}

pub fn mark_opened(conn: &Connection, id: &str, now: i64) -> Result<()> {
    conn.execute(
        "UPDATE profile SET last_opened_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(())
}
