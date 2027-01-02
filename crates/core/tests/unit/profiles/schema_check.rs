use rusqlite::Connection;

use super::*;

fn database(sql: &str) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(sql).unwrap();
    conn
}

/// What a new database holds is what is accepted.
#[test]
fn the_current_schema_is_accepted() {
    check(&database(SCHEMA)).unwrap();
    // With rows in every table SQLite makes for itself.
    check(&database(&format!(
        "{SCHEMA} INSERT INTO trash (at) VALUES (1);"
    )))
    .unwrap();
}

/// Refused: one database for each thing that could act on its own or that the app did not write.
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
        (
            "missing check",
            changed(" CHECK (length(hid) BETWEEN 4 AND 16)", ""),
        ),
        (
            "missing second check",
            changed(" CHECK (source IN ('fetched', 'pasted'))", ""),
        ),
        ("missing autoincrement", changed(" AUTOINCREMENT", "")),
        ("missing table", with("DROP TABLE exam_questions;")),
        ("missing index", with("DROP INDEX items_key;")),
        (
            "missing column",
            changed("  position INTEGER NOT NULL DEFAULT 0,\n", ""),
        ),
        (
            "table of a development build",
            with("CREATE TABLE note_videos (item_id INTEGER PRIMARY KEY);"),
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
        assert!(check(&conn).is_err(), "{what}");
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
        assert!(check(&conn).is_err(), "{module}");
    }
    assert!(!plain_table(
        "CREATE VIRTUAL TABLE trash USING fts5(a)",
        "trash"
    ));
    assert!(plain_table("CREATE TABLE \"items\" (a)", "items"));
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
        assert!(check(&conn).is_err(), "{to}");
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
    check(&database(&odd)).unwrap();
    // The rules for a table still apply to it under another case.
    let bent = odd.replacen(
        "  kind TEXT NOT NULL,\n",
        "  kind TEXT NOT NULL UNIQUE,\n",
        1,
    );
    assert_ne!(bent, odd);
    assert!(check(&database(&bent)).is_err());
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
    assert!(check(&twice).is_err());
    let view = SCHEMA.replace("CREATE TABLE trash (", "CREATE TABLE spare (");
    let view = database(&format!("{view} CREATE VIEW TRASH AS SELECT 1;"));
    assert!(check(&view).is_err());
}
