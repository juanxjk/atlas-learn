//! Listing challenges, what may be shown, and the solved state.

use atlas_core::format::Difficulty;
use atlas_core::{Db, ImportOptions};
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: true,
};

fn challenge(key: &str, difficulty: &str) -> Value {
    json!({
        "type": "challenge",
        "key": key,
        "title": key,
        "difficulty": difficulty,
        "prompt": "Return it.",
        "function": "same",
        "starter": { "lua": "function same(x) end" },
        "tests": [
            { "args": [2.0], "expected": 2.0 },
            { "args": ["secret-input"], "expected": "secret-output", "hidden": true }
        ]
    })
}

fn import(db: &mut Db, source: &str, topic: &[&str], items: &[Value]) {
    let json = json!({ "version": 1, "topic": topic, "items": items }).to_string();
    db.import(&json, source, CREATE, NOW).unwrap();
}

/// Asks for every shipped challenge.
fn add_all(db: &mut Db) -> atlas_core::Result<usize> {
    let keys: Vec<String> = db
        .example_challenges()?
        .into_iter()
        .map(|c| c.key)
        .collect();
    db.add_example_challenges(&keys, NOW)
}

#[test]
fn lists_by_topic_and_difficulty_and_says_what_shipped() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["B"], &[challenge("mine", "easy")]);
    import(
        &mut db,
        "seed",
        &["A", "Sub"],
        &[challenge("hard", "hard"), challenge("easy", "easy")],
    );
    let list = db.challenges().unwrap();
    let rows: Vec<_> = list
        .iter()
        .map(|c| (c.topic.as_str(), c.title.as_str(), c.shipped, c.solved))
        .collect();
    assert_eq!(
        rows,
        [
            ("A > Sub", "easy", true, false),
            ("A > Sub", "hard", true, false),
            ("B", "mine", false, false)
        ]
    );
    assert_eq!(list[1].difficulty, Difficulty::Hard);

    // Replacing a shipped challenge by an import makes it someone else's code.
    let mut changed = challenge("easy", "easy");
    changed["starter"]["lua"] = json!("function same(x) return x end");
    import(&mut db, "app", &["A", "Sub"], &[changed]);
    assert!(!db.challenges().unwrap()[0].shipped);
}

#[test]
fn the_view_shows_examples_and_only_counts_hidden_tests() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["A"], &[challenge("c", "easy")]);
    let id = db.challenges().unwrap()[0].id;
    let view = db.challenge(id).unwrap();
    assert_eq!((view.hidden, view.examples.len(), view.revision), (1, 1, 1));
    assert_eq!(view.examples[0].args, ["2.0"]);
    assert_eq!(view.examples[0].expected, "2.0");
    let shown = serde_json::to_string(&view).unwrap();
    assert!(shown.contains("\"title\":\"c\"") && shown.contains("\"any_order\":false"));
    assert!(!shown.contains("secret"), "{shown}");

    let tests = db.challenge_tests(id, 1).unwrap();
    assert_eq!((tests.tests.len(), tests.function.as_str()), (2, "same"));
    assert!(db.challenge_tests(id, 2).is_err(), "another revision");
    assert!(db.challenge(id + 1).is_err());
}

#[test]
fn only_a_passing_attempt_at_the_current_revision_solves_it() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["A"], &[challenge("c", "easy")]);
    let id = db.challenges().unwrap()[0].id;
    let solved = |db: &Db| db.challenges().unwrap()[0].solved;

    db.record_attempt(id, 1, false, 3, NOW).unwrap();
    assert!(!solved(&db));
    db.record_attempt(id, 1, true, 3, NOW).unwrap();
    assert!(solved(&db) && db.challenge(id).unwrap().summary.solved);
    db.record_attempt(id, 1, false, 3, NOW).unwrap();
    assert!(solved(&db), "a later failure does not unsolve it");

    let mut changed = challenge("c", "easy");
    changed["tests"][0]["expected"] = json!(3);
    import(&mut db, "app", &["A"], &[changed]);
    assert!(!solved(&db), "the new revision is not solved");
    assert!(db.record_attempt(id, 1, true, 1, NOW).is_err());
    assert!(db.record_attempt(id + 1, 1, true, 1, NOW).is_err());

    // Attempts never create a schedule, so nothing becomes due.
    let topic = &db.topics(NOW + 10_000_000).unwrap()[0];
    assert_eq!((topic.due, topic.challenges), (0, 1));
}

#[test]
fn a_new_database_has_no_challenges_until_they_are_chosen() {
    let mut db = Db::in_memory().unwrap();
    db.seed_if_empty(NOW).unwrap();
    assert!(db.challenges().unwrap().is_empty());
    let programming = db
        .topics(NOW)
        .unwrap()
        .into_iter()
        .find(|t| t.name == "Programming")
        .unwrap();
    assert!(programming.children.iter().all(|t| t.name != "Challenges"));
    assert!(db.example_challenges().unwrap().iter().all(|c| !c.added));

    assert_eq!(add_all(&mut db).unwrap(), 31);
    let list = db.challenges().unwrap();
    assert_eq!(list.len(), 31);
    assert!(list.iter().all(|c| c.shipped && !c.solved));
}

#[test]
fn adding_examples_is_safe_to_repeat_and_changes_nothing_else() {
    let mut db = Db::in_memory().unwrap();
    // A database from before challenges: it has content, so it was never seeded again.
    import(
        &mut db,
        "app",
        &["Programming"],
        &[json!({ "type": "note", "title": "mine", "body": "b" })],
    );
    // The user's own challenge already uses one of the examples' keys.
    import(
        &mut db,
        "app",
        &["Mine"],
        &[challenge("atlas-sum-list", "easy")],
    );

    assert_eq!(add_all(&mut db).unwrap(), 30);
    assert_eq!(add_all(&mut db).unwrap(), 0);
    let list = db.challenges().unwrap();
    assert_eq!(list.len(), 31);
    assert_eq!(list.iter().filter(|c| c.shipped).count(), 30);
    assert!(
        list.iter()
            .any(|c| c.topic == "Mine" && c.title == "atlas-sum-list")
    );

    // Moved or renamed topics do not bring a second copy back.
    let tree = db.topics(NOW).unwrap();
    let programming = tree.iter().find(|t| t.name == "Programming").unwrap();
    assert_eq!((programming.notes, programming.challenges), (1, 30));
    let challenges = programming.children[0].id;
    db.rename_topic(challenges, "Practice").unwrap();
    db.move_topic(challenges, None).unwrap();
    assert_eq!(add_all(&mut db).unwrap(), 0);
    assert_eq!(db.topics(NOW).unwrap().len(), 3);
}

#[test]
fn a_note_is_not_a_challenge() {
    let mut db = Db::in_memory().unwrap();
    import(
        &mut db,
        "app",
        &["A"],
        &[json!({ "type": "note", "title": "t", "body": "b" })],
    );
    let topic = db.topics(NOW).unwrap()[0].id;
    let note = db.items(topic).unwrap()[0].id;
    assert!(db.challenges().unwrap().is_empty());
    assert!(db.challenge(note).is_err());
    assert!(db.record_attempt(note, 1, true, 1, NOW).is_err());
}

#[test]
fn listing_a_topic_sends_examples_and_no_hidden_value() {
    let mut db = Db::in_memory().unwrap();
    let mut item = challenge("c", "easy");
    item["tests"] = json!([
        { "args": [1], "expected": 1 },
        { "args": [{ "secret-key": ["secret-nested"] }], "expected": ["secret-output"], "hidden": true },
        { "args": [2], "expected": 2 }
    ]);
    import(&mut db, "app", &["A"], &[item]);
    let topic = db.topics(NOW).unwrap()[0].id;
    let listed = db.listed_items(topic).unwrap();
    assert_eq!(
        listed[0].content,
        json!({
            "type": "challenge",
            "title": "c",
            "prompt": "Return it.",
            "difficulty": "easy",
            "function": "same",
            "any_order": false,
            "examples": [
                { "args": ["1"], "expected": "1" },
                { "args": ["2"], "expected": "2" }
            ],
            "hidden": 1
        })
    );
    let sent = serde_json::to_string(&listed).unwrap();
    assert!(!sent.contains("secret"), "{sent}");
    // What is stored stays whole.
    let id = listed[0].id;
    assert_eq!(db.challenge_tests(id, 1).unwrap().tests.len(), 3);
}

#[test]
fn the_list_and_the_page_write_values_alike() {
    let mut db = Db::in_memory().unwrap();
    let values = [
        json!(2.0),
        json!(null),
        json!(""),
        json!([]),
        json!({}),
        json!("\u{1F600} \"a\"\nb"),
    ];
    let tests: Vec<_> = values
        .iter()
        .map(|v| json!({ "args": [v], "expected": v }))
        .collect();
    let mut item = challenge("c", "easy");
    item["tests"] = json!(tests);
    item["compare"] = json!("any_order");
    import(&mut db, "app", &["A"], &[item]);
    let topic = db.topics(NOW).unwrap()[0].id;
    let listed = &db.listed_items(topic).unwrap()[0];
    let view = serde_json::to_value(db.challenge(listed.id).unwrap()).unwrap();
    for field in ["function", "examples", "hidden", "any_order"] {
        assert_eq!(listed.content[field], view[field], "{field}");
    }
    assert_eq!(listed.content["any_order"], json!(true));
    assert_eq!(listed.content["examples"][0]["expected"], json!("2.0"));
    assert_eq!(listed.content["examples"][1]["expected"], json!("null"));
}

#[test]
fn listing_keeps_every_visible_test_up_to_the_limit() {
    let long = "x".repeat(1_900);
    let test = |hidden: bool| json!({ "args": [long], "expected": long, "hidden": hidden });
    let mut many_hidden: Vec<_> = (0..49).map(|_| test(true)).collect();
    many_hidden.push(test(false));
    for (tests, visible, hidden) in [
        (many_hidden, 1, 49),
        ((0..50).map(|_| test(false)).collect(), 50, 0),
    ] {
        let mut db = Db::in_memory().unwrap();
        let mut item = challenge("c", "easy");
        item["tests"] = json!(tests);
        import(&mut db, "app", &["A"], &[item]);
        let topic = db.topics(NOW).unwrap()[0].id;
        let content = &db.listed_items(topic).unwrap()[0].content;
        let examples = content["examples"].as_array().unwrap();
        assert_eq!(
            (examples.len(), &content["hidden"]),
            (visible, &json!(hidden))
        );
        assert_eq!(examples[0]["expected"], json!(format!("\"{long}\"")));
    }
}

#[test]
fn a_parent_topic_lists_examples_and_follows_a_new_revision() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["A"], &[challenge("top", "easy")]);
    import(
        &mut db,
        "app",
        &["A", "B", "C"],
        &[challenge("deep", "easy")],
    );
    let root = db.topics(NOW).unwrap()[0].id;
    let listed = db.listed_items(root).unwrap();
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .all(|i| i.content["examples"][0]["args"] == json!(["2.0"]))
    );

    // A visible test made hidden by a re-import leaves the list.
    let mut changed = challenge("deep", "easy");
    changed["tests"] = json!([
        { "args": [3], "expected": 3 },
        { "args": [2.0], "expected": 2.0, "hidden": true }
    ]);
    import(&mut db, "app", &["A", "B", "C"], &[changed]);
    let listed = db.listed_items(root).unwrap();
    let deep = listed
        .iter()
        .find(|i| i.content["title"] == "deep")
        .unwrap();
    assert_eq!(
        deep.content["examples"],
        json!([{ "args": ["3"], "expected": "3" }])
    );
    assert_eq!(deep.content["hidden"], json!(1));
}
