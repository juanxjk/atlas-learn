use super::*;

/// Older SQLite can return stale memory when a database and its `-wal` disagree on the page
/// size (CVE-2026-119375), and the app opens both from elsewhere. A build that links the
/// system's SQLite instead of the bundled one must not be older either.
#[test]
fn sqlite_has_the_wal_page_size_fix() {
    assert!(
        rusqlite::version_number() >= 3_054_000,
        "{}",
        rusqlite::version()
    );
}

#[test]
fn the_bundled_sqlite_counts_text_bytes_with_octet_length() {
    let db = Db::in_memory().unwrap();
    let bytes: i64 = db
        .conn
        .query_row("SELECT octet_length('é\"')", [], |r| r.get(0))
        .unwrap();
    assert_eq!(bytes, 3);
}

#[test]
fn canonical_json_sorts_keys_at_every_depth() {
    let a = r#"{"b":1,"a":{"y":[{"q":true,"p":null}],"x":"\u00e9"}}"#;
    let b = r#"{"a":{"x":"é","y":[{"p":null,"q":true}]},"b":1}"#;
    let text = |json: &str| {
        let mut out = String::new();
        canonical(&serde_json::from_str(json).unwrap(), &mut out).unwrap();
        out
    };
    assert_eq!(text(a), text(b));
    assert_eq!(
        text(a),
        r#"{"a":{"x":"é","y":[{"p":null,"q":true}]},"b":1}"#
    );
    assert_ne!(text("[1,2]"), text("[2,1]"));
}

#[test]
fn a_stored_row_with_its_fields_in_another_order_is_a_duplicate() {
    let mut db = Db::in_memory().unwrap();
    let import = |db: &mut Db, key: &str| {
        let json = format!(
            r#"{{"version":1,"topic":["T"],"items":[{{"type":"multiple_choice","key":"{key}",
                "prompt":"P?","options":[{{"text":"a","correct":true}},
                {{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
        );
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        db.import(&json, "t", options, 0).unwrap()
    };
    assert_eq!(import(&mut db, "one").duplicates, 0);
    // The same content as a row written with its fields, and an option's, in another order.
    let reordered = r#"{"options":[{"correct":true,"text":"a"},
            {"explanation":"no","correct":false,"text":"b"}],"prompt":"P?","tags":[],"key":"one","type":"multiple_choice"}"#;
    let stored: String = db
        .conn
        .query_row("SELECT content FROM items", [], |r| r.get(0))
        .unwrap();
    assert_ne!(stored, reordered.replace(char::is_whitespace, ""));
    db.conn
        .execute("UPDATE items SET content = ?1", params![reordered])
        .unwrap();
    assert_eq!(import(&mut db, "two").duplicates, 1);
}
