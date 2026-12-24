//! The trash, and the ids of items that are gone.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::{Db, Error, Result};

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
        (
            "review_log_item",
            "review_log",
            "DROP INDEX IF EXISTS review_log_item",
            "CREATE INDEX review_log_item ON review_log (item_id)",
        ),
        (
            "exam_questions_item",
            "exam_questions",
            "DROP INDEX IF EXISTS exam_questions_item",
            "CREATE INDEX exam_questions_item ON exam_questions (item_id)",
        ),
    ] {
        let found: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM main.sqlite_schema
             WHERE type = 'index' AND name = ?1 AND instr(sql, ?2) > 0)",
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
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1, 'main') WHERE name = ?2)",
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
    const RAW_ITEMS: [(&str, usize); 4] = [
        // Figures of a file that may have no trash columns yet.
        ("profiles.rs", 1),
        // Moving content carries what is trashed.
        ("topics.rs", 5),
        // An item the user trashed counts as kept.
        ("undo.rs", 4),
        // The Trash itself.
        ("trash.rs", 2),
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
