//! Creating, opening and saving drawings in the app.

use atlas_core::{Db, Error};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;

fn scene(width: u32) -> String {
    json!({
        "elements": [{ "id": "a", "type": "rectangle", "x": 0, "y": 0, "width": width, "height": 10 }],
        "appState": { "viewBackgroundColor": "#ffffff", "gridSize": null }
    })
    .to_string()
}

fn setup() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let topic = db.create_topic(None, "Biology").unwrap();
    (db, topic)
}

#[test]
fn creates_and_reopens_a_drawing() {
    let (mut db, topic) = setup();
    let id = db.create_drawing(topic, "Cell", &scene(10), NOW).unwrap();
    let stored = db.drawing(id).unwrap();
    assert_eq!((stored.revision, stored.title.as_str()), (1, "Cell"));
    let value: Value = serde_json::from_str(&stored.scene).unwrap();
    assert_eq!(value["elements"][0]["width"], 10);
}

#[test]
fn a_save_adds_a_revision_and_an_unchanged_save_adds_none() {
    let (mut db, topic) = setup();
    let id = db.create_drawing(topic, "Cell", &scene(10), NOW).unwrap();
    assert_eq!(
        db.update_drawing(id, 1, "Cell", &scene(20), NOW).unwrap(),
        2
    );
    assert_eq!(
        db.update_drawing(id, 2, "Cell", &scene(20), NOW).unwrap(),
        2
    );
    assert_eq!(db.drawing(id).unwrap().revision, 2);
}

#[test]
fn a_stale_save_is_refused_and_changes_nothing() {
    let (mut db, topic) = setup();
    let id = db.create_drawing(topic, "Cell", &scene(10), NOW).unwrap();
    db.update_drawing(id, 1, "Cell", &scene(20), NOW).unwrap();
    let Err(Error::Rejected(why)) = db.update_drawing(id, 1, "Cell", &scene(30), NOW) else {
        panic!("expected a refusal")
    };
    assert!(why.contains("changed since"));
    assert!(db.drawing(id).unwrap().scene.contains("20"));
}

#[test]
fn a_bad_scene_is_refused_like_in_an_import() {
    let (mut db, topic) = setup();
    let image = json!({ "elements": [{ "id": "a", "type": "image", "x": 0, "y": 0 }] }).to_string();
    let Err(Error::Invalid(list)) = db.create_drawing(topic, "Cell", &image, NOW) else {
        panic!("expected invalid")
    };
    // The reader edits one item, so the file position is dropped.
    assert!(list[0].starts_with("scene: elements[0]"), "{list:?}");
    let id = db.create_drawing(topic, "Cell", &scene(10), NOW).unwrap();
    assert!(db.update_drawing(id, 1, "Cell", &image, NOW).is_err());
    assert!(db.create_drawing(topic, "  ", &scene(10), NOW).is_err());
    assert_eq!(db.drawing(id).unwrap().revision, 1);
}

#[test]
fn other_items_are_not_drawings() {
    let (mut db, topic) = setup();
    let note = db.create_note(topic, "N", "body", vec![], NOW).unwrap();
    assert!(db.drawing(note).is_err());
    assert!(db.update_drawing(note, 1, "N", &scene(10), NOW).is_err());
    assert!(db.drawing(9999).is_err());
}

#[test]
fn saving_keeps_tags_and_key_of_an_imported_drawing() {
    let (mut db, _) = setup();
    let item = json!({ "type": "drawing", "key": "cell", "tags": ["bio"], "title": "Cell", "scene": scene(10) });
    let payload = json!({ "version": 1, "topic": ["Biology"], "items": [item] }).to_string();
    let options = atlas_core::ImportOptions {
        create_topics: false,
        update_existing: false,
    };
    db.import(&payload, "t", options, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let id = db.listed_items(topic).unwrap()[0].id;
    db.update_drawing(id, 1, "Cell 2", &scene(11), NOW).unwrap();
    let listed = &db.listed_items(topic).unwrap()[0].content;
    assert_eq!(listed["key"], "cell");
    assert_eq!(listed["tags"], json!(["bio"]));
    assert_eq!(listed["title"], "Cell 2");
}
