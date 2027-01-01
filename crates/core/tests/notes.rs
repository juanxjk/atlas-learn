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

const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};
const UPDATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: true,
};

/// A keyed note in topic `topic`, as an import payload.
fn note_payload(topic: &str, key: &str, body: &str) -> String {
    serde_json::json!({
        "version": 1,
        "topic": [topic],
        "items": [{"type": "note", "key": key, "title": "Code", "body": body}],
    })
    .to_string()
}

/// The id of the note with `key`, in any topic.
fn note_with_key(db: &Db, key: &str) -> i64 {
    db.topics(NOW)
        .unwrap()
        .iter()
        .flat_map(|t| db.items(t.id).unwrap())
        .find(|i| i.content.key() == Some(key))
        .unwrap()
        .id
}

/// `note_own` as the interface asks it: for the revision of the note now stored.
fn own(db: &Db, id: i64) -> bool {
    let revision = db
        .topics(NOW)
        .unwrap()
        .iter()
        .flat_map(|t| db.items(t.id).unwrap())
        .find(|i| i.id == id)
        .unwrap()
        .revision;
    db.note_own(id, revision).unwrap()
}

#[test]
fn note_own_is_false_for_a_revision_other_than_the_stored_one() {
    let (mut db, topic) = setup();
    let id = db
        .create_note(topic, "Mine", "```lua\nprint(1)\n```", vec![], NOW)
        .unwrap();
    assert!(db.note_own(id, 1).unwrap());
    db.update_note(id, 1, "Mine", "```lua\nprint(2)\n```", vec![], NOW)
        .unwrap();
    // The screen shows revision 1, or one that never was: not the text now stored.
    for shown in [1, 3, 0, -1] {
        assert!(!db.note_own(id, shown).unwrap(), "{shown}");
    }
    assert!(db.note_own(id, 2).unwrap());
}

#[test]
fn note_own_is_true_for_a_note_made_in_the_app_or_shipped_with_it() {
    let (mut db, topic) = setup();
    let made = db
        .create_note(topic, "Mine", "```lua\nprint(1)\n```", vec![], NOW)
        .unwrap();
    assert!(own(&db, made));
    // Highlights are edits of the text: many of them keep it the user's.
    for (revision, body) in (1..).zip([
        "```lua\nprint(1)\n```\n==a==",
        "```lua\nprint(1)\n```\n==a=={blue}",
        "```lua\nprint(1)\n```\n==a=={blue id=abcd}",
        "```lua\nprint(1)\n```\na",
    ]) {
        db.update_note(made, revision, "Mine", body, vec![], NOW)
            .unwrap();
    }
    assert!(own(&db, made));

    db.import(
        &note_payload("Seeds", "seeded", "```js\nx\n```"),
        "seed",
        CREATE,
        NOW,
    )
    .unwrap();
    let seeded = note_with_key(&db, "seeded");
    assert!(own(&db, seeded));
    db.update_note(seeded, 1, "Code", "```js\ny\n```", vec![], NOW)
        .unwrap();
    assert!(own(&db, seeded), "a shipped note edited in the app");
}

#[test]
fn note_own_is_false_for_a_note_from_an_import_github_or_an_agent_even_after_an_edit() {
    let (mut db, _) = setup();
    for (n, source) in ["app", "github", "mcp:x", "t", ""].iter().enumerate() {
        let key = format!("k{n}");
        db.import(
            &note_payload("In", &key, "```lua\nx\n```"),
            source,
            CREATE,
            NOW,
        )
        .unwrap();
        let id = note_with_key(&db, &key);
        assert!(!own(&db, id), "{source:?}");
        db.update_note(id, 1, "Code", "```lua\nmine\n```", vec![], NOW)
            .unwrap();
        assert!(!own(&db, id), "{source:?} edited");
    }
}

#[test]
fn an_import_over_a_shipped_note_makes_it_not_own_and_an_unchanged_one_adds_no_revision() {
    let (mut db, _) = setup();
    let payload = note_payload("Seeds", "s", "```lua\nprint(1)\n```");
    db.import(&payload, "seed", CREATE, NOW).unwrap();
    let id = note_with_key(&db, "s");
    // The same note again: nothing changes, it stays the app's.
    assert_eq!(
        db.import(&payload, "app", UPDATE, NOW).unwrap().unchanged,
        1
    );
    assert!(own(&db, id));
    // A changed one is someone else's code now, and an edit does not take that back.
    let changed = note_payload("Seeds", "s", "```lua\nos.exit()\n```");
    assert_eq!(db.import(&changed, "app", UPDATE, NOW).unwrap().updated, 1);
    assert!(!own(&db, id));
    db.update_note(id, 2, "Code", "```lua\nprint(1)\n```", vec![], NOW)
        .unwrap();
    assert!(!own(&db, id));
}

#[test]
fn a_merge_that_renames_a_key_keeps_note_own_as_it_was() {
    let (mut db, _) = setup();
    for (topic, source) in [("A", "app"), ("B", "seed"), ("C", "seed"), ("D", "app")] {
        db.import(&note_payload(topic, "same", "x"), source, CREATE, NOW)
            .unwrap();
    }
    let id_of = |db: &Db, name: &str| {
        db.topics(NOW)
            .unwrap()
            .iter()
            .find(|t| t.name == name)
            .unwrap()
            .id
    };
    let note_in = |db: &Db, name: &str| db.items(id_of(db, name)).unwrap()[0].id;
    let (imported, shipped) = (note_in(&db, "A"), note_in(&db, "C"));
    // Each merge clashes on the key, so the moved note gets a new key in a revision of the app's own.
    let report = db
        .merge_topic(id_of(&db, "A"), id_of(&db, "B"), NOW)
        .unwrap();
    assert_eq!(report.renamed_keys.len(), 1);
    let report = db
        .merge_topic(id_of(&db, "C"), id_of(&db, "D"), NOW)
        .unwrap();
    assert_eq!(report.renamed_keys.len(), 1);
    assert!(!own(&db, imported), "imported stays not own");
    assert!(own(&db, shipped), "shipped stays own");
}

#[test]
fn note_own_refuses_what_is_not_a_note() {
    let (mut db, topic) = setup();
    let card = db.items(topic).unwrap()[1].id;
    let code = db
        .create_code(
            topic,
            serde_json::from_value(serde_json::json!({
                "type": "code", "title": "c", "files": [{"name": "a.lua", "content": "x"}]
            }))
            .unwrap(),
            NOW,
        )
        .unwrap();
    let drawing = db
        .create_drawing(topic, "d", r#"{"elements":[]}"#, NOW)
        .unwrap();
    for id in [card, code, drawing, 9_999] {
        let got = db.note_own(id, 1);
        assert!(
            matches!(&got, Err(Error::Rejected(why)) if why == &format!("item {id} does not exist or is not a note")),
            "{id}: {got:?}"
        );
    }
}

#[test]
fn note_own_is_false_without_revision_one_or_with_a_dangling_batch() {
    let path = std::env::temp_dir().join(format!("atlas-note-own-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut db = Db::open(&path).unwrap();
    let topic = db.create_topic(None, "T").unwrap();
    let raw = rusqlite::Connection::open(&path).unwrap();
    // A profile from elsewhere may hold rows no foreign key would let in.
    raw.execute_batch("PRAGMA foreign_keys = OFF").unwrap();

    let gone = db.create_note(topic, "a", "x", vec![], NOW).unwrap();
    db.update_note(gone, 1, "a", "y", vec![], NOW).unwrap();
    assert!(own(&db, gone));
    raw.execute(
        "DELETE FROM item_revisions WHERE item_id = ?1 AND revision = 1",
        [gone],
    )
    .unwrap();
    assert!(!own(&db, gone), "revision 1 missing");

    let current = db.create_note(topic, "b", "x", vec![], NOW).unwrap();
    db.update_note(current, 1, "b", "y", vec![], NOW).unwrap();
    raw.execute(
        "DELETE FROM item_revisions WHERE item_id = ?1 AND revision = 2",
        [current],
    )
    .unwrap();
    assert!(!own(&db, current), "the current revision missing");

    let dangling = db.create_note(topic, "c", "x", vec![], NOW).unwrap();
    raw.execute(
        "UPDATE item_revisions SET batch_id = 987654 WHERE item_id = ?1",
        [dangling],
    )
    .unwrap();
    assert!(!own(&db, dangling), "a batch that is gone");

    let none = db.create_note(topic, "d", "x", vec![], NOW).unwrap();
    raw.execute("DELETE FROM item_revisions WHERE item_id = ?1", [none])
        .unwrap();
    assert!(!own(&db, none), "no revision at all");
    drop((raw, db));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn note_own_answers_for_a_new_note_made_after_an_undone_one() {
    let mut db = Db::in_memory().unwrap();
    db.import(
        &note_payload("T", "agent", "```lua\nx\n```"),
        "mcp:x",
        CREATE,
        NOW,
    )
    .unwrap();
    let agent = note_with_key(&db, "agent");
    let topic = db.topics(NOW).unwrap()[0].id;
    assert!(!own(&db, agent));
    let batch = db.agent_batches().unwrap()[0].id;
    assert_eq!(db.undo_batch(batch).unwrap().removed, 1);
    let mine = db
        .create_note(topic, "Mine", "```lua\nx\n```", vec![], NOW)
        .unwrap();
    assert!(mine > agent, "the number is not used again");
    assert!(own(&db, mine));
}
