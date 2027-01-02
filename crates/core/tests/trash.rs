//! The Trash: what it hides, what it keeps and what comes back.

use atlas_core::format;
use atlas_core::highlight_cards::HighlightCard;
use atlas_core::highlight_notes::HighlightChange;
use atlas_core::video_notes::{Line, VideoInput};
use atlas_core::{Db, Error, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};
/// In every text a trashed item holds, so any read that returns one shows it.
const SECRET: &str = "zzsecret";

/// One item of every kind, each with the sentinel in every field, keyed by kind.
fn six() -> Vec<Value> {
    let s = SECRET;
    vec![
        json!({ "type": "note", "key": format!("note-{s}"), "tags": [s], "title": s,
            "body": format!("{s} ==word {s}=={{id=abcd1234}} and ==more {s}=={{id=efgh5678}}") }),
        json!({ "type": "card", "key": format!("card-{s}"), "tags": [s], "front": s, "back": s }),
        json!({ "type": "multiple_choice", "key": format!("mc-{s}"), "tags": [s], "prompt": s,
            "options": [{ "text": s, "correct": true },
                        { "text": format!("{s}2"), "correct": false, "explanation": s }] }),
        json!({ "type": "challenge", "key": format!("ch-{s}"), "tags": [s], "title": s,
            "difficulty": "easy", "prompt": s, "function": "f",
            "starter": { "lua": format!("function f(x) -- {s}\nend"),
                "javascript": format!("function f(x) {{}} // {s}") },
            "tests": [{ "args": [s], "expected": s }] }),
        json!({ "type": "drawing", "key": format!("dr-{s}"), "tags": [s], "title": s,
            "scene": json!({ "elements": [{ "id": "a", "type": "text", "x": 0, "y": 0,
                "width": 10, "height": 10, "text": s }] }).to_string() }),
        json!({ "type": "code", "key": format!("code-{s}"), "tags": [s], "title": s,
            "description": s, "files": [{ "name": format!("{s}.lua"), "content": format!("-- {s}") }] }),
    ]
}

fn payload(topic: &[&str], items: &[Value]) -> String {
    json!({ "version": 1, "topic": topic, "items": items }).to_string()
}

fn ids(db: &Db, topic: i64) -> Vec<i64> {
    db.items(topic).unwrap().iter().map(|i| i.id).collect()
}

fn root(db: &Db) -> i64 {
    db.topics(NOW).unwrap()[0].id
}

/// A topic with one item of each kind, a highlight note, a card, a learned mark and a transcript.
fn library() -> (Db, i64, Vec<i64>) {
    let mut db = Db::in_memory().unwrap();
    db.import(&payload(&["T"], &six()), "mcp:t", CREATE, NOW)
        .unwrap();
    let topic = root(&db);
    let all = ids(&db, topic);
    let note = all[0];
    db.set_highlight_notes(
        note,
        &[HighlightChange {
            id: "abcd1234".into(),
            note: Some(SECRET.into()),
            status: Some("study".into()),
        }],
    )
    .unwrap();
    db.set_video(
        note,
        &VideoInput {
            video_id: "abcdefghijk".into(),
            title: SECRET.into(),
            lang: "en".into(),
            source: "pasted".into(),
            transcript: vec![Line {
                t: Some(1),
                text: SECRET.into(),
            }],
        },
    )
    .unwrap();
    db.set_learned(&[note], true, NOW).unwrap();
    (db, topic, all)
}

fn assert_clean(label: &str, shown: String) {
    assert!(
        !shown.contains(SECRET),
        "{label} shows a trashed item: {shown}"
    );
}

#[test]
fn no_read_returns_anything_of_a_trashed_item() {
    let (mut db, topic, all) = library();
    for id in &all {
        db.trash_item(*id, NOW).unwrap();
    }

    assert_eq!(db.topics(NOW).unwrap()[0].notes, 0);
    assert_clean("topics", format!("{:?}", db.topics(NOW).unwrap()));
    assert_clean("items", format!("{:?}", db.items(topic).unwrap()));
    assert_clean("listed", format!("{:?}", db.listed_items(topic).unwrap()));
    assert_clean("challenges", format!("{:?}", db.challenges().unwrap()));
    assert_clean(
        "export",
        format!(
            "{:?}",
            db.export_payloads(atlas_core::export::Limits {
                max_items: 500,
                max_bytes: 4_000_000
            })
            .unwrap()
        ),
    );
    assert_clean(
        "search",
        format!("{:?}", db.search_items(SECRET, None, 20).unwrap().hits),
    );
    assert_clean("paths", format!("{:?}", db.topic_paths(16).unwrap().topics));
    assert_clean(
        "words",
        format!("{:?}", db.highlight_words(None, None, 100).unwrap()),
    );
    assert_clean(
        "drill",
        format!("{:?}", db.drill_with(topic, true, NOW).unwrap()),
    );
    assert_eq!(db.drill_pool(topic, NOW).unwrap().available, 0);
    let pool = db.exam_pool(&[topic]).unwrap();
    assert_eq!((pool.available, pool.learned_excluded), (0, 0));
    assert!(db.start_exam(&[topic], 5, NOW).is_err());
    let harmless = format::parse(&payload(
        &["T"],
        &[json!({ "type": "card", "front": "f", "back": "b" })],
    ))
    .unwrap();
    assert_clean(
        "check",
        format!("{:?}", db.check_import(&harmless).unwrap().similar),
    );
}

#[test]
fn every_way_to_reach_a_trashed_item_by_id_says_it_is_in_the_trash() {
    let (mut db, _, all) = library();
    let [note, card, choice, challenge, drawing, code] = all[..] else {
        panic!("six items");
    };
    for id in &all {
        db.trash_item(*id, NOW).unwrap();
    }
    let change = [HighlightChange {
        id: "abcd1234".into(),
        note: Some("new".into()),
        status: None,
    }];
    let cards = [HighlightCard {
        id: "efgh5678".into(),
        front: "f".into(),
        back: "b".into(),
    }];
    let item: format::Item =
        serde_json::from_value(json!({ "type": "card", "front": "x", "back": "y" })).unwrap();
    let video = VideoInput {
        video_id: "abcdefghijk".into(),
        title: "t".into(),
        lang: "en".into(),
        source: "pasted".into(),
        transcript: Vec::new(),
    };
    let results: Vec<(&str, Result<(), Error>)> = vec![
        ("answer card", db.answer_card(card, true, 1, NOW)),
        (
            "answer choice",
            db.answer_choice(choice, 0, false, 1, NOW).map(drop),
        ),
        ("edit card", db.update_item(card, 1, item, NOW).map(drop)),
        (
            "edit note",
            db.update_note(note, 1, "t", "b", vec![], NOW).map(drop),
        ),
        (
            "edit drawing",
            db.update_drawing(drawing, 1, "t", "{\"elements\":[]}", NOW)
                .map(drop),
        ),
        ("learned", db.set_learned(&[card], true, NOW)),
        ("unlearned", db.set_learned(&[note], false, NOW)),
        ("highlight note", db.set_highlight_notes(note, &change)),
        ("highlight read", db.highlight_notes(note).map(drop)),
        (
            "cards",
            db.create_highlight_cards(note, &cards, NOW).map(drop),
        ),
        ("cards made", db.highlight_cards_made(note).map(drop)),
        ("transcript", db.set_video(note, &video)),
        (
            "transcript read",
            db.video_of(note, "abcdefghijk").map(drop),
        ),
        ("note own", db.note_own(note, 1).map(drop)),
        ("drawing", db.drawing(drawing).map(drop)),
        ("code", db.code_item(code).map(drop)),
        ("challenge", db.challenge(challenge).map(drop)),
        ("tests", db.challenge_tests(challenge, 1).map(drop)),
        ("attempt", db.record_attempt(challenge, 1, true, 1, NOW)),
        ("trash again", db.trash_item(card, NOW).map(drop)),
    ];
    for (label, result) in results {
        assert!(matches!(result, Err(Error::Trashed)), "{label}: {result:?}");
    }
    for unknown in [0, -1, 999] {
        assert!(
            matches!(db.trash_item(unknown, NOW), Err(Error::Rejected(_))),
            "{unknown}"
        );
    }
}

#[test]
fn importing_the_key_of_a_trashed_item_adds_a_new_one() {
    for update_existing in [false, true] {
        let mut db = Db::in_memory().unwrap();
        let card = json!({ "type": "card", "key": "k", "front": "f", "back": "b" });
        let note = json!({ "type": "note", "key": "k", "title": "t", "body": "b" });
        db.import(
            &payload(&["T"], std::slice::from_ref(&card)),
            "t",
            CREATE,
            NOW,
        )
        .unwrap();
        let topic = root(&db);
        let options = ImportOptions {
            create_topics: false,
            update_existing,
        };
        // The same content, then another kind under the same key.
        for (round, next) in [&card, &note].into_iter().enumerate() {
            let last = *ids(&db, topic).last().unwrap();
            db.trash_item(last, NOW).unwrap();
            let parsed = format::parse(&payload(&["T"], std::slice::from_ref(next))).unwrap();
            let preview = db.preview_import(&parsed, options).unwrap();
            assert_eq!(
                (preview.would_add, preview.problems.len()),
                (1, 0),
                "{round}"
            );
            let report = db.import_payload(&parsed, "t", options, NOW).unwrap();
            assert_eq!(report.added, 1, "{round}");
            assert_eq!(ids(&db, topic).len(), 1);
            assert!(ids(&db, topic)[0] > last);
        }
    }
}

#[test]
fn trashing_between_check_and_import_saves_nothing() {
    let mut db = Db::in_memory().unwrap();
    let card = json!({ "type": "card", "key": "k", "front": "f", "back": "b" });
    let text = payload(&["T"], &[card]);
    db.import(&text, "t", CREATE, NOW).unwrap();
    let parsed = format::parse(&text).unwrap();
    let check = db.check_import(&parsed).unwrap();
    assert_eq!(check.unchanged, 1);
    let topic = root(&db);
    db.trash_item(ids(&db, topic)[0], NOW).unwrap();
    assert!(matches!(
        db.import_checked(&parsed, "t", CREATE, &check.seal, NOW),
        Err(Error::Changed)
    ));
    assert!(ids(&db, topic).is_empty());
}

use atlas_core::study::GOOD;
use atlas_core::trash::{Destination, Restored};

fn renamed(restored: &Restored) -> Option<&str> {
    match restored {
        Restored::Item { renamed_key, .. } => renamed_key.as_deref(),
        other => panic!("{other:?}"),
    }
}

fn keys(db: &Db, topic: i64) -> Vec<String> {
    db.items(topic)
        .unwrap()
        .iter()
        .map(|i| i.content.key().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_restored_item_comes_back_with_its_id_revision_and_history() {
    let (mut db, topic, all) = library();
    let [note, card, ..] = all[..] else {
        panic!("six items");
    };
    db.answer_card(card, true, 5, NOW).unwrap();
    let drill_before = db.drill_pool(topic, NOW + 1).unwrap().available;
    let before = format!("{:?}", db.items(topic).unwrap());
    let kept = db.highlight_notes(note).unwrap();
    let video = db.video_of(note, "abcdefghijk").unwrap();
    for id in [note, card] {
        let entry = db.trash_item(id, NOW).unwrap();
        let restored = db.restore_entry(entry, Destination::Original, NOW).unwrap();
        assert_eq!(renamed(&restored), None);
    }
    assert_eq!(format!("{:?}", db.items(topic).unwrap()), before);
    assert_eq!(db.highlight_notes(note).unwrap(), kept);
    assert_eq!(db.video_of(note, "abcdefghijk").unwrap(), video);
    assert!(db.listed_items(topic).unwrap()[0].learned_at.is_some());
    assert_eq!(
        db.drill_pool(topic, NOW + 1).unwrap().available,
        drill_before
    );
    assert!(db.list_trash().unwrap().is_empty());
    let _ = GOOD;
}

#[test]
fn a_taken_key_gets_a_number_and_nothing_is_overwritten() {
    let mut db = Db::in_memory().unwrap();
    let card =
        |front: &str, key: &str| json!({ "type": "card", "key": key, "front": front, "back": "b" });
    let add = |db: &mut Db, front: &str, key: &str| {
        db.import(&payload(&["T"], &[card(front, key)]), "t", CREATE, NOW)
            .unwrap();
    };
    add(&mut db, "one", "k");
    let topic = root(&db);
    let first = db.trash_item(ids(&db, topic)[0], NOW).unwrap();
    add(&mut db, "two", "k");
    let second = db.trash_item(ids(&db, topic)[0], NOW).unwrap();
    add(&mut db, "three", "k");

    let restored = db.restore_entry(first, Destination::Original, NOW).unwrap();
    assert_eq!(renamed(&restored), Some("k-2"));
    let restored = db
        .restore_entry(second, Destination::Original, NOW)
        .unwrap();
    assert_eq!(renamed(&restored), Some("k-3"));
    let mut found = keys(&db, topic);
    found.sort();
    assert_eq!(found, ["k", "k-2", "k-3"]);
    assert!(matches!(
        db.restore_entry(second, Destination::Original, NOW),
        Err(Error::Rejected(_))
    ));

    // As long a key as there can be, ending in an emoji: cut by whole characters.
    let long = format!("{}🙂", "a".repeat(format::MAX_TEXT - 1));
    add(&mut db, "long", &long);
    let id = *ids(&db, topic).last().unwrap();
    let entry = db.trash_item(id, NOW).unwrap();
    add(&mut db, "other", &long);
    let restored = db.restore_entry(entry, Destination::Original, NOW).unwrap();
    let key = renamed(&restored).unwrap();
    assert_eq!(key.chars().count(), format::MAX_TEXT);
    assert!(key.ends_with("-2"));
}

#[test]
fn a_renamed_challenge_says_its_progress_is_gone() {
    let (mut db, topic, all) = library();
    let challenge = all[3];
    db.record_attempt(challenge, 1, true, 1, NOW).unwrap();
    let entry = db.trash_item(challenge, NOW).unwrap();
    db.import(&payload(&["T"], &[six()[3].clone()]), "t", CREATE, NOW)
        .unwrap();
    let restored = db.restore_entry(entry, Destination::Original, NOW).unwrap();
    assert!(
        matches!(restored, Restored::Item { challenge_reset: true, id, .. } if id == challenge),
        "{restored:?}"
    );
    let found = db.challenge(challenge).unwrap();
    assert!(!found.summary.solved && !found.summary.shipped);
    assert_eq!(keys(&db, topic).len(), 7);
}

#[test]
fn the_list_holds_titles_only_and_the_newest_first() {
    let (mut db, _, all) = library();
    assert!(db.list_trash().unwrap().is_empty());
    for (n, id) in all.iter().enumerate() {
        db.trash_item(*id, NOW + n as i64).unwrap();
    }
    let list = db.list_trash().unwrap();
    let kinds: Vec<&str> = list.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "code",
            "drawing",
            "challenge",
            "multiple_choice",
            "card",
            "note"
        ]
    );
    for entry in &list {
        assert_eq!(entry.title, SECRET, "{}", entry.kind);
        assert_eq!(entry.path, ["T"]);
    }
    let shown = format!("{list:?}");
    for hidden in ["elements", "-- ", "abcd1234"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
}

#[test]
fn long_and_odd_titles_are_cut_by_characters() {
    let mut db = Db::in_memory().unwrap();
    let odd = "\u{202E}a\u{200B}b\n👨‍👩‍👧 שלום ";
    for title in ["x".repeat(200), "x".repeat(201), odd.repeat(30)] {
        let note = json!({ "type": "note", "title": title, "body": "b" });
        db.import(&payload(&["T"], &[note]), "t", CREATE, NOW)
            .unwrap();
    }
    let topic = root(&db);
    for id in ids(&db, topic) {
        db.trash_item(id, NOW).unwrap();
    }
    let lengths: Vec<usize> = db
        .list_trash()
        .unwrap()
        .iter()
        .map(|e| e.title.chars().count())
        .collect();
    assert_eq!(lengths, [201, 201, 200]);
}

/// The ids of the topics by name, over the whole live tree.
fn topic_ids(db: &Db) -> std::collections::HashMap<String, i64> {
    fn walk(list: &[atlas_core::study::Topic], out: &mut std::collections::HashMap<String, i64>) {
        for topic in list {
            out.insert(topic.name.clone(), topic.id);
            walk(&topic.children, out);
        }
    }
    let mut out = Default::default();
    walk(&db.topics(NOW).unwrap(), &mut out);
    out
}

/// `T > U > V`, with the items of [`six`] spread over the three levels.
fn tree() -> (Db, std::collections::HashMap<String, i64>) {
    let mut db = Db::in_memory().unwrap();
    let items = six();
    for (path, items) in [
        (vec!["T"], &items[0..2]),
        (vec!["T", "U"], &items[2..4]),
        (vec!["T", "U", "V"], &items[4..6]),
    ] {
        db.import(&payload(&path, items), "mcp:t", CREATE, NOW)
            .unwrap();
    }
    let ids = topic_ids(&db);
    (db, ids)
}

#[test]
fn a_trashed_topic_leaves_nothing_live() {
    let (mut db, topics) = tree();
    db.trash_topic(topics["T"], NOW).unwrap();
    assert!(db.topics(NOW).unwrap().is_empty());
    for id in topics.values() {
        assert!(db.items(*id).unwrap().is_empty());
    }
    assert!(db.challenges().unwrap().is_empty());
    assert!(db.search_items(SECRET, None, 20).unwrap().hits.is_empty());
    assert!(db.search_items(SECRET, Some(&["T".into()]), 20).is_err());
    assert!(db.highlight_words(None, None, 10).unwrap().words.is_empty());
    assert!(
        db.export_payloads(atlas_core::export::Limits {
            max_items: 500,
            max_bytes: 4_000_000
        })
        .unwrap()
        .is_empty()
    );
    let parsed = format::parse(&payload(
        &["T2"],
        &[json!({ "type": "card", "front": "f", "back": "b" })],
    ))
    .unwrap();
    assert!(db.check_import(&parsed).unwrap().similar.is_empty());
    let refused = db.import_payload(&parsed, "t", ImportOptions::default(), NOW);
    assert!(matches!(refused, Err(Error::MissingTopic { similar, .. }) if similar.is_empty()));
    // The library was emptied, not never used.
    assert!(!db.is_empty().unwrap());
    assert!(!db.seed_if_empty(NOW).unwrap());
    assert!(db.agent_batches().unwrap().len() == 3);
    assert!(matches!(
        db.trash_topic(topics["T"], NOW),
        Err(Error::Rejected(_))
    ));
}

#[test]
fn a_trashed_topic_takes_nothing_new() {
    let (mut db, topics) = tree();
    let (top, sub) = (topics["T"], topics["U"]);
    db.trash_topic(sub, NOW).unwrap();
    let other = db.create_topic(None, "Other").unwrap();
    assert!(db.create_note(sub, "t", "b", vec![], NOW).is_err());
    assert!(db.create_topic(Some(sub), "x").is_err());
    assert!(db.rename_topic(sub, "x").is_err());
    assert!(db.move_topic(sub, None).is_err());
    assert!(db.move_topic(other, Some(sub)).is_err());
    assert!(db.merge_topic(other, sub, NOW).is_err());
    assert!(db.merge_topic(sub, other, NOW).is_err());
    // Its name is free for a live one.
    db.create_topic(Some(top), "U").unwrap();
}

#[test]
fn counts_show_drawings_and_what_is_in_the_trash() {
    let mut db = Db::in_memory().unwrap();
    let topic = db.create_topic(None, "D").unwrap();
    let scene = r#"{"elements":[]}"#;
    let drawing = db.create_drawing(topic, "d", scene, NOW).unwrap();
    let found = &db.topics(NOW).unwrap()[0];
    assert_eq!((found.drawings, found.trashed), (1, 0));
    assert!(db.delete_topic(topic, None, NOW).is_err());
    db.trash_item(drawing, NOW).unwrap();
    let found = &db.topics(NOW).unwrap()[0];
    assert_eq!((found.drawings, found.trashed), (0, 1));
    assert!(db.delete_topic(topic, None, NOW).is_err(), "not empty");
}

#[test]
fn moving_and_merging_carry_what_is_trashed_without_joining_or_counting_it() {
    let mut db = Db::in_memory().unwrap();
    let card = json!({ "type": "card", "key": "k", "front": "f", "back": "b" });
    for path in [vec!["A"], vec!["A", "Same"], vec!["B"], vec!["B", "Same"]] {
        db.import(
            &payload(&path, std::slice::from_ref(&card)),
            "t",
            CREATE,
            NOW,
        )
        .unwrap();
    }
    let tree = db.topics(NOW).unwrap();
    let (a, b) = (tree[0].id, tree[1].id);
    let same_a = tree[0].children[0].id;
    let own = db.items(a).unwrap().iter().find(|i| i.id == 1).unwrap().id;
    db.trash_item(own, NOW).unwrap();
    db.trash_topic(same_a, NOW).unwrap();

    let report = db.merge_topic(a, b, NOW).unwrap();
    assert_eq!((report.items_moved, report.renamed_keys.len()), (0, 0));
    let found = db.topics(NOW).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].children.len(), 1, "the trashed one did not join");
    assert_eq!(found[0].trashed, 2);
    assert_eq!(db.list_trash().unwrap().len(), 2);
}

#[test]
fn undoing_an_import_keeps_what_is_in_the_trash_and_hides_empty_imports() {
    let mut db = Db::in_memory().unwrap();
    let card = |front: &str| json!({ "type": "card", "front": front, "back": "b" });
    db.import(
        &payload(&["T"], &[card("1"), card("2")]),
        "mcp:x",
        CREATE,
        NOW,
    )
    .unwrap();
    let topic = root(&db);
    db.trash_item(ids(&db, topic)[0], NOW).unwrap();
    let batch = db.agent_batches().unwrap()[0].id;
    let report = db.undo_batch(batch).unwrap();
    assert_eq!((report.removed, report.kept), (1, 1));
    assert_eq!(db.list_trash().unwrap().len(), 1);

    // More than a page of imports that hold nothing do not push a real one out of the list.
    for _ in 0..55 {
        db.import(&payload(&["T"], &[card("same")]), "mcp:y", CREATE, NOW)
            .unwrap();
        let newest = db.agent_batches().unwrap()[0].id;
        db.undo_batch(newest).unwrap();
    }
    assert_eq!(db.agent_batches().unwrap().len(), 1);
}

fn shape(db: &Db) -> String {
    format!("{:?}", db.topics(NOW).unwrap())
}

#[test]
fn a_restored_tree_is_as_it_was_and_earlier_deletions_stay() {
    let (mut db, topics) = tree();
    let card = db.items(topics["T"]).unwrap()[1].id;
    let early = db.trash_item(card, NOW).unwrap();
    let before = shape(&db);
    let items = format!("{:?}", db.items(topics["T"]).unwrap());
    let entry = db.trash_topic(topics["T"], NOW + 1).unwrap();
    let listed = &db.list_trash().unwrap()[0];
    assert_eq!(
        (listed.kind.as_str(), listed.items, listed.subtopics),
        ("topic", 5, 2)
    );
    assert_eq!(
        db.restore_entry(early, Destination::Original, NOW).unwrap(),
        Restored::NeedsDestination,
        "its topic is in the Trash"
    );
    let restored = db.restore_entry(entry, Destination::Original, NOW).unwrap();
    assert_eq!(
        restored,
        Restored::Topic {
            id: topics["T"],
            renamed: None
        }
    );
    assert_eq!(shape(&db), before);
    assert_eq!(format!("{:?}", db.items(topics["T"]).unwrap()), items);
    assert_eq!(db.list_trash().unwrap().len(), 1);
}

#[test]
fn a_subtopic_waits_for_its_parent_or_takes_another_place() {
    let (mut db, topics) = tree();
    let inner = db.trash_topic(topics["V"], NOW).unwrap();
    db.trash_topic(topics["T"], NOW).unwrap();
    assert_eq!(
        db.restore_entry(inner, Destination::Original, NOW).unwrap(),
        Restored::NeedsDestination
    );
    assert!(db.topics(NOW).unwrap().is_empty(), "nothing changed");
    db.restore_entry(inner, Destination::Top, NOW).unwrap();
    assert_eq!(db.topics(NOW).unwrap()[0].name, "V");
}

#[test]
fn a_taken_name_gets_a_number_and_nothing_is_merged() {
    let mut db = Db::in_memory().unwrap();
    for name in ["Rust".to_string(), "n".repeat(format::MAX_TEXT)] {
        let old = db.create_topic(None, &name).unwrap();
        let entry = db.trash_topic(old, NOW).unwrap();
        let new = db.create_topic(None, &name).unwrap();
        let restored = db.restore_entry(entry, Destination::Original, NOW).unwrap();
        let Restored::Topic {
            id,
            renamed: Some(renamed),
        } = restored
        else {
            panic!("{restored:?}");
        };
        assert_eq!(id, old);
        assert!(renamed.ends_with(" (2)"));
        assert!(renamed.chars().count() <= format::MAX_TEXT);
        let found = topic_ids(&db);
        assert_eq!((found[&name], found[&renamed]), (new, old));
    }
}

#[test]
fn sixteen_levels_are_restored_and_seventeen_ask() {
    let mut db = Db::in_memory().unwrap();
    let mut chain = vec![db.create_topic(None, "1").unwrap()];
    for n in 2..=format::MAX_DEPTH - 1 {
        let parent = chain.last().copied();
        chain.push(db.create_topic(parent, &n.to_string()).unwrap());
    }
    let two = db.create_topic(None, "two").unwrap();
    db.create_topic(Some(two), "below").unwrap();
    let entry = db.trash_topic(two, NOW).unwrap();
    // Under the fifteenth level its two levels would make seventeen.
    let deepest = *chain.last().unwrap();
    assert!(
        db.restore_entry(entry, Destination::Topic(deepest), NOW)
            .is_err()
    );
    db.restore_entry(entry, Destination::Topic(chain[chain.len() - 2]), NOW)
        .unwrap();
    // Sixteen. Trashed again, a move cannot push it past the limit, so it goes back.
    let entry = db.trash_topic(two, NOW).unwrap();
    let above = db.create_topic(None, "above").unwrap();
    assert!(db.move_topic(chain[0], Some(above)).is_err());
    assert!(matches!(
        db.restore_entry(entry, Destination::Original, NOW).unwrap(),
        Restored::Topic { .. }
    ));
}

/// A damaged file with two items under one item entry: the list shows one, so neither call may
/// touch the entry.
#[test]
fn an_item_entry_that_holds_two_items_is_neither_restored_nor_purged() {
    let path = std::env::temp_dir().join(format!(
        "atlas-crowded-{}-{:?}.db",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut db = Db::open(&path).unwrap();
    db.import(
        &payload(
            &["T"],
            &[
                json!({"type": "card", "front": "a", "back": "b"}),
                json!({"type": "card", "front": "c", "back": "d"}),
            ],
        ),
        "app",
        ImportOptions {
            create_topics: true,
            update_existing: false,
        },
        0,
    )
    .unwrap();
    let topic = db.topics(0).unwrap()[0].id;
    let held = ids(&db, topic);
    let entry = db.trash_item(held[0], 1).unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("UPDATE items SET trash_id = ?1", [entry])
        .unwrap();
    assert!(db.purge_entries(&[entry]).is_err());
    assert!(db.restore_entry(entry, Destination::Original, 2).is_err());
    assert_eq!(db.list_trash().unwrap().len(), 1);
    drop(db);
    let _ = std::fs::remove_file(&path);
}
