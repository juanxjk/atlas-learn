//! Reading a profile's content back out as import payloads.

use atlas_core::export::Limits;
use atlas_core::format::{self, MAX_ITEMS, MAX_PAYLOAD_BYTES};
use atlas_core::{Db, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const OPTIONS: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};
const BIG: Limits = Limits {
    max_items: MAX_ITEMS,
    max_bytes: MAX_PAYLOAD_BYTES,
};

fn import(db: &mut Db, source: &str, topic: &[&str], items: Vec<Value>) {
    let json = json!({ "version": 1, "topic": topic, "items": items }).to_string();
    db.import(&json, source, OPTIONS, NOW).unwrap();
}

fn note(key: &str) -> Value {
    json!({ "type": "note", "key": key, "tags": ["t"], "title": key, "body": "body $x^2$" })
}

fn every_kind() -> Vec<Value> {
    vec![
        note("n"),
        json!({ "type": "card", "key": "c", "front": "f", "back": "b" }),
        json!({ "type": "multiple_choice", "key": "m", "prompt": "p", "options": [
            { "text": "a", "correct": true }, { "text": "b", "correct": false, "explanation": "no" } ] }),
        json!({ "type": "challenge", "key": "ch", "title": "c", "difficulty": "easy", "prompt": "Return it.",
            "function": "same", "starter": { "lua": "function same(x) end" },
            "tests": [{ "args": [2.0], "expected": 2.0 }] }),
        json!({ "type": "code", "key": "co", "title": "A stack",
            "files": [{ "name": "a.lua", "content": "x = 1" }] }),
        json!({ "type": "drawing", "key": "d", "title": "A cell", "scene": json!({
            "elements": [], "appState": { "viewBackgroundColor": "#ffffff", "gridSize": null }, "files": {} }).to_string() }),
    ]
}

fn as_json(payloads: &[format::Payload]) -> Vec<Value> {
    payloads
        .iter()
        .map(|p| serde_json::to_value(p).unwrap())
        .collect()
}

#[test]
fn exporting_then_importing_gives_the_same_content() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["Math", "Limits"], every_kind());
    import(&mut db, "app", &["Math"], vec![note("top")]);
    import(&mut db, "github", &["Physics"], vec![note("p")]);
    let exported = db.export_payloads(BIG).unwrap();
    assert_eq!(exported.len(), 3);

    let mut fresh = Db::in_memory().unwrap();
    for payload in &exported {
        let json = serde_json::to_string(payload).unwrap();
        // what is exported passes the import validation again
        format::parse(&json).unwrap();
        fresh.import(&json, "github", OPTIONS, NOW).unwrap();
    }
    assert_eq!(
        as_json(&fresh.export_payloads(BIG).unwrap()),
        as_json(&exported)
    );
}

#[test]
fn payloads_follow_topic_path_order_with_subtopics_in_their_own_files() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["B"], vec![note("b")]);
    import(&mut db, "app", &["A", "Z"], vec![note("az")]);
    import(&mut db, "app", &["A"], vec![note("a")]);
    let topics: Vec<_> = db
        .export_payloads(BIG)
        .unwrap()
        .into_iter()
        .map(|p| p.topic)
        .collect();
    assert_eq!(topics, [vec!["A"], vec!["A", "Z"], vec!["B"]]);
}

#[test]
fn what_came_with_the_app_and_empty_topics_are_left_out() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "seed", &["Welcome"], vec![note("shipped")]);
    import(&mut db, "app", &["Mine", "Child"], vec![note("mine")]);
    let exported = db.export_payloads(BIG).unwrap();
    // "Mine" holds no item of its own, and "Welcome" only had shipped ones
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0].topic, ["Mine", "Child"]);
}

#[test]
fn a_topic_with_many_items_is_split_by_count_and_by_size() {
    let mut db = Db::in_memory().unwrap();
    import(
        &mut db,
        "app",
        &["T"],
        (0..7).map(|i| note(&format!("n{i}"))).collect(),
    );
    let by_count = db
        .export_payloads(Limits {
            max_items: 3,
            max_bytes: MAX_PAYLOAD_BYTES,
        })
        .unwrap();
    assert_eq!(
        by_count.iter().map(|p| p.items.len()).collect::<Vec<_>>(),
        [3, 3, 1]
    );
    // each note is about 100 bytes; a small byte limit puts them one or two to a file
    let by_size = db
        .export_payloads(Limits {
            max_items: MAX_ITEMS,
            max_bytes: 700,
        })
        .unwrap();
    assert!(by_size.len() > 1, "{}", by_size.len());
    assert_eq!(by_size.iter().map(|p| p.items.len()).sum::<usize>(), 7);
    for payload in &by_size {
        assert!(!payload.items.is_empty());
        assert_eq!(payload.topic, ["T"]);
    }
}

#[test]
fn an_item_over_the_byte_limit_still_gets_a_file_of_its_own() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["T"], vec![note("a"), note("b")]);
    let tiny = db
        .export_payloads(Limits {
            max_items: MAX_ITEMS,
            max_bytes: 10,
        })
        .unwrap();
    assert_eq!(
        tiny.iter().map(|p| p.items.len()).collect::<Vec<_>>(),
        [1, 1]
    );
}

#[test]
fn the_current_revision_is_what_is_exported_and_studying_changes_nothing() {
    let mut db = Db::in_memory().unwrap();
    import(
        &mut db,
        "app",
        &["T"],
        vec![json!({ "type": "card", "key": "c", "front": "old", "back": "b" })],
    );
    let update = ImportOptions {
        create_topics: true,
        update_existing: true,
    };
    let json = json!({ "version": 1, "topic": ["T"], "items": [{ "type": "card", "key": "c", "front": "new", "back": "b" }] }).to_string();
    db.import(&json, "app", update, NOW).unwrap();
    let exported = serde_json::to_string(&db.export_payloads(BIG).unwrap()).unwrap();
    assert!(exported.contains("new") && !exported.contains("old"));
    assert!(!exported.contains("due") && !exported.contains("rating"));
}

#[test]
fn an_empty_profile_exports_nothing() {
    assert!(
        Db::in_memory()
            .unwrap()
            .export_payloads(BIG)
            .unwrap()
            .is_empty()
    );
}
