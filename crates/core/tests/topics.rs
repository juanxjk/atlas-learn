use atlas_core::study::{Prompt, Topic};
use atlas_core::{Db, Error, ImportOptions};

const NOW: i64 = 1_800_000_000;

fn find<'a>(topics: &'a [Topic], name: &str) -> Option<&'a Topic> {
    topics.iter().find_map(|t| {
        if t.name == name {
            Some(t)
        } else {
            find(&t.children, name)
        }
    })
}

#[test]
fn creates_and_renames() {
    let mut db = Db::in_memory().unwrap();
    let math = db.create_topic(None, " Math ").unwrap();
    let algebra = db.create_topic(Some(math), "Algebra").unwrap();
    assert!(
        db.create_topic(None, "math").is_err(),
        "same name, ignoring case"
    );
    assert!(matches!(
        db.create_topic(None, "  "),
        Err(Error::Invalid(_))
    ));
    assert!(db.create_topic(Some(999), "x").is_err());

    db.rename_topic(math, "MATH").unwrap();
    db.create_topic(Some(math), "Geometry").unwrap();
    assert!(db.rename_topic(algebra, "geometry").is_err());
    assert!(find(&db.topics(NOW).unwrap(), "MATH").is_some());

    let mut parent = math;
    for level in 2..=16 {
        parent = db
            .create_topic(Some(parent), &format!("level {level}"))
            .unwrap();
    }
    assert!(db.create_topic(Some(parent), "too deep").is_err());
}

#[test]
fn moves_with_content_and_history() {
    let mut db = Db::in_memory().unwrap();
    db.seed_if_empty(NOW).unwrap();
    let tree = db.topics(NOW).unwrap();
    let id = |name: &str| find(&tree, name).unwrap().id;
    let (math, calculus, programming) = (id("Math"), id("Calculus"), id("Programming"));
    let card = db
        .items(calculus)
        .unwrap()
        .iter()
        .find(|i| matches!(i.content, atlas_core::format::Item::Card { .. }))
        .unwrap()
        .id;
    db.answer_card(card, true, 1, NOW).unwrap();
    let before = db.items(calculus).unwrap().len();

    assert!(
        db.move_topic(math, Some(calculus)).is_err(),
        "into its own subtree"
    );
    assert!(db.move_topic(math, Some(math)).is_err());
    db.move_topic(calculus, Some(programming)).unwrap();
    assert_eq!(db.items(calculus).unwrap().len(), before);
    let moved = db.topics(NOW).unwrap();
    assert!(
        find(
            &find(&moved, "Programming").unwrap().children,
            "Differentials"
        )
        .is_some()
    );
    // The answered card keeps its schedule: it is not served again today.
    let served = db.drill(calculus, NOW).unwrap();
    assert!(
        !served
            .iter()
            .any(|p| matches!(p, Prompt::Card { id, .. } if *id == card))
    );

    db.move_topic(calculus, None).unwrap();
    db.create_topic(Some(math), "calculus").unwrap();
    assert!(db.move_topic(calculus, Some(math)).is_err(), "name taken");
}

#[test]
fn merges_without_losing_anything() {
    let mut db = Db::in_memory().unwrap();
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    let load = |db: &mut Db, path: &str, front: &str| {
        let json = format!(
            r#"{{"version":1,"topic":{path},"items":[{{"type":"card","key":"k","front":"{front}","back":"b"}}]}}"#
        );
        db.import(&json, "t", options, NOW).unwrap();
    };
    load(&mut db, r#"["A"]"#, "a");
    load(&mut db, r#"["A","Shared"]"#, "a shared");
    load(&mut db, r#"["B"]"#, "b");
    load(&mut db, r#"["B","shared"]"#, "b shared");
    load(&mut db, r#"["B","Only B"]"#, "only b");
    let tree = db.topics(NOW).unwrap();
    let (a, b) = (find(&tree, "A").unwrap().id, find(&tree, "B").unwrap().id);
    let inner = find(&tree, "Only B").unwrap().id;
    assert!(
        db.merge_topic(b, inner, NOW).is_err(),
        "into its own subtopic"
    );

    let report = db.merge_topic(b, a, NOW).unwrap();
    assert_eq!(report.items_moved, 2);
    assert_eq!(report.renamed_keys, ["k -> k-2", "k -> k-2"]);
    let tree = db.topics(NOW).unwrap();
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].children.len(), 2);
    assert_eq!(db.items(a).unwrap().len(), 5);
}

#[test]
fn deletes_only_by_moving_content() {
    let mut db = Db::in_memory().unwrap();
    let top = db.create_topic(None, "Top").unwrap();
    // A subtopic with the same name as its parent must survive the parent's removal.
    let outer = db.create_topic(Some(top), "Same").unwrap();
    let inner = db.create_topic(Some(outer), "Same").unwrap();
    db.create_note(inner, "n", "b", vec![], NOW).unwrap();
    db.create_note(outer, "m", "b", vec![], NOW).unwrap();
    assert!(db.delete_topic(outer, None, NOW).is_err(), "has content");

    db.delete_topic(outer, Some(top), NOW).unwrap();
    assert_eq!(db.items(top).unwrap().len(), 2);
    assert_eq!(db.topics(NOW).unwrap()[0].children[0].id, inner);

    let empty = db.create_topic(None, "Empty").unwrap();
    db.delete_topic(empty, None, NOW).unwrap();
    assert_eq!(db.topics(NOW).unwrap().len(), 1);
}

#[test]
fn reorders_among_siblings() {
    use atlas_core::topics::Direction;
    let mut db = Db::in_memory().unwrap();
    let root = db.create_topic(None, "Root").unwrap();
    let names = ["Charlie", "Alpha", "Bravo"];
    let ids: Vec<i64> = names
        .iter()
        .map(|n| db.create_topic(Some(root), n).unwrap())
        .collect();
    let order = |db: &Db| -> Vec<String> {
        find(&db.topics(NOW).unwrap(), "Root")
            .unwrap()
            .children
            .iter()
            .map(|t| t.name.clone())
            .collect()
    };
    // New topics go last, not alphabetical.
    assert_eq!(order(&db), ["Charlie", "Alpha", "Bravo"]);
    db.reorder_topic(ids[2], Direction::Up).unwrap();
    assert_eq!(order(&db), ["Charlie", "Bravo", "Alpha"]);
    db.reorder_topic(ids[0], Direction::Up).unwrap();
    db.reorder_topic(ids[1], Direction::Down).unwrap();
    assert_eq!(
        order(&db),
        ["Charlie", "Bravo", "Alpha"],
        "ends do not move"
    );
    // A moved topic goes last in its new parent.
    let other = db.create_topic(None, "Other").unwrap();
    db.create_topic(Some(other), "First").unwrap();
    db.move_topic(ids[1], Some(other)).unwrap();
    let tree = db.topics(NOW).unwrap();
    let kids: Vec<_> = find(&tree, "Other")
        .unwrap()
        .children
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(kids, ["First", "Alpha"]);
    assert!(db.reorder_topic(999, Direction::Up).is_err());
}

#[test]
fn merged_subtopics_go_after_the_targets_own() {
    let mut db = Db::in_memory().unwrap();
    let target = db.create_topic(None, "Target").unwrap();
    let source = db.create_topic(None, "Source").unwrap();
    for n in ["C", "B", "A"] {
        db.create_topic(Some(target), n).unwrap();
    }
    for n in ["Y", "X"] {
        db.create_topic(Some(source), n).unwrap();
    }
    db.merge_topic(source, target, NOW).unwrap();
    let tree = db.topics(NOW).unwrap();
    let kids: Vec<_> = find(&tree, "Target")
        .unwrap()
        .children
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(kids, ["C", "B", "A", "Y", "X"]);
}

#[test]
fn a_merge_refuses_a_damaged_item_and_changes_nothing() {
    let dir = std::env::temp_dir().join(format!("atlas-merge-{:x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("atlas.db");
    let mut db = Db::open(&path).unwrap();
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    for topic in ["A", "B"] {
        let json = format!(
            r#"{{"version":1,"topic":["{topic}"],"items":[{{"type":"card","key":"k","front":"{topic}","back":"b"}}]}}"#
        );
        db.import(&json, "t", options, NOW).unwrap();
    }
    let tree = db.topics(NOW).unwrap();
    let (a, b) = (find(&tree, "A").unwrap().id, find(&tree, "B").unwrap().id);
    let raw = rusqlite::Connection::open(&path).unwrap();
    let state = || -> (i64, i64) {
        raw.query_row(
            "SELECT (SELECT count(*) FROM topics), (SELECT count(*) FROM item_revisions)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    };
    for damaged in ["[]", "\"text\"", "3"] {
        raw.execute(
            "UPDATE items SET content = ?1 WHERE topic_id = ?2",
            rusqlite::params![damaged, b],
        )
        .unwrap();
        assert!(matches!(
            db.merge_topic(b, a, NOW),
            Err(Error::Rejected(m)) if m.contains("damaged")
        ));
        assert_eq!(state(), (2, 2), "{damaged}");
    }
    drop((raw, db));
    std::fs::remove_dir_all(dir).unwrap();
}
