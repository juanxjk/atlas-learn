use super::*;

fn scratch(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("atlas-version-{label}-{:x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("profile.db")
}

fn version(db: &Db) -> i64 {
    db.schema_version().unwrap()
}

#[test]
fn a_new_database_gets_the_current_schema_and_no_snapshot() {
    let path = scratch("fresh");
    let db = Db::open(&path).unwrap();
    assert_eq!(version(&db), SCHEMA_VERSION);
    assert!(!path.parent().unwrap().join("backups").exists());
    drop(db);
    assert_eq!(version(&Db::open_shared(&path).unwrap()), SCHEMA_VERSION);
    // Windows cannot remove an open file.
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_shared_open_never_creates_or_sets_up_a_file() {
    let path = scratch("shared");
    assert!(Db::open_shared(&path).is_err());
    assert!(!path.exists());
    std::fs::write(&path, b"").unwrap();
    let error = Db::open_shared(&path).err().unwrap().to_string();
    assert!(error.contains("restore a backup"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), b"");
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_shared_open_refuses_a_layout_the_app_does_not_write() {
    for extra in [
        "CREATE TRIGGER t AFTER INSERT ON items BEGIN DELETE FROM topics; END",
        "CREATE TABLE extra (x)",
    ] {
        let path = scratch("foreign-layout");
        drop(Db::open(&path).unwrap());
        Connection::open(&path)
            .unwrap()
            .execute_batch(extra)
            .unwrap();
        let error = Db::open_shared(&path).err().unwrap().to_string();
        assert!(error.contains("not laid out"), "{extra}: {error}");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}

#[test]
fn a_shared_open_takes_what_the_app_wrote_and_is_still_writing() {
    let path = scratch("app-layout");
    let mut db = Db::open(&path).unwrap();
    assert!(db.seed_if_empty(1).unwrap());
    // The first row in the Trash makes SQLite fill a table of its own.
    let topic = db.topics(1).unwrap()[0].id;
    db.trash_topic(topic, 2).unwrap();
    db.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
    db.conn.execute("DELETE FROM learned", []).unwrap();
    assert!(Db::open_shared(&path).is_ok());
    db.conn.execute_batch("COMMIT").unwrap();
    // A copy as a backup, a restore and a move make it.
    let copy = path.with_file_name("copy.db");
    db.conn
        .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
        .unwrap();
    assert!(Db::open_shared(&copy).is_ok());
    drop(db);
    assert!(Db::open_shared(&path).is_ok());
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn preview_matches_a_real_import_and_writes_nothing() {
    let mut db = Db::in_memory().unwrap();
    let first = r#"{"version":1,"topic":["T"],"items":[
            {"type":"card","key":"a","front":"f","back":"b"},
            {"type":"card","key":"b","front":"f2","back":"b"}]}"#;
    let create = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    let payload = format::parse(first).unwrap();
    let before = db.preview_import(&payload, create).unwrap();
    assert!(!before.topic_exists && before.problems.is_empty());
    assert_eq!(before.would_add, 2);
    let none = db
        .preview_import(&payload, ImportOptions::default())
        .unwrap();
    assert!(none.problems[0].contains("does not exist"));
    assert_eq!(
        db.topic_paths(16).unwrap().topics.len(),
        0,
        "nothing was written"
    );
    db.import(first, "t", create, 1).unwrap();

    let second = format::parse(
        r#"{"version":1,"topic":["t"],"items":[
            {"type":"card","key":"a","front":"f","back":"b"},
            {"type":"card","key":"b","front":"changed","back":"b"},
            {"type":"card","key":"c","front":"new","back":"b"}]}"#,
    )
    .unwrap();
    let blocked = db
        .preview_import(&second, ImportOptions::default())
        .unwrap();
    assert!(blocked.topic_exists);
    assert_eq!((blocked.would_leave_unchanged, blocked.would_add), (1, 1));
    assert_eq!(blocked.problems.len(), 1, "{:?}", blocked.problems);
    assert!(
        db.import_payload(&second, "t", ImportOptions::default(), 2)
            .is_err()
    );
    let updating = ImportOptions {
        create_topics: false,
        update_existing: true,
    };
    let preview = db.preview_import(&second, updating).unwrap();
    assert_eq!((preview.would_update, preview.problems.len()), (1, 0));
    let kind = format::parse(
        r#"{"version":1,"topic":["T"],"items":[{"type":"note","key":"a","title":"x","body":"y"}]}"#,
    )
    .unwrap();
    let preview = db.preview_import(&kind, updating).unwrap();
    assert_eq!(preview.problems.len(), 1, "a kind change is never allowed");
}

#[test]
fn an_agent_may_not_import_code_or_drawings() {
    let note = format::parse(
        r#"{"version":1,"topic":["T"],"items":[{"type":"note","title":"t","body":"b"}]}"#,
    )
    .unwrap();
    assert!(check_agent_kinds(&note).is_ok());
    let mixed = format::parse(
        r#"{"version":1,"topic":["T"],"items":[
              {"type":"challenge","key":"sum","title":"Sum","difficulty":"easy","prompt":"Add.",
               "function":"sum_list","starter":{"lua":"function sum_list(n)\nend\n"},
               "tests":[{"args":[[1,2]],"expected":3}]},
              {"type":"code","title":"c","files":[{"name":"a.lua","content":"print(1)"}]},
              {"type":"drawing","title":"d","scene":"{\"elements\":[]}"}]}"#,
    )
    .unwrap();
    let error = check_agent_kinds(&mixed).unwrap_err();
    assert!(
        matches!(&error, Error::Invalid(l) if l.len() == 2
                && l[0].starts_with("items[1]") && l[1].starts_with("items[2]")),
        "{error:?}"
    );
}

#[test]
fn an_import_refuses_a_profile_that_changed_after_it_was_opened() {
    let path = scratch("changed");
    drop(Db::open(&path).unwrap());
    let mut shared = Db::open_shared(&path).unwrap();
    let payload = format::parse(
        r#"{"version":1,"topic":["T"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
    )
    .unwrap();
    let create = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    let other = Connection::open(&path).unwrap();
    other
        .pragma_update(None, "application_id", MOVED_MARK)
        .unwrap();
    let error = shared
        .import_payload(&payload, "t", create, 1)
        .unwrap_err()
        .to_string();
    assert!(error.contains("changed while it was open"), "{error}");
    other.pragma_update(None, "application_id", 0).unwrap();
    other
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(shared.import_payload(&payload, "t", create, 1).is_err());
    other
        .pragma_update(None, "user_version", SCHEMA_VERSION)
        .unwrap();
    assert!(shared.import_payload(&payload, "t", create, 1).is_ok());
    assert!(shared.check_integrity().is_ok());
}

#[test]
fn data_version_changes_for_outside_writes_only() {
    let path = scratch("data-version");
    let mut ours = Db::open(&path).unwrap();
    let mut other = Db::open_shared(&path).unwrap();
    let seen = ours.data_version().unwrap();
    let create = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    ours.import(
        r#"{"version":1,"topic":["A"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
        "t",
        create,
        1,
    )
    .unwrap();
    assert_eq!(
        ours.data_version().unwrap(),
        seen,
        "its own write is not news"
    );
    other
        .import(
            r#"{"version":1,"topic":["B"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
            "t",
            create,
            1,
        )
        .unwrap();
    assert_ne!(ours.data_version().unwrap(), seen);
}
