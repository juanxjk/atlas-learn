use atlas_core::format::Item;
use atlas_core::{Db, Error, ImportOptions};

const NOW: i64 = 1_800_000_000;

fn setup() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let json = r#"{"version":1,"topic":["Code"],"items":[
        {"type":"note","key":"k","title":"Old","body":"old"},
        {"type":"card","front":"f","back":"b"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(json, "t", options, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    (db, topic)
}

#[test]
fn creates_and_updates_a_note() {
    let (mut db, topic) = setup();
    let id = db
        .create_note(topic, "New", "```rust\nfn main() {}\n```", vec![], NOW)
        .unwrap();
    assert_eq!(
        db.update_note(id, 1, "New", "changed", vec!["a".into()], NOW)
            .unwrap(),
        2
    );
    // Saving the same content adds no revision.
    assert_eq!(
        db.update_note(id, 2, "New", "changed", vec!["a".into()], NOW)
            .unwrap(),
        2
    );
    assert_eq!(db.items(topic).unwrap().len(), 3);
}

#[test]
fn keeps_the_key_and_refuses_bad_saves() {
    let (mut db, topic) = setup();
    let items = db.items(topic).unwrap();
    let (note, card) = (items[0].id, items[1].id);

    for (title, body) in [
        (" ", "x"),
        ("x", ""),
        ("x", "bell\u{7}"),
        ("x", &"a".repeat(20_001)),
    ] {
        let saved = db.update_note(note, 1, title, body, vec![], NOW);
        assert!(matches!(saved, Err(Error::Invalid(_))), "{title:?}");
    }
    assert_eq!(
        db.update_note(note, 1, "Mine", "mine", vec![], NOW)
            .unwrap(),
        2
    );
    assert!(
        db.update_note(note, 1, "Stale", "stale", vec![], NOW)
            .is_err()
    );
    assert!(db.update_note(card, 1, "x", "x", vec![], NOW).is_err());
    assert!(
        db.create_note(9_999, "x", "x", vec![], NOW).is_err(),
        "unknown topic"
    );

    let saved = db.items(topic).unwrap().remove(0);
    let Item::Note { key, title, .. } = saved.content else {
        panic!("not a note")
    };
    assert_eq!(
        (key.as_deref(), title.as_str(), saved.revision),
        (Some("k"), "Mine", 2)
    );
}
