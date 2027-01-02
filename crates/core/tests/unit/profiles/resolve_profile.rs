use super::*;

fn store(label: &str) -> (Profiles, PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("atlas-resolve-{label}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    (Profiles::new(dir.join("dev.db")).unwrap(), dir)
}

#[test]
fn a_missing_or_unprepared_app_database_is_refused_and_not_created() {
    let (store, dir) = store("missing");
    assert!(store.resolve_shared(None).is_err());
    assert!(!store.app_path.exists());
    // An app database the app has not finished setting up.
    drop(AppDb::open(&store.app_path).unwrap());
    let error = store.resolve_shared(None).unwrap_err().to_string();
    assert!(
        error.contains("Open Atlas Learn once") || error.contains("open Atlas Learn once"),
        "{error}"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn it_finds_the_default_and_other_profiles_without_writing() {
    let (store, dir) = store("find");
    let session = Session::start(Profiles::new(dir.join("dev.db")).unwrap(), 100).unwrap();
    let other = session.create("Other").unwrap();
    drop(session);
    let before = fs::read(&store.app_path).unwrap();

    let default = store.resolve_shared(None).unwrap();
    assert_eq!(default.id, DEFAULT_ID);
    assert!(default.db.is_file());
    let found = store.resolve_shared(Some(&other)).unwrap();
    assert_eq!(found.name, "Other");
    assert!(store.resolve_shared(Some("0000000000000000")).is_err());
    assert_eq!(fs::read(&store.app_path).unwrap(), before);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_linked_database_is_not_served() {
    let (store, dir) = store("link");
    let session = Session::start(Profiles::new(dir.join("dev.db")).unwrap(), 100).unwrap();
    let other = session.create("Other").unwrap();
    drop(session);
    let db = profile_folder::db_path(&store.root.join(&other));
    let real = dir.join("elsewhere.db");
    fs::rename(&db, &real).unwrap();
    std::os::unix::fs::symlink(&real, &db).unwrap();
    assert!(store.resolve_shared(Some(&other)).is_err());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unsafe_stored_folder_or_a_foreign_manifest_is_refused() {
    let (store, dir) = store("unsafe");
    let session = Session::start(Profiles::new(dir.join("dev.db")).unwrap(), 100).unwrap();
    let other = session.create("Other").unwrap();
    drop(session);
    let conn = Connection::open(&store.app_path).unwrap();
    conn.execute(
        "UPDATE profile SET folder = 'relative/path' WHERE id = ?1",
        [&other],
    )
    .unwrap();
    drop(conn);
    assert!(store.resolve_shared(Some(&other)).is_err());

    let conn = Connection::open(&store.app_path).unwrap();
    conn.execute("UPDATE profile SET folder = NULL WHERE id = ?1", [&other])
        .unwrap();
    drop(conn);
    let folder = store.root.join(&other);
    fs::write(
        folder.join(profile_folder::MANIFEST_FILE),
        r#"{"version":1,"id":"default","name":"x"}"#,
    )
    .unwrap();
    let error = store.resolve_shared(Some(&other)).unwrap_err().to_string();
    assert!(error.contains("another profile"), "{error}");
    fs::remove_dir_all(dir).unwrap();
}
