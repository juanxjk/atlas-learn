//! A removed item's id is never given to another one.

use std::path::{Path, PathBuf};

use atlas_core::{Db, ImportOptions};

const NOW: i64 = 1_800_000_000;

fn options() -> ImportOptions {
    ImportOptions {
        create_topics: true,
        update_existing: false,
    }
}

fn card(front: &str) -> String {
    format!(
        r#"{{"version":1,"topic":["T"],"items":[{{"type":"card","front":"{front}","back":"b"}}]}}"#
    )
}

fn ids(db: &Db) -> Vec<i64> {
    let topic = db.topics(NOW).unwrap()[0].id;
    db.items(topic).unwrap().iter().map(|i| i.id).collect()
}

fn undo_last(db: &mut Db) {
    let batch = db.agent_batches().unwrap()[0].id;
    db.undo_batch(batch).unwrap();
}

#[test]
fn a_removed_id_is_not_given_again_by_any_way_of_adding() {
    let mut db = Db::in_memory().unwrap();
    db.import(&card("one"), "mcp:t", options(), NOW).unwrap();
    let first = ids(&db)[0];
    undo_last(&mut db);
    assert!(ids(&db).is_empty());

    // The import.
    db.import(&card("two"), "mcp:t", options(), NOW).unwrap();
    let second = ids(&db)[0];
    assert!(second > first);
    undo_last(&mut db);

    // A note written in the app.
    let topic = db.topics(NOW).unwrap()[0].id;
    let note = db
        .create_note(topic, "n", "a ==word=={id=abcd1234}", Vec::new(), NOW)
        .unwrap();
    assert!(note > second);

    // A card made from a highlight, after the newest item was removed.
    db.import(&card("three"), "mcp:t", options(), NOW).unwrap();
    let third = *ids(&db).iter().max().unwrap();
    undo_last(&mut db);
    let cards: Vec<atlas_core::highlight_cards::HighlightCard> =
        serde_json::from_str(r#"[{"id":"abcd1234","front":"f","back":"b"}]"#).unwrap();
    db.create_highlight_cards(note, &cards, NOW).unwrap();
    assert!(*ids(&db).iter().max().unwrap() > third);
}

#[test]
fn a_refused_import_and_a_check_leave_no_mark() {
    let mut db = Db::in_memory().unwrap();
    db.import(&card("one"), "t", options(), NOW).unwrap();
    let payload = atlas_core::format::parse(&card("two")).unwrap();
    db.check_import(&payload).unwrap();
    assert!(
        db.import(&card("x"), "edit", options(), NOW).is_err(),
        "refused"
    );
    let before = ids(&db);
    db.import(&card("two"), "t", options(), NOW).unwrap();
    assert_eq!(ids(&db), vec![before[0], before[0] + 1]);
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_source_file_inserts_an_item_without_choosing_its_id() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut inserts = 0;
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap();
        for (at, _) in code.match_indices("INTO items") {
            inserts += 1;
            assert!(
                code[at..].starts_with("INTO items (id,"),
                "{} inserts an item without next_item_id",
                path.display()
            );
        }
    }
    assert!(inserts >= 3, "only {inserts} inserts were read");
}
