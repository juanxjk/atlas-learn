use atlas_core::format::{Choice, Item, MAX_TEXT};
use atlas_core::{Db, Error};

const NOW: i64 = 1_800_000_000;

fn setup() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    let topic = db.create_topic(None, "Mine").unwrap();
    (db, topic)
}

fn card(front: &str) -> Item {
    Item::Card {
        key: Some("taken".into()),
        tags: vec!["a".into()],
        front: front.into(),
        back: "back".into(),
    }
}

fn question(correct: [bool; 2]) -> Item {
    Item::MultipleChoice {
        key: None,
        tags: vec![],
        prompt: "p".into(),
        options: correct
            .iter()
            .enumerate()
            .map(|(i, &correct)| Choice {
                text: format!("o{i}"),
                correct,
                explanation: (!correct).then(|| "why".into()),
            })
            .collect(),
    }
}

#[test]
fn create_item_adds_a_card_and_a_question_to_study() {
    let (mut db, topic) = setup();
    let first = db.create_item(topic, card("front"), NOW).unwrap();
    // The key is dropped, so a second one with it is another card and not a clash.
    let second = db.create_item(topic, card("front"), NOW).unwrap();
    assert_ne!(first, second);
    db.create_item(topic, question([true, false]), NOW).unwrap();

    assert!(
        db.items(topic)
            .unwrap()
            .iter()
            .all(|i| i.content.key().is_none())
    );
    let shown = &db.topics(NOW).unwrap()[0];
    assert_eq!((shown.cards, shown.questions, shown.due), (2, 1, 3));
    assert_eq!(db.drill(topic, NOW).unwrap().len(), 3);
    assert_eq!(db.exam_pool(&[topic]).unwrap().available, 1);
    // It can be edited like any other.
    assert_eq!(db.update_item(first, 1, card("new"), NOW).unwrap(), 2);
}

#[test]
fn create_item_refuses_what_it_cannot_store_and_writes_nothing() {
    let (mut db, topic) = setup();
    let long = "x".repeat(MAX_TEXT + 1);
    for bad in [
        card(""),
        card("  "),
        card(&long),
        question([false, false]),
        question([true, true]),
    ] {
        assert!(matches!(
            db.create_item(topic, bad, NOW),
            Err(Error::Invalid(_))
        ));
    }
    let note = Item::Note {
        key: None,
        tags: vec![],
        title: "t".into(),
        body: "b".into(),
    };
    assert!(db.create_item(topic, note, NOW).is_err());
    assert!(db.create_item(9_999, card("f"), NOW).is_err());
    assert!(db.items(topic).unwrap().is_empty());
    db.trash_topic(topic, NOW).unwrap();
    assert!(db.create_item(topic, card("f"), NOW).is_err());
    assert_eq!(db.topics(NOW).unwrap().len(), 0);
}
