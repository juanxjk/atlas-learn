use atlas_core::format::{Choice, Item};
use atlas_core::{Db, Error, ImportOptions};

const NOW: i64 = 1_800_000_000;

fn setup() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let json = r#"{"version":1,"topic":["Code"],"items":[
        {"type":"card","key":"c","front":"f","back":"b","tags":["a, b"]},
        {"type":"multiple_choice","key":"q","prompt":"p","options":[
            {"text":"yes","correct":true},
            {"text":"no","correct":false,"explanation":"why"}]},
        {"type":"note","title":"t","body":"b"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(json, "t", options, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    (db, topic)
}

fn card(front: &str, back: &str) -> Item {
    Item::Card {
        key: None,
        tags: vec![],
        front: front.into(),
        back: back.into(),
    }
}

fn choice(text: &str, correct: bool, explanation: Option<&str>) -> Choice {
    Choice {
        text: text.into(),
        correct,
        explanation: explanation.map(Into::into),
    }
}

fn question(options: Vec<Choice>) -> Item {
    Item::MultipleChoice {
        key: None,
        tags: vec![],
        prompt: "p2".into(),
        options,
    }
}

/// "no" becomes the right answer and moves to the front.
fn swapped() -> Item {
    question(vec![
        choice("no", true, None),
        choice("yes", false, Some("not any more")),
    ])
}

fn errors(result: atlas_core::Result<i64>) -> Vec<String> {
    match result {
        Err(Error::Invalid(list)) => list,
        other => panic!("expected invalid content, got {other:?}"),
    }
}

fn stored(db: &Db, topic: i64) -> String {
    serde_json::to_string(&db.items(topic).unwrap()).unwrap()
}

#[test]
fn saves_a_new_revision_and_keeps_the_key() {
    let (mut db, topic) = setup();
    let items = db.items(topic).unwrap();
    let (c, q) = (items[0].id, items[1].id);

    // A key sent by the caller is ignored.
    let mut edited = card("front", "back");
    if let Item::Card { key, .. } = &mut edited {
        *key = Some("other".into());
    }
    assert_eq!(db.update_item(c, 1, edited, NOW).unwrap(), 2);
    assert_eq!(db.update_item(q, 1, swapped(), NOW).unwrap(), 2);
    // Saving the same content adds no revision.
    assert_eq!(db.update_item(q, 2, swapped(), NOW).unwrap(), 2);

    let items = db.items(topic).unwrap();
    assert_eq!((items[0].revision, items[0].content.key()), (2, Some("c")));
    assert_eq!((items[1].revision, items[1].content.key()), (2, Some("q")));
    let Item::Card { front, .. } = &items[0].content else {
        panic!("not a card")
    };
    assert_eq!(front, "front");
}

#[test]
fn keeps_the_schedule_and_what_an_exam_showed() {
    let (mut db, topic) = setup();
    let items = db.items(topic).unwrap();
    let (c, q) = (items[0].id, items[1].id);
    db.answer_card(c, true, 10, NOW).unwrap();
    db.answer_choice(q, 0, false, 10, NOW).unwrap();
    assert_eq!(db.drill(topic, NOW + 1).unwrap().len(), 0);
    let exam = db.start_exam(&[topic], 1, NOW).unwrap();

    db.update_item(c, 1, card("new", "new"), NOW + 1).unwrap();
    db.update_item(q, 1, swapped(), NOW + 1).unwrap();

    // Still scheduled for later, not new again.
    assert_eq!(db.drill(topic, NOW + 2).unwrap().len(), 0);
    // The exam is marked against the question as it was asked: option 0 was right.
    let result = db.submit_exam(exam.id, &[Some(0)], NOW + 2).unwrap();
    assert_eq!((result.correct, result.review[0].prompt.as_str()), (1, "p"));
    // A later answer is marked against the new content.
    assert!(db.answer_choice(q, 0, false, 10, NOW + 3).unwrap().correct);
}

#[test]
fn refuses_what_import_would_refuse() {
    let (mut db, topic) = setup();
    let items = db.items(topic).unwrap();
    let (c, q) = (items[0].id, items[1].id);
    let before = stored(&db, topic);
    let long = "a".repeat(20_001);

    for (front, back) in [
        (" ", "x"),
        ("x", ""),
        ("x", "bell\u{7}"),
        ("x", long.as_str()),
    ] {
        let list = errors(db.update_item(c, 1, card(front, back), NOW));
        assert_eq!(list.len(), 1, "{front:?}: {list:?}");
    }
    let right = || choice("r", true, None);
    let wrong = || choice("w", false, Some("e"));
    for (options, expected) in [
        (vec![right()], "options: needs 2 to 6 options"),
        (
            std::iter::once(right())
                .chain((0..6).map(|_| wrong()))
                .collect(),
            "options: needs 2 to 6 options",
        ),
        (
            vec![wrong(), wrong()],
            "options: needs exactly one correct option",
        ),
        (
            vec![right(), right()],
            "options: needs exactly one correct option",
        ),
        (
            vec![right(), choice("w", false, None)],
            "option 2: a wrong option needs an explanation",
        ),
        (
            vec![right(), choice(" ", false, Some("e"))],
            "option 2.text: must not be empty",
        ),
    ] {
        let list = errors(db.update_item(q, 1, question(options), NOW));
        assert_eq!(list, [expected]);
    }
    assert_eq!(stored(&db, topic), before);
}

#[test]
fn refuses_stale_missing_and_mismatched_saves() {
    let (mut db, topic) = setup();
    let items = db.items(topic).unwrap();
    let (c, q, note) = (items[0].id, items[1].id, items[2].id);
    db.update_item(c, 1, card("mine", "mine"), NOW).unwrap();
    let before = stored(&db, topic);

    let as_note = Item::Note {
        key: None,
        tags: vec![],
        title: "x".into(),
        body: "x".into(),
    };
    for (id, revision, item, expected) in [
        (c, 1, card("stale", "stale"), "changed since you opened it"),
        (9_999, 1, card("x", "x"), "no longer exists"),
        (q, 1, card("x", "x"), "not a card"),
        (note, 1, card("x", "x"), "not a card"),
        (note, 1, as_note, "only cards, questions and code"),
    ] {
        match db.update_item(id, revision, item, NOW) {
            Err(Error::Rejected(why)) => assert!(why.contains(expected), "{why}"),
            other => panic!("{expected}: {other:?}"),
        }
    }
    assert_eq!(stored(&db, topic), before);
}
