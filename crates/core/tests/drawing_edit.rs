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
    assert!(why.contains("drawing changed since"), "{why}");
    assert!(why.contains("open it again"), "{why}");
    assert!(!why.contains("copy your text"), "{why}");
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
fn a_bad_scene_is_reported_before_the_stored_drawing_is_looked_at() {
    // The scene is checked before the write lock is taken, so its problem wins over a stale
    // revision or a missing drawing.
    let (mut db, topic) = setup();
    let image = json!({ "elements": [{ "id": "a", "type": "image" }] }).to_string();
    let id = db.create_drawing(topic, "Cell", &scene(10), NOW).unwrap();
    for (target, revision) in [(id, 7), (9999, 1)] {
        let Err(Error::Invalid(list)) = db.update_drawing(target, revision, "Cell", &image, NOW)
        else {
            panic!("expected invalid")
        };
        assert!(list[0].starts_with("scene: elements[0]"), "{list:?}");
    }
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

fn file(extra: Value) -> String {
    let mut file = json!({
        "type": "excalidraw",
        "version": 2,
        "source": "https://excalidraw.com",
        "elements": [{ "id": "a", "type": "rectangle", "x": 0, "y": 0, "width": 10, "height": 10, "link": null, "isDeleted": false }],
        "appState": { "viewBackgroundColor": "#ffffff", "gridSize": null, "collaborators": [], "zoom": { "value": 1 } },
        "files": {}
    });
    for (name, value) in extra.as_object().unwrap() {
        file[name] = value.clone();
    }
    file.to_string()
}

#[test]
fn imports_an_excalidraw_file_keeping_only_the_scene() {
    let (mut db, topic) = setup();
    let id = db
        .import_excalidraw(topic, "From file", &file(json!({})), NOW)
        .unwrap();
    let scene: Value = serde_json::from_str(&db.drawing(id).unwrap().scene).unwrap();
    assert_eq!(scene["elements"].as_array().unwrap().len(), 1);
    assert!(scene["appState"].get("zoom").is_none());
    assert!(scene.get("source").is_none());
}

#[test]
fn refuses_hostile_or_wrong_files_and_stores_nothing() {
    let (mut db, topic) = setup();
    let image = json!({ "elements": [{ "id": "i", "type": "image", "x": 0, "y": 0 }] });
    let pictures = json!({ "files": { "f": { "dataURL": "data:image/png;base64,AAAA" } } });
    let link = json!({ "elements": [{ "id": "l", "type": "rectangle", "x": 0, "y": 0, "link": "javascript:alert(1)" }] });
    for attack in [image, pictures, link] {
        let result = db.import_excalidraw(topic, "x", &file(attack.clone()), NOW);
        assert!(matches!(result, Err(Error::Invalid(_))), "{attack}");
    }
    let library = json!({ "type": "excalidrawlib" }).to_string();
    for text in ["nope", "[]", "{}", library.as_str()] {
        assert!(
            db.import_excalidraw(topic, "x", text, NOW).is_err(),
            "{text}"
        );
    }
    let pad = "x".repeat(2_100_000);
    let huge = format!("{{\"type\":\"excalidraw\",\"elements\":[],\"pad\":\"{pad}\"}}");
    assert!(db.import_excalidraw(topic, "x", &huge, NOW).is_err());
    assert_eq!(db.listed_items(topic).unwrap().len(), 0);
}

#[test]
fn says_a_reserved_field_name_is_the_problem_not_the_json() {
    let (mut db, topic) = setup();
    const NAME: &str = "$serde_json::private::RawValue";
    let shape = |tail: &str| {
        format!(
            r#"{{"type":"excalidraw","elements":[{{"id":"a","type":"rectangle","x":0,"y":0{tail}}}]}}"#
        )
    };
    // First in an object, serde_json cannot read the file; later, it cannot read it back sorted.
    for text in [
        format!(r#"{{"{NAME}":1,"type":"excalidraw","elements":[]}}"#),
        shape(&format!(r#","{NAME}":1"#)),
        format!(r#"{{"type":"excalidraw","elements":[{{"{NAME}":1,"id":"a"}}]}}"#),
    ] {
        match db.import_excalidraw(topic, "x", &text, NOW) {
            Err(Error::Rejected(why)) => assert_eq!(why, "this file has a reserved field name"),
            other => panic!("{text}: {other:?}"),
        }
    }
    // Broken JSON that mentions the name is still broken JSON.
    match db.import_excalidraw(topic, "x", &format!(r#"{{"{NAME}""#), NOW) {
        Err(Error::Invalid(list)) => assert!(list[0].starts_with("file: is not JSON"), "{list:?}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(db.listed_items(topic).unwrap().len(), 0);
}
