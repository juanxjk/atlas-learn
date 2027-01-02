use super::*;
use crate::db::ImportOptions;
use crate::trash::Destination;

const NOW: i64 = 1_000;

/// Adds one question to a new topic at the top level and returns the topic.
fn topic(db: &mut Db, name: &str) -> i64 {
    let payload = format!(
        r#"{{"version":1,"topic":["{name}"],"items":[{{"type":"multiple_choice","prompt":"{name}?","options":[{{"text":"a","correct":true}},{{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
    );
    let options = ImportOptions {
        create_topics: true,
        ..Default::default()
    };
    db.import(&payload, "app", options, NOW).unwrap().topic_id
}

/// `requested`, `include_learned`, `total`.
fn settings(db: &Db, exam: i64) -> (Option<i64>, Option<bool>, Option<i64>) {
    db.conn
        .query_row(
            "SELECT requested, include_learned, total FROM exams WHERE id = ?1",
            [exam],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
}

fn chosen(db: &Db, exam: i64) -> Vec<i64> {
    db.conn
        .prepare("SELECT topic_id FROM exam_topics WHERE exam_id = ?1 ORDER BY topic_id")
        .unwrap()
        .query_map([exam], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn an_exam_keeps_what_was_chosen() {
    let mut db = Db::in_memory().unwrap();
    let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
    let first = db.start_exam(&[b, a, b, 999], 10, NOW).unwrap().id;
    assert_eq!(settings(&db, first), (Some(10), Some(false), Some(2)));
    assert_eq!(chosen(&db, first), [a, b]);
    let second = db.start_exam_with(&[a], 1, true, NOW).unwrap().id;
    assert_eq!(settings(&db, second), (Some(1), Some(true), Some(1)));
    assert_eq!(chosen(&db, second), [a]);
    let huge = db.start_exam(&[a], usize::MAX, NOW).unwrap().id;
    assert_eq!(settings(&db, huge).0, Some(i64::MAX));
}

#[test]
fn a_parent_and_its_subtopic_are_both_kept() {
    let mut db = Db::in_memory().unwrap();
    let a = topic(&mut db, "A");
    let child = db.create_topic(Some(a), "Child").unwrap();
    let exam = db.start_exam(&[a, child], 5, NOW).unwrap().id;
    assert_eq!(chosen(&db, exam), [a, child]);
}

#[test]
fn a_merged_topic_is_followed_to_where_it_went() {
    let mut db = Db::in_memory().unwrap();
    let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
    let under_a = db.create_topic(Some(a), "Same").unwrap();
    let under_b = db.create_topic(Some(b), "Same").unwrap();
    let one = db.start_exam(&[a, under_a], 5, NOW).unwrap().id;
    let both = db.start_exam(&[a, b], 5, NOW).unwrap().id;
    db.merge_topic(a, b, NOW).unwrap();
    assert_eq!(chosen(&db, one), [b, under_b]);
    assert_eq!(chosen(&db, both), [b]);
}

#[test]
fn the_trash_keeps_a_topic_and_purging_it_keeps_the_exam() {
    let mut db = Db::in_memory().unwrap();
    let (a, b) = (topic(&mut db, "A"), topic(&mut db, "B"));
    let exam = db.start_exam(&[a, b], 5, NOW).unwrap().id;
    let entry = db.trash_topic(a, NOW).unwrap();
    assert_eq!(chosen(&db, exam), [a, b]);
    db.restore_entry(entry, Destination::Original, NOW).unwrap();
    assert_eq!(chosen(&db, exam), [a, b]);
    let entry = db.trash_topic(a, NOW).unwrap();
    db.purge_entries(&[entry]).unwrap();
    assert_eq!(chosen(&db, exam), [b]);
    assert_eq!(settings(&db, exam), (Some(5), Some(false), Some(2)));
}
