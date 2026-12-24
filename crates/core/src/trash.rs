//! The trash, and the ids of items that are gone.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use rusqlite::{Connection, params};

use crate::{Error, Result};

/// One repair at a time in this process. Another process cannot hold the same profile.
static REPAIR: Mutex<()> = Mutex::new(());

fn has_table(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM main.sqlite_schema WHERE type = 'table' AND name = ?1)",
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
    Ok(steps)
}

/// Whether [`repair`] would change anything. It writes nothing.
pub(crate) fn needs_repair(conn: &Connection) -> Result<bool> {
    Ok(!missing(conn)?.is_empty())
}

/// Adds what is missing, in one transaction, after copying the database to `backups/` beside
/// `copy_from`. `None` when there is nothing to copy (memory) or this open already made a copy.
/// A copy that fails, or a step that fails, leaves the database as it was.
pub(crate) fn repair(conn: &Connection, copy_from: Option<&Path>) -> Result<()> {
    if !needs_repair(conn)? {
        return Ok(());
    }
    let _one = REPAIR.lock().unwrap_or_else(PoisonError::into_inner);
    if !needs_repair(conn)? {
        return Ok(());
    }
    if let Some(path) = copy_from {
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        crate::db::snapshot(conn, path, version, crate::db::unix_now())?;
    }
    conn.execute_batch("BEGIN IMMEDIATE")?;
    // Read again under the lock: another connection may have repaired it first.
    let done = missing(conn).and_then(|steps| {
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
    use crate::{Db, ImportOptions};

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
