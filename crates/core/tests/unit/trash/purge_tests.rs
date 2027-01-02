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
