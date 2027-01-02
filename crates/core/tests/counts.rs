use atlas_core::Db;
use atlas_core::study::{Prompt, Topic};

const NOW: i64 = 1_800_000_000;

/// Every topic's counts must match what its items and drill queue actually hold.
fn check(db: &Db, topics: &[Topic], now: i64) {
    for topic in topics {
        let items = db.items(topic.id).unwrap().len() as i64;
        assert_eq!(
            topic.notes + topic.cards + topic.questions + topic.challenges + topic.code,
            items,
            "{}",
            topic.name
        );
        assert_eq!(
            topic.due,
            db.drill(topic.id, now).unwrap().len(),
            "{}",
            topic.name
        );
        check(db, &topic.children, now);
    }
}

#[test]
fn counts_match_the_drill_queue() {
    let mut db = Db::in_memory().unwrap();
    db.seed_if_empty(NOW).unwrap();
    db.create_topic(None, "Empty").unwrap();
    check(&db, &db.topics(NOW).unwrap(), NOW);

    let math = db
        .topics(NOW)
        .unwrap()
        .iter()
        .find(|t| t.name == "Math")
        .unwrap()
        .id;
    for (n, prompt) in db
        .drill(math, NOW)
        .unwrap()
        .into_iter()
        .take(14)
        .enumerate()
    {
        match prompt {
            Prompt::Card { id, .. } => db.answer_card(id, n % 2 == 0, 1, NOW).unwrap(),
            Prompt::MultipleChoice { id, .. } => {
                db.answer_choice(id, n % 2, false, 1, NOW).unwrap();
            }
        }
    }
    for now in [NOW, NOW + 3_600, NOW + 400 * 86_400] {
        check(&db, &db.topics(now).unwrap(), now);
    }
}

#[test]
fn stays_fast_with_many_topics() {
    let mut db = Db::in_memory().unwrap();
    let mut parent = None;
    for n in 0..400 {
        let id = db.create_topic(parent, &format!("topic {n}")).unwrap();
        db.create_note(id, "n", "b", vec![], NOW).unwrap();
        parent = (n % 4 != 3).then_some(id);
    }
    let started = std::time::Instant::now();
    db.topics(NOW).unwrap();
    // The bound holds for a debug build; a query for each topic would take many times longer.
    assert!(
        started.elapsed().as_millis() < 250,
        "{:?}",
        started.elapsed()
    );
}
