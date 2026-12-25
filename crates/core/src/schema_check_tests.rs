use rusqlite::Connection;

use super::*;
use crate::db::SCHEMA_VERSION;

const BEFORE_TRASH: &str = include_str!("../tests/fixtures/before_trash.sql");

fn database(sql: &str) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(sql).unwrap();
    conn
}

/// Case 42: every shape a real database can have.
#[test]
fn every_schema_this_app_wrote_is_accepted() {
    check(&database(SCHEMA), SCHEMA_VERSION).unwrap();
    check(&database(BEFORE_TRASH), SCHEMA_VERSION).unwrap();
    let v1 = BEFORE_TRASH.split("CREATE TABLE learned").next().unwrap();
    check(&database(v1), 1).unwrap();
    let v2 = BEFORE_TRASH
        .split("CREATE TABLE highlight_notes")
        .next()
        .unwrap();
    check(&database(v2), 2).unwrap();
    let dev = format!(
        "{v2}
         CREATE TABLE highlight_notes (
           item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
           hid TEXT NOT NULL CHECK (length(hid) BETWEEN 4 AND 16),
           note TEXT NOT NULL,
           PRIMARY KEY (item_id, hid));
         CREATE TABLE note_videos (
           item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
           video_id TEXT NOT NULL CHECK (length(video_id) = 11),
           title TEXT NOT NULL DEFAULT '',
           lang TEXT NOT NULL DEFAULT '',
           source TEXT NOT NULL CHECK (source IN ('fetched', 'pasted')),
           transcript TEXT NOT NULL DEFAULT '[]');"
    );
    check(&database(&dev), SCHEMA_VERSION).unwrap();
    check(
        &database(&format!("{BEFORE_TRASH} {OLD_HIGHLIGHTS}")),
        SCHEMA_VERSION,
    )
    .unwrap();
}

/// A database of an earlier build, opened by this one, still passes: the repairs write their
/// statements into the file.
#[test]
fn a_repaired_database_is_accepted() {
    let path = std::env::temp_dir().join(format!("atlas-schema-{:016x}.db", rand::random::<u64>()));
    let old = BEFORE_TRASH.replace("  position INTEGER NOT NULL DEFAULT 0,\n", "");
    let old = old.replace(",\n  position INTEGER NOT NULL DEFAULT 0", "");
    Connection::open(&path)
        .unwrap()
        .execute_batch(&format!("{old} PRAGMA user_version = 3;"))
        .unwrap();
    drop(crate::Db::open(&path).unwrap());
    check(&Connection::open(&path).unwrap(), 3).unwrap();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(path.with_file_name("backups"));
}

/// Cases 16 and 41: one database for each thing that could act on its own.
#[test]
fn anything_the_app_did_not_write_is_refused() {
    let changed = |from: &str, to: &str| {
        assert!(SCHEMA.contains(from), "{from}");
        SCHEMA.replacen(from, to, 1)
    };
    let with = |extra: &str| format!("{SCHEMA} {extra}");
    for (what, sql) in [
        (
            "trigger",
            with("CREATE TRIGGER t AFTER INSERT ON items BEGIN DELETE FROM learned; END;"),
        ),
        ("view", with("CREATE VIEW v AS SELECT 1;")),
        (
            "virtual table",
            with("CREATE VIRTUAL TABLE s USING fts5(a);"),
        ),
        ("unknown table", with("CREATE TABLE extra (a);")),
        (
            "shadow of a pragma",
            with("CREATE TABLE pragma_table_info (name);"),
        ),
        ("unknown index", with("CREATE INDEX extra ON items (kind);")),
        (
            "other index",
            changed(
                "CREATE INDEX review_log_item ON review_log (item_id)",
                "CREATE INDEX review_log_item ON review_log (length(source))",
            ),
        ),
        (
            "generated column",
            changed(
                "  kind TEXT NOT NULL,\n",
                "  kind TEXT NOT NULL,\n  big AS (zeroblob(9)),\n",
            ),
        ),
        (
            "costly check",
            changed(
                "  content TEXT NOT NULL,\n  revision",
                "  content TEXT NOT NULL CHECK (length(zeroblob(100000000)) > 0),\n  revision",
            ),
        ),
        (
            "hidden check",
            changed(
                "  kind TEXT NOT NULL,\n",
                "  kind TEXT NOT NULL CHECK/**/(kind <> ''),\n",
            ),
        ),
        (
            "cascade",
            changed(
                "topic_id INTEGER NOT NULL REFERENCES topics(id),",
                "topic_id INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,",
            ),
        ),
        (
            "replace",
            changed(
                "  PRIMARY KEY (item_id, revision)",
                "  PRIMARY KEY (item_id, revision) ON CONFLICT REPLACE",
            ),
        ),
        (
            "default that runs",
            changed(
                "position INTEGER NOT NULL DEFAULT 0",
                "position INTEGER NOT NULL DEFAULT (length(zeroblob(9)))",
            ),
        ),
        ("missing table", with("DROP TABLE exam_questions;")),
        (
            "split key",
            format!(
                "{SCHEMA} {}",
                OLD_HIGHLIGHTS.replace(
                    "FOREIGN KEY (item_id, norm) REFERENCES note_phrases(item_id, norm)",
                    "FOREIGN KEY (item_id) REFERENCES note_phrases(item_id)",
                )
            ),
        ),
        (
            "rule on the sequence",
            with(
                "PRAGMA writable_schema = ON;
                 UPDATE sqlite_schema SET sql = 'CREATE TABLE sqlite_sequence(name,seq CHECK (seq > 0))'
                   WHERE name = 'sqlite_sequence';
                 PRAGMA writable_schema = RESET;",
            ),
        ),
        (
            "unique",
            changed("  kind TEXT NOT NULL,\n", "  kind TEXT NOT NULL UNIQUE,\n"),
        ),
        (
            "collation",
            changed(
                "  kind TEXT NOT NULL,\n",
                "  kind TEXT NOT NULL COLLATE NOCASE,\n",
            ),
        ),
    ] {
        let conn = database(&sql);
        assert!(check(&conn, SCHEMA_VERSION).is_err(), "{what}");
    }
}

/// A virtual table whose row claims a page of its own is refused from its text, before anything
/// asks about its columns.
#[test]
fn a_virtual_table_that_claims_a_page_is_refused() {
    for module in ["fts4(a)", "fts5(a)", "rtree(a, b, c)"] {
        let conn = database(&SCHEMA.replace("CREATE TABLE trash (", "CREATE TABLE spare ("));
        conn.execute_batch(&format!(
            "PRAGMA writable_schema = ON;
             INSERT INTO sqlite_schema (type, name, tbl_name, rootpage, sql)
               SELECT 'table', 'trash', 'trash', rootpage, 'CREATE VIRTUAL TABLE trash USING {module}'
               FROM sqlite_schema WHERE name = 'spare';
             DELETE FROM sqlite_schema WHERE name = 'spare';
             PRAGMA writable_schema = RESET;"
        ))
        .unwrap();
        assert!(check(&conn, SCHEMA_VERSION).is_err(), "{module}");
    }
    assert!(!plain_table(
        "CREATE VIRTUAL TABLE trash USING fts5(a)",
        "trash"
    ));
    assert!(plain_table("CREATE TABLE \"items\" (a)", "items"));
}

const BEFORE_EXAM_SETTINGS: &str = include_str!("../tests/fixtures/before_exam_settings.sql");

/// An exam's settings were added after development builds had made `exams` without them: a database
/// with all, none or only some of the pieces is one this app wrote.
#[test]
fn exam_settings_may_be_missing_in_whole_or_in_part() {
    check(&database(BEFORE_EXAM_SETTINGS), SCHEMA_VERSION).unwrap();
    for columns in [
        &["requested", "include_learned", "total"][..],
        &["requested"],
        &["include_learned"],
        &["total"],
    ] {
        let added: String = columns
            .iter()
            .map(|c| format!("ALTER TABLE exams ADD COLUMN {c} INTEGER;"))
            .collect();
        check(
            &database(&format!("{BEFORE_EXAM_SETTINGS} {added}")),
            SCHEMA_VERSION,
        )
        .unwrap();
    }
    check(
        &database(&format!("{SCHEMA} DROP TABLE exam_topics;")),
        SCHEMA_VERSION,
    )
    .unwrap();
    // The most objects a real file can hold stays under the limit.
    check(
        &database(&format!("{SCHEMA} {NOTE_VIDEOS} {OLD_HIGHLIGHTS}")),
        SCHEMA_VERSION,
    )
    .unwrap();
}

#[test]
fn malformed_exam_settings_are_refused() {
    for (from, to) in [
        ("  requested INTEGER,\n", "  requested TEXT,\n"),
        (
            "  requested INTEGER,\n",
            "  requested INTEGER NOT NULL DEFAULT 0,\n",
        ),
        (
            "  total INTEGER\n",
            "  total INTEGER CHECK (length(zeroblob(9)) > 0)\n",
        ),
        ("  correct INTEGER,\n", ""),
        (
            "REFERENCES topics(id) ON DELETE CASCADE,\n  PRIMARY KEY (exam_id, topic_id)",
            "REFERENCES topics(id) ON DELETE SET NULL,\n  PRIMARY KEY (exam_id, topic_id)",
        ),
        (
            "topic_id INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,\n  PRIMARY KEY (exam_id, topic_id)",
            "topic_id INTEGER NOT NULL,\n  PRIMARY KEY (exam_id, topic_id)",
        ),
        (
            "  PRIMARY KEY (exam_id, topic_id)",
            "  extra TEXT,\n  PRIMARY KEY (exam_id, topic_id)",
        ),
        (
            "  PRIMARY KEY (exam_id, topic_id)",
            "  PRIMARY KEY (exam_id)",
        ),
        (
            "CREATE INDEX exam_topics_topic ON exam_topics (topic_id)",
            "CREATE INDEX exam_topics_topic ON exam_topics (length(topic_id))",
        ),
    ] {
        assert!(SCHEMA.contains(from), "{from}");
        let conn = database(&SCHEMA.replacen(from, to, 1));
        assert!(check(&conn, SCHEMA_VERSION).is_err(), "{to}");
    }
}

/// SQLite takes `ITEMS` for `items`, so a database that writes it so is the same database.
#[test]
fn the_letter_case_of_names_does_not_matter() {
    let odd = SCHEMA
        .replace("CREATE TABLE items (", "CREATE TABLE Items (")
        .replace("CREATE TABLE exam_topics (", "CREATE TABLE Exam_Topics (")
        .replace(
            "CREATE INDEX items_trash ON items",
            "CREATE INDEX Items_Trash ON ITEMS",
        );
    assert!(odd.contains("Items_Trash") && odd.contains("Exam_Topics"));
    check(&database(&odd), SCHEMA_VERSION).unwrap();
    // The rules for a table still apply to it under another case.
    let bent = odd.replacen(
        "  kind TEXT NOT NULL,\n",
        "  kind TEXT NOT NULL UNIQUE,\n",
        1,
    );
    assert_ne!(bent, odd);
    assert!(check(&database(&bent), SCHEMA_VERSION).is_err());
}

/// Another letter case hides nothing: not a second table of the same name, nor a view under a
/// known one.
#[test]
fn another_letter_case_smuggles_nothing_in() {
    let twice = database(SCHEMA);
    twice
        .execute_batch(
            "PRAGMA writable_schema = ON;
             INSERT INTO sqlite_schema (type, name, tbl_name, rootpage, sql)
               SELECT type, 'TRASH', 'TRASH', rootpage, sql FROM sqlite_schema WHERE name = 'trash';",
        )
        .unwrap();
    assert!(check(&twice, SCHEMA_VERSION).is_err());
    let view = SCHEMA.replace("CREATE TABLE trash (", "CREATE TABLE spare (");
    let view = database(&format!("{view} CREATE VIEW TRASH AS SELECT 1;"));
    assert!(check(&view, SCHEMA_VERSION).is_err());
}
