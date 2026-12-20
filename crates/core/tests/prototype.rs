use atlas_core::study::{NEW_PER_DAY, Prompt};
use atlas_core::{Db, Error, ImportOptions, format, seed};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

fn question(answer: &str) -> String {
    format!(
        r#"{{"version":1,"topic":["Math"],"items":[{{"type":"multiple_choice","key":"k","prompt":"{answer}?",
        "options":[{{"text":"a","correct":true}},{{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
    )
}

fn seeded() -> (Db, i64) {
    let mut db = Db::in_memory().unwrap();
    assert!(db.seed_if_empty(NOW).unwrap());
    let math = db
        .topics(NOW)
        .unwrap()
        .iter()
        .find(|t| t.name == "Math")
        .unwrap()
        .id;
    (db, math)
}

fn errors(json: &str) -> String {
    match format::parse(json) {
        Err(Error::Invalid(list)) => list.join("; "),
        other => panic!("expected invalid, got {other:?}"),
    }
}

#[test]
fn seeds_follow_the_contract() {
    for json in seed::SEEDS {
        format::parse(json).unwrap();
    }
    let (mut db, math) = seeded();
    assert!(!db.seed_if_empty(NOW).unwrap(), "seeding happens once");
    let tree = db.topics(NOW).unwrap();
    let names: Vec<&str> = tree.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Math", "Programming", "Languages", "Welcome"]);
    assert_eq!(tree[0].children.len(), 4);
    assert_eq!(tree[1].children.len(), 5);
    assert!(tree[1].notes == 8 && tree[1].questions == 20);
    assert_eq!((tree[0].challenges, tree[1].challenges), (0, 31));
    assert!(tree[0].notes == 4 && tree[0].questions >= 10);
    assert_eq!(tree[2].children.len(), 2);
    assert!(tree[2].notes == 6 && tree[2].questions == 0);
    assert!(db.items(math).unwrap().len() > 20);
}

#[test]
fn rejects_each_broken_rule() {
    let ok = question("q");
    assert!(format::parse(&ok).is_ok());
    for (from, to, expected) in [
        (r#""version":1"#, r#""version":2"#, "version"),
        (r#"["Math"]"#, "[]", "topic"),
        (r#"["Math"]"#, r#"[" "]"#, "must not be empty"),
        (r#""key":"k""#, r#""key":"k","extra":1"#, "unknown field"),
        (
            r#""correct":true"#,
            r#""correct":false"#,
            "exactly one correct",
        ),
        (r#","explanation":"no""#, "", "needs an explanation"),
        (
            r#""type":"multiple_choice""#,
            r#""type":"essay""#,
            "unknown variant",
        ),
        ("q?", r"\frac", "control character"),
    ] {
        let found = errors(&ok.replace(from, to));
        assert!(found.contains(expected), "{to}: {found}");
    }
}

#[test]
fn import_is_all_or_nothing_and_guards_topics_and_keys() {
    let mut db = Db::in_memory().unwrap();
    let missing = db.import(&question("one"), "t", ImportOptions::default(), NOW);
    assert!(matches!(missing, Err(Error::MissingTopic { .. })));
    assert!(db.is_empty().unwrap());

    assert_eq!(
        db.import(&question("one"), "t", CREATE, NOW).unwrap().added,
        1
    );
    assert_eq!(
        db.import(&question("one"), "t", CREATE, NOW)
            .unwrap()
            .unchanged,
        1
    );
    let blocked = db.import(&question("two"), "t", CREATE, NOW);
    assert!(matches!(blocked, Err(Error::ExistingKeys(_))));

    let update = ImportOptions {
        update_existing: true,
        ..CREATE
    };
    let lower = question("two").replace("Math", " math ");
    assert_eq!(db.import(&lower, "t", update, NOW).unwrap().updated, 1);
    assert_eq!(
        db.topics(NOW).unwrap().len(),
        1,
        "names ignore case and spaces"
    );
}

#[test]
fn drilling_schedules_and_caps_new_items() {
    let (mut db, math) = seeded();
    let queue = db.drill(math, NOW).unwrap();
    assert_eq!(queue.len(), NEW_PER_DAY as usize);
    for prompt in &queue {
        match prompt {
            Prompt::Card { id, .. } => db.answer_card(*id, true, 10, NOW).unwrap(),
            Prompt::MultipleChoice { id, .. } => {
                // Stored index 0 is the correct option in every seed.
                assert!(db.answer_choice(*id, 0, false, 10, NOW).unwrap().correct);
            }
        }
    }
    assert!(
        db.drill(math, NOW).unwrap().is_empty(),
        "allowance used, nothing due yet"
    );
    assert!(!db.drill(math, NOW + 400 * 86_400).unwrap().is_empty());
}

#[test]
fn a_wrong_drill_answer_explains_and_returns_soon() {
    let mut db = Db::in_memory().unwrap();
    db.import(&question("q"), "t", CREATE, NOW).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let Prompt::MultipleChoice { id, .. } = db.drill(topic, NOW).unwrap().remove(0) else {
        panic!("expected a question");
    };
    let feedback = db.answer_choice(id, 1, false, 10, NOW).unwrap();
    assert!(!feedback.correct);
    assert_eq!(feedback.explanation.as_deref(), Some("no"));
    assert_eq!(db.drill(topic, NOW + 3_600).unwrap().len(), 1);
}

#[test]
fn exam_scores_and_only_answered_mistakes_are_scheduled() {
    let (mut db, math) = seeded();
    let exam = db.start_exam(&[math, math], 3, NOW).unwrap();
    assert_eq!(exam.questions.len(), 3);
    let result = db
        .submit_exam(exam.id, &[Some(0), Some(1), None], NOW)
        .unwrap();
    assert_eq!((result.correct, result.total, result.percent), (1, 3, 33));
    assert_eq!(result.review[2].chosen, None);
    assert!(db.submit_exam(exam.id, &[None, None, None], NOW).is_err());
    // Exactly the one answered mistake was scheduled, and it is due within the hour.
    let all = db
        .topics(NOW + 3_600)
        .unwrap()
        .iter()
        .find(|t| t.id == math)
        .unwrap()
        .due;
    assert_eq!(all, NEW_PER_DAY as usize + 1);

    let big = db.start_exam(&[math], 1_000, NOW).unwrap();
    assert!(big.questions.len() < big.requested);
}
