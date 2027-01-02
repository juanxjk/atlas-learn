use super::*;

fn note_json(key: Option<&str>, body: &str) -> String {
    let key = key.map_or(String::new(), |k| format!(r#""key":"{k}","#));
    format!(
        r#"{{"version":1,"topic":["T"],"items":[{{"type":"note",{key}"title":"Tea","body":{}}}]}}"#,
        serde_json::to_string(body).unwrap()
    )
}

fn options(update_existing: bool) -> ImportOptions {
    ImportOptions {
        create_topics: true,
        update_existing,
    }
}

/// Highlights the first note as the reader would, and returns its id.
fn highlight(db: &mut Db, body: &str) -> i64 {
    let (id, revision): (i64, i64) = db
        .conn
        .query_row(
            "SELECT id, revision FROM items WHERE kind = 'note' ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    db.update_note(id, revision, "Tea", body, Vec::new(), 2)
        .unwrap();
    id
}

fn body_of(db: &Db, id: i64) -> String {
    let content: String = db
        .conn
        .query_row("SELECT content FROM items WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap();
    serde_json::from_str::<serde_json::Value>(&content).unwrap()["body"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_stored_item_starts_with_its_type() {
    let item: Item =
        serde_json::from_str(r#"{"body":"b","title":"t","type":"note","tags":["x"],"key":"k"}"#)
            .unwrap();
    assert!(
        serde_json::to_string(&item)
            .unwrap()
            .starts_with(r#"{"type":"note","#)
    );
}

#[test]
fn an_imported_or_created_note_keeps_each_id_once_and_imports_again_unchanged() {
    let mut db = Db::in_memory().unwrap();
    let body = "==cup=={id=aaaa} and ==cup=={green id=aaaa} ==tea=={id=aaaa}";
    let deduped = "==cup=={id=aaaa} and ==cup=={green} ==tea==";
    let report = db
        .import(&note_json(Some("tea"), body), "t", options(false), 1)
        .unwrap();
    assert_eq!(report.added, 1);
    let id: i64 = db
        .conn
        .query_row("SELECT id FROM items WHERE key = 'tea'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(body_of(&db, id), deduped);
    // The same payload again is the same note, in the preview and in the import.
    let payload = format::parse(&note_json(Some("tea"), body)).unwrap();
    let preview = db.preview_import(&payload, options(false)).unwrap();
    assert_eq!(preview.would_leave_unchanged, 1);
    let again = db
        .import(&note_json(Some("tea"), body), "t", options(false), 2)
        .unwrap();
    assert_eq!((again.unchanged, again.updated), (1, 0));
    // An update with a repeat is stored without it too.
    db.import(
        &note_json(Some("tea"), "==x=={id=bbbb} ==y=={id=bbbb}"),
        "t",
        options(true),
        3,
    )
    .unwrap();
    assert_eq!(body_of(&db, id), "==x=={id=bbbb} ==y==");
    // A note made in the app as well.
    let topic: i64 = db
        .conn
        .query_row("SELECT id FROM topics", [], |r| r.get(0))
        .unwrap();
    let made = db.create_note(topic, "N", body, Vec::new(), 4).unwrap();
    assert_eq!(body_of(&db, made), deduped);
}

#[test]
fn saving_the_same_text_with_a_repeat_again_makes_no_revision() {
    let mut db = Db::in_memory().unwrap();
    db.import(&note_json(Some("tea"), "x"), "t", options(false), 1)
        .unwrap();
    let body = "==a=={id=aaaa} ==a=={id=aaaa}";
    let id = highlight(&mut db, body);
    let revision: i64 = db
        .conn
        .query_row("SELECT revision FROM items WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        db.update_note(id, revision, "Tea", body, Vec::new(), 3)
            .unwrap(),
        revision
    );
    assert_eq!(body_of(&db, id), "==a=={id=aaaa} ==a==");
}

#[test]
fn importing_many_hostile_notes_with_repeated_ids_is_bounded() {
    // Every id is repeated, so each body is parsed inside the write transaction.
    let mut body = "- ".repeat(100) + "a\n";
    while body.len() < 19_900 {
        body.push_str("x\n");
    }
    body.push_str("\n==a=={id=aaaa} ==b=={id=aaaa}");
    let items: Vec<_> = (0..20)
            .map(|i| serde_json::json!({"type": "note", "key": format!("n{i}"), "title": format!("{i}"), "body": body}))
            .collect();
    let payload = serde_json::json!({"version": 1, "topic": ["T"], "items": items}).to_string();
    let mut db = Db::in_memory().unwrap();
    let start = std::time::Instant::now();
    let report = db.import(&payload, "t", options(false), 1).unwrap();
    assert_eq!(report.added, 20);
    assert!(start.elapsed().as_secs_f64() < 20.0, "slow import");
}

#[test]
fn importing_a_note_again_keeps_its_highlights() {
    let mut db = Db::in_memory().unwrap();
    db.import(
        &note_json(Some("tea"), "A cup of tea."),
        "t",
        options(false),
        1,
    )
    .unwrap();
    let marked = "A ==cup=={blue id=m7g2abcd} of tea.";
    let id = highlight(&mut db, marked);
    // The agent sends the note it wrote, without the highlights.
    let again = note_json(Some("tea"), "A cup of tea.");
    let preview = db
        .preview_import(&format::parse(&again).unwrap(), options(false))
        .unwrap();
    assert_eq!(
        (preview.would_leave_unchanged, preview.problems.len()),
        (1, 0)
    );
    for update in [false, true] {
        let report = db.import(&again, "t", options(update), 3).unwrap();
        assert_eq!((report.unchanged, report.updated), (1, 0));
        assert_eq!(body_of(&db, id), marked);
    }
    // A note that arrives with highlights of its own is a change: an agent can fix or remove a
    // highlight it wrote (and it needs update_existing like any other change).
    let theirs = note_json(Some("tea"), "A cup ==of tea==.");
    assert!(matches!(
        db.import(&theirs, "t", options(false), 4),
        Err(Error::ExistingKeys(_))
    ));
    let report = db.import(&theirs, "t", options(true), 4).unwrap();
    assert_eq!((report.updated, report.unchanged), (1, 0));
    assert_eq!(body_of(&db, id), "A cup ==of tea==.");
}

#[test]
fn importing_a_changed_note_replaces_it_as_before() {
    let mut db = Db::in_memory().unwrap();
    db.import(
        &note_json(Some("tea"), "A cup of tea."),
        "t",
        options(false),
        1,
    )
    .unwrap();
    let id = highlight(&mut db, "A ==cup== of tea.");
    let changed = note_json(Some("tea"), "A cup of coffee.");
    assert!(matches!(
        db.import(&changed, "t", options(false), 3),
        Err(Error::ExistingKeys(_))
    ));
    let report = db.import(&changed, "t", options(true), 3).unwrap();
    assert_eq!(report.updated, 1);
    assert_eq!(body_of(&db, id), "A cup of coffee.");
}

#[test]
fn a_highlighted_note_is_counted_as_a_repeat() {
    let mut db = Db::in_memory().unwrap();
    db.import(&note_json(None, "A cup of tea."), "t", options(false), 1)
        .unwrap();
    highlight(&mut db, "A ==cup=={pink} of tea.");
    let report = db
        .import(&note_json(None, "A cup of tea."), "t", options(false), 3)
        .unwrap();
    assert_eq!((report.added, report.duplicates), (1, 1));
    let report = db
        .import(&note_json(None, "A mug of tea."), "t", options(false), 4)
        .unwrap();
    assert_eq!((report.added, report.duplicates), (1, 0));
}

#[test]
fn only_notes_ignore_highlight_marks() {
    let card = |front: &str| {
        format!(
            r#"{{"type":"card","front":{},"back":"b"}}"#,
            serde_json::to_string(front).unwrap()
        )
    };
    assert!(!same_content(&card("a ==b=="), &card("a b")).unwrap());
    let note = |body: &str| {
        format!(
            r#"{{"type":"note","tags":[],"title":"t","body":{}}}"#,
            serde_json::to_string(body).unwrap()
        )
    };
    assert!(same_content(&note("a ==b=={blue}"), &note("a b")).unwrap());
    assert!(!same_content(&note("a ==b=="), &note("a c")).unwrap());
    // Equals signs that are not a highlight are text.
    assert!(!same_content(&note("x == y"), &note("x  y")).unwrap());
}
