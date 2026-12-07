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
fn a_new_database_has_the_shipped_challenges_with_nothing_solved() {
    let mut db = Db::in_memory().unwrap();
    db.seed_if_empty(NOW).unwrap();
    let list = db.challenges().unwrap();
    assert_eq!(list.len(), 31);
    assert!(list.iter().all(|c| c.shipped && !c.solved));
    assert_eq!(db.add_example_challenges(NOW).unwrap(), 0);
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

    assert_eq!(db.add_example_challenges(NOW).unwrap(), 30);
    assert_eq!(db.add_example_challenges(NOW).unwrap(), 0);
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
    assert_eq!(db.add_example_challenges(NOW).unwrap(), 0);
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
fn listing_a_topic_sends_no_tests() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["A"], &[challenge("c", "easy")]);
    let topic = db.topics(NOW).unwrap()[0].id;
    let listed = db.listed_items(topic).unwrap();
    assert_eq!(
        listed[0].content,
        json!({ "type": "challenge", "title": "c", "prompt": "Return it.", "difficulty": "easy" })
    );
    // What is stored stays whole.
    let id = listed[0].id;
    assert_eq!(db.challenge_tests(id, 1).unwrap().tests.len(), 2);
}
