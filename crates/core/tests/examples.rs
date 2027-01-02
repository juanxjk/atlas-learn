//! Choosing among the shipped example challenges.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use atlas_core::seed::ExampleChallenge;
use atlas_core::{Db, Error, ImportOptions};
use rusqlite::Connection;
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000;
const CREATE: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

fn examples(db: &Db) -> Vec<ExampleChallenge> {
    db.example_challenges().unwrap()
}

fn keys() -> Vec<String> {
    examples(&Db::in_memory().unwrap())
        .into_iter()
        .map(|c| c.key)
        .collect()
}

fn add(db: &mut Db, keys: &[&str]) -> atlas_core::Result<usize> {
    let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    db.add_example_challenges(&keys, NOW)
}

fn import(db: &mut Db, source: &str, topic: &[&str], item: Value) {
    let json = json!({ "version": 1, "topic": topic, "items": [item] }).to_string();
    db.import(&json, source, CREATE, NOW).unwrap();
}

fn note(key: &str) -> Value {
    json!({ "type": "note", "key": key, "title": "mine", "body": "b" })
}

/// Every topic as its path, in the order of the tree.
fn paths(db: &Db) -> Vec<String> {
    fn walk(topics: &[atlas_core::study::Topic], parent: &str, into: &mut Vec<String>) {
        for topic in topics {
            let path = format!("{parent}{}", topic.name);
            into.push(path.clone());
            walk(&topic.children, &format!("{path} > "), into);
        }
    }
    let mut all = Vec::new();
    walk(&db.topics(NOW).unwrap(), "", &mut all);
    all
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-examples-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn count(file: &Path, table: &str) -> i64 {
    Connection::open(file)
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn lists_every_shipped_challenge_without_what_solves_it() {
    let new = Db::in_memory().unwrap();
    // A library with content of its own and none of the shipped challenges.
    let mut old = Db::in_memory().unwrap();
    import(&mut old, "app", &["Programming"], note("mine"));
    for db in [&new, &old] {
        let list = examples(db);
        assert_eq!(list.len(), 31);
        assert!(list.iter().all(|c| !c.added && !c.title.is_empty()));
        assert!(
            list.iter()
                .all(|c| c.topic.starts_with("Programming > Challenges > "))
        );
        for row in serde_json::to_value(&list).unwrap().as_array().unwrap() {
            let mut fields: Vec<&String> = row.as_object().unwrap().keys().collect();
            fields.sort();
            assert_eq!(
                fields,
                ["added", "difficulty", "key", "tags", "title", "topic"]
            );
        }
    }
    assert_eq!(
        keys().iter().collect::<HashSet<_>>().len(),
        31,
        "unique keys"
    );
}

#[test]
fn adds_only_the_chosen_ones_once() {
    let mut db = Db::in_memory().unwrap();
    let first = examples(&db).remove(0);
    assert_eq!(add(&mut db, &[&first.key]).unwrap(), 1);
    let list = db.challenges().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].shipped);
    assert_eq!(
        (&list[0].title, &list[0].topic),
        (&first.title, &first.topic)
    );
    assert_eq!(
        paths(&db).join(" | ").matches(" > ").count(),
        3,
        "only its own path"
    );
    assert_eq!(paths(&db).len(), 3);
    for row in examples(&db) {
        assert_eq!(row.added, row.key == first.key, "{}", row.key);
    }

    let all = keys();
    assert_eq!(db.add_example_challenges(&all, NOW).unwrap(), 30);
    assert_eq!(db.add_example_challenges(&all, NOW).unwrap(), 0);
    assert_eq!(db.challenges().unwrap().len(), 31);
    assert!(examples(&db).iter().all(|c| c.added));
}

#[test]
fn counts_a_repeated_key_once_and_caps_the_list_as_sent() {
    let mut db = Db::in_memory().unwrap();
    let key = keys().remove(0);
    assert!(matches!(
        db.add_example_challenges(&vec![key.clone(); 32], NOW),
        Err(Error::Rejected(_))
    ));
    assert!(db.is_empty().unwrap());
    assert_eq!(db.add_example_challenges(&vec![key; 31], NOW).unwrap(), 1);
}

#[test]
fn refuses_the_whole_request_for_a_key_that_is_not_a_shipped_challenge() {
    let dir = scratch("unknown");
    let file = dir.join("a.db");
    let mut db = Db::open(&file).unwrap();
    assert_eq!(add(&mut db, &[]).unwrap(), 0);

    let good = keys().remove(0);
    let upper = good.to_uppercase();
    let spaced = format!(" {good}");
    let trailing = format!("{good} ");
    let nul = format!("{good}\0");
    // The last but one is a note's key in a seed.
    for bad in [
        "invented",
        "welcome-code",
        "",
        &upper,
        &spaced,
        &trailing,
        &nul,
    ] {
        let error = add(&mut db, &[&good, bad]).unwrap_err();
        assert!(matches!(error, Error::Rejected(_)), "{bad:?}: {error:?}");
        if !bad.is_empty() {
            assert!(!error.to_string().contains(bad), "{bad:?}: {error}");
        }
    }
    assert!(db.is_empty().unwrap());
    assert_eq!(
        (count(&file, "items"), count(&file, "import_batches")),
        (0, 0)
    );
    // Windows cannot remove an open file.
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_key_any_item_holds_counts_as_in_the_library() {
    let mut db = Db::in_memory().unwrap();
    let all = keys();
    import(&mut db, "app", &["Notes"], note(&all[0]));
    let theirs = json!({
        "type": "challenge", "key": all[1], "title": "theirs", "difficulty": "easy",
        "prompt": "p", "function": "same", "starter": { "lua": "function same(x) end" },
        "tests": [{ "args": [1], "expected": 1 }]
    });
    import(&mut db, "github", &["Theirs"], theirs);
    let before = db.items(db.topics(NOW).unwrap()[0].id).unwrap();
    let before = serde_json::to_value(&before).unwrap();

    let list = examples(&db);
    assert!(list[0].added && list[1].added && !list[2].added);
    assert_eq!(add(&mut db, &[&all[0], &all[1]]).unwrap(), 0);
    let notes = db.topics(NOW).unwrap()[0].id;
    assert_eq!(
        serde_json::to_value(db.items(notes).unwrap()).unwrap(),
        before
    );
    assert!(!db.challenges().unwrap()[0].shipped, "stays imported");
    assert_eq!(paths(&db), ["Notes", "Theirs"]);
}

#[test]
fn reuses_topics_and_never_copies_after_they_move() {
    let mut db = Db::in_memory().unwrap();
    import(&mut db, "app", &["PROGRAMMING", "challenges"], note("mine"));
    let list = examples(&db);
    let group = |n: usize| -> Vec<String> {
        list.iter()
            .filter(|c| c.topic == list[n].topic)
            .map(|c| c.key.clone())
            .collect()
    };
    let arrays = group(0);
    add(&mut db, &[&arrays[0]]).unwrap();
    assert_eq!(paths(&db).len(), 3, "the topics of another case are used");

    // Renamed and moved: the seed path is made again, and no key comes back.
    let programming = &db.topics(NOW).unwrap()[0];
    let challenges = programming.children[0].id;
    db.rename_topic(challenges, "Practice").unwrap();
    db.move_topic(challenges, None).unwrap();
    assert_eq!(add(&mut db, &[&arrays[0]]).unwrap(), 0);
    assert_eq!(add(&mut db, &[&arrays[1]]).unwrap(), 1);
    assert!(
        paths(&db).contains(
            &list[0]
                .topic
                .replace("Programming > Challenges", "PROGRAMMING > Challenges")
        )
    );

    // Merged topics keep what they hold.
    let tree = db.topics(NOW).unwrap();
    let practice = tree.iter().find(|t| t.name == "Practice").unwrap();
    let programming = tree.iter().find(|t| t.name == "PROGRAMMING").unwrap();
    db.merge_topic(practice.id, programming.children[0].id, NOW)
        .unwrap();
    assert_eq!(
        add(&mut db, &[&arrays[0], &arrays[1], &arrays[2]]).unwrap(),
        1
    );
    let titles: Vec<String> = db
        .challenges()
        .unwrap()
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
}

#[test]
fn a_failure_part_way_keeps_whole_topics_and_a_retry_completes_them() {
    let dir = scratch("retry");
    let file = dir.join("a.db");
    let mut db = Db::open(&file).unwrap();
    let list = examples(&db);
    let first = list[0].topic.clone();
    let second = list.iter().find(|c| c.topic != first).unwrap();
    let first_count = list.iter().filter(|c| c.topic == first).count();
    let other = Connection::open(&file).unwrap();
    other
        .execute_batch(&format!(
            "CREATE TRIGGER boom BEFORE INSERT ON items WHEN NEW.key = '{}'
             BEGIN SELECT RAISE(ABORT, 'boom'); END",
            second.key
        ))
        .unwrap();
    assert!(matches!(
        db.add_example_challenges(&keys(), NOW),
        Err(Error::Sql(_))
    ));
    assert_eq!(db.challenges().unwrap().len(), first_count);

    other.execute_batch("DROP TRIGGER boom").unwrap();
    assert_eq!(
        db.add_example_challenges(&keys(), NOW).unwrap(),
        31 - first_count
    );
    assert_eq!(count(&file, "items"), 31);
    // Windows cannot remove an open file.
    drop(db);
    drop(other);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn two_connections_adding_the_same_key_leave_one_item() {
    let dir = scratch("two");
    let file = dir.join("a.db");
    let key = keys().remove(0);
    let connections = [Db::open(&file).unwrap(), Db::open_shared(&file).unwrap()];
    let barrier = std::sync::Barrier::new(2);
    let added: usize = std::thread::scope(|scope| {
        let threads = connections.map(|mut db| {
            let (barrier, key) = (&barrier, key.clone());
            scope.spawn(move || {
                barrier.wait();
                db.add_example_challenges(&[key], NOW).unwrap()
            })
        });
        threads.map(|t| t.join().unwrap()).into_iter().sum()
    });
    assert_eq!(added, 1);
    assert_eq!(count(&file, "items"), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_held_write_lock_is_a_database_error_and_adds_nothing() {
    let dir = scratch("locked");
    let file = dir.join("a.db");
    let mut db = Db::open(&file).unwrap();
    let other = Connection::open(&file).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(
        db.add_example_challenges(&keys(), NOW),
        Err(Error::Sql(_))
    ));
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(count(&file, "items"), 0);
    // Windows cannot remove an open file.
    drop(db);
    drop(other);
    std::fs::remove_dir_all(dir).unwrap();
}
