//! This version is one day the older one. Data of a newer version must be refused with a message
//! that says so, and left exactly as it was.

use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::app_db::AppDb;
use atlas_core::backup::Limits;
use atlas_core::profile_folder as pf;
use atlas_core::profiles::{FolderMode, Profiles, Session, stats};
use atlas_core::{Db, format, prompt};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-newer-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(fs::canonicalize(path).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn message(result: atlas_core::Result<impl Sized>) -> String {
    match result {
        Ok(_) => panic!("newer data was accepted"),
        Err(e) => e.to_string(),
    }
}

fn newer(result: atlas_core::Result<impl Sized>) {
    let message = message(result);
    assert!(
        message.contains("newer version"),
        "{message:?} should name a newer version"
    );
}

#[test]
fn a_newer_import_is_named_as_newer_whatever_else_it_holds() {
    for text in [
        r#"{"version":2,"topic":["T"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
        r#"{"version":2,"topic":["T"],"items":[{"type":"essay","prompt":"p"}]}"#,
        r#"{"version":2,"topic":["T"],"items":[{"type":"card","front":"f","back":"b","hint":"h"}]}"#,
        r#"{"version":2,"paths":[["T"]],"cards":[]}"#,
        r#"{"version":5000000000,"topic":["T"],"items":[]}"#,
    ] {
        newer(format::parse(text));
        newer(format::extract(text).and_then(format::parse));
        let mut db = Db::in_memory().unwrap();
        newer(db.check_text(text));
    }
}

#[test]
fn another_version_that_is_not_newer_is_an_ordinary_format_error() {
    for version in ["0", "\"2\"", "1.5", "-1", "null"] {
        let text = format!(r#"{{"version":{version},"topic":["T"],"items":[]}}"#);
        let error = format::parse(&text).unwrap_err();
        assert_eq!(error.code(), "invalid_format", "{version}");
    }
}

/// A database as a newer version could leave it: a higher schema, shapes this build does not know.
fn newer_database(path: &Path, journal: &str, version: i64) -> Connection {
    let conn = Connection::open(path).unwrap();
    conn.pragma_update(None, "journal_mode", journal).unwrap();
    conn.execute_batch(&format!(
        "CREATE TABLE later (x TEXT); INSERT INTO later VALUES ('kept'); PRAGMA user_version = {version};"
    ))
    .unwrap();
    conn
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_newer_database_is_refused_and_not_one_byte_changes() {
    let folder = Folder::new();
    let path = folder.0.join("profile.db");
    drop(newer_database(&path, "DELETE", 99));
    let before = fs::read(&path).unwrap();

    newer(Db::open(&path));
    newer(Db::open_shared(&path));

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(names(&folder.0), ["profile.db"]);
}

#[test]
fn a_newer_database_with_a_log_keeps_its_file_and_its_log() {
    let folder = Folder::new();
    let source = folder.0.join("live.db");
    let writer = newer_database(&source, "WAL", 99);
    // Copied while the writer is open, as after a crash: the rows are still only in the log.
    let path = folder.0.join("profile.db");
    fs::copy(&source, &path).unwrap();
    let wal = folder.0.join("profile.db-wal");
    fs::copy(folder.0.join("live.db-wal"), &wal).unwrap();
    drop(writer);
    let before = (fs::read(&path).unwrap(), fs::read(&wal).unwrap());

    newer(Db::open(&path));

    assert_eq!((fs::read(&path).unwrap(), fs::read(&wal).unwrap()), before);
}

#[test]
fn a_newer_app_database_is_refused_and_not_one_byte_changes() {
    let folder = Folder::new();
    let path = folder.0.join("atlas.app.db");
    drop(newer_database(&path, "DELETE", 99));
    let before = fs::read(&path).unwrap();

    newer(AppDb::open(&path));

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(names(&folder.0), ["atlas.app.db"]);
}

/// A profile list with the default profile and a second one, "Ana", both made by this build.
fn two_profiles(folder: &Folder) -> (Profiles, String) {
    let store = Profiles::new(folder.0.join("atlas.db")).unwrap();
    let mut session = Session::start(store.clone(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    (store, ana)
}

fn manifest_of(folder: &Folder, id: &str) -> PathBuf {
    folder
        .0
        .join("atlas.profiles")
        .join(id)
        .join(pf::MANIFEST_FILE)
}

#[test]
fn a_listed_profile_with_a_newer_manifest_is_not_opened_renamed_or_backed_up() {
    let folder = Folder::new();
    let (store, ana) = two_profiles(&folder);
    let manifest = manifest_of(&folder, &ana);
    let theirs = format!(r#"{{"version":2,"id":"{ana}","name":"Ana","later":true}}"#);
    fs::write(&manifest, &theirs).unwrap();
    let database = manifest.with_file_name(pf::DB_FILE);
    let before = fs::read(&database).unwrap();

    newer(store.open(&ana, NOW));
    let mut session = Session::start(store.clone(), NOW).unwrap();
    newer(session.switch(&ana, NOW));
    let target = folder.0.join("backups");
    fs::create_dir(&target).unwrap();
    newer(store.back_up(&ana, &target, "0.1.0", NOW));
    session.rename(&ana, "Anna").unwrap();

    assert_eq!(fs::read_to_string(&manifest).unwrap(), theirs);
    assert_eq!(fs::read(&database).unwrap(), before);
    assert!(names(&target).is_empty());
}

#[test]
fn the_app_starts_on_another_profile_when_the_last_one_is_newer() {
    let folder = Folder::new();
    let (store, ana) = two_profiles(&folder);
    store.set_default(&ana).unwrap();
    let database = manifest_of(&folder, &ana).with_file_name(pf::DB_FILE);
    Connection::open(&database)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    let before = fs::read(&database).unwrap();

    let session = Session::start(store, NOW).unwrap();

    let list = session.list().unwrap();
    assert_eq!(list.active.as_deref(), Some("default"));
    assert!(
        list.warning
            .as_deref()
            .is_some_and(|w| w.contains("newer version")),
        "{:?}",
        list.warning
    );
    assert_eq!(fs::read(&database).unwrap(), before);
}

#[test]
fn a_manifest_keeps_the_fields_this_version_does_not_know() {
    let folder = Folder::new();
    let (store, ana) = two_profiles(&folder);
    let manifest = manifest_of(&folder, &ana);
    fs::write(
        &manifest,
        format!(r#"{{"version":1,"id":"{ana}","name":"Ana","color":"red"}}"#),
    )
    .unwrap();

    store.rename(&ana, "Anna").unwrap();

    let value: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "version": 1, "id": ana, "name": "Anna", "color": "red" })
    );
}

#[test]
fn a_newer_manifest_is_never_written_over() {
    let folder = Folder::new();
    let path = folder.0.join(pf::MANIFEST_FILE);
    let theirs = r#"{"version":2,"id":"aaaaaaaaaaaaaaaa","name":"Ana"}"#;
    fs::write(&path, theirs).unwrap();

    newer(pf::write_manifest(
        &folder.0,
        &pf::Manifest {
            version: pf::VERSION,
            id: "aaaaaaaaaaaaaaaa".into(),
            name: "B".into(),
        },
    ));

    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);
}

#[test]
fn a_rebuilt_list_does_not_replace_a_newer_profile_with_an_older_copy() {
    let folder = Folder::new();
    // A loose database of a development build, which is not read: the first start makes the
    // default profile in its own folder.
    drop(Db::open(&folder.0.join("atlas.db")).unwrap());
    let store = Profiles::new(folder.0.join("atlas.db")).unwrap();
    drop(Session::start(store.clone(), NOW).unwrap());
    let database = folder.0.join("atlas.profiles/default").join(pf::DB_FILE);
    Connection::open(&database)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(folder.0.join(format!("atlas.app.db{suffix}")));
    }
    let before = fs::read(&database).unwrap();

    let session = Session::start(store, NOW).unwrap();

    assert_eq!(fs::read(&database).unwrap(), before);
    assert_eq!(session.list().unwrap().active, None);
}

#[test]
fn a_rebuilt_list_still_lists_a_newer_profile_under_its_name() {
    for by_manifest in [false, true] {
        let folder = Folder::new();
        let (store, ana) = two_profiles(&folder);
        let manifest = manifest_of(&folder, &ana);
        let database = manifest.with_file_name(pf::DB_FILE);
        if by_manifest {
            fs::write(
                &manifest,
                format!(r#"{{"version":2,"id":"{ana}","name":"Ana"}}"#),
            )
            .unwrap();
        } else {
            Connection::open(&database)
                .unwrap()
                .pragma_update(None, "user_version", 99)
                .unwrap();
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(folder.0.join(format!("atlas.app.db{suffix}")));
        }

        let session = Session::start(store.clone(), NOW).unwrap();

        let list = session.list().unwrap();
        assert!(
            list.profiles.iter().any(|p| p.id == ana && p.name == "Ana"),
            "{:?}",
            list.profiles
        );
        newer(store.open(&ana, NOW));
        let stats = stats(session.files().unwrap());
        assert!(
            stats.iter().all(|s| s.newer == (s.id == ana)),
            "{by_manifest}"
        );
    }
}

#[test]
fn a_newer_database_is_not_moved_to_another_folder() {
    let folder = Folder::new();
    let (store, ana) = two_profiles(&folder);
    let mut session = Session::start(store, NOW).unwrap();
    let database = manifest_of(&folder, &ana).with_file_name(pf::DB_FILE);
    Connection::open(&database)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    let before = fs::read(&database).unwrap();
    let target = folder.0.join("elsewhere");
    fs::create_dir(&target).unwrap();

    newer(session.set_folder(&ana, Some(&target), FolderMode::Move, NOW));

    assert_eq!(fs::read(&database).unwrap(), before);
    assert!(names(&target).is_empty());
}

#[test]
fn a_database_with_a_change_to_roll_back_is_not_set_aside() {
    let folder = Folder::new();
    drop(Db::open(&folder.0.join("atlas.db")).unwrap());
    let store = Profiles::new(folder.0.join("atlas.db")).unwrap();
    drop(Session::start(store.clone(), NOW).unwrap());
    let own = folder.0.join("atlas.profiles/default");
    // Not a journal SQLite would act on: only its presence is what counts here.
    fs::write(own.join("profile.db-journal"), [0u8; 512]).unwrap();
    fs::write(own.join(pf::MANIFEST_FILE), "unreadable").unwrap();
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(folder.0.join(format!("atlas.app.db{suffix}")));
    }

    drop(Session::start(store, NOW));

    assert!(
        !names(&own).iter().any(|n| n.contains(".moved-")),
        "{:?}",
        names(&own)
    );
}

#[test]
fn version_two_from_an_ai_can_still_be_sent_back_to_it() {
    let text = r#"{"version":2,"topic":["T"],"items":[]}"#;
    let error = format::parse(text).unwrap_err();
    assert_eq!(error.code(), "newer_format");
    assert!(prompt::fix_for(&error, text.len()).is_some());
}

#[test]
fn the_sweep_of_restores_leaves_a_newer_profile_it_does_not_know() {
    let folder = Folder::new();
    let (store, _) = two_profiles(&folder);
    let root = folder.0.join("atlas.profiles");
    // Three folders with the mark of an unfinished restore, neither of them listed.
    let mut made = Vec::new();
    for (id, version) in [
        ("aaaaaaaaaaaaaaaa", 99),
        ("bbbbbbbbbbbbbbbb", 3),
        ("cccccccccccccccc", 4),
    ] {
        let own = root.join(id);
        fs::create_dir(&own).unwrap();
        fs::write(own.join(".restoring"), b"").unwrap();
        drop(newer_database(&own.join(pf::DB_FILE), "DELETE", version));
        // All still pending, as a restore that stopped before listing them would leave them.
        Connection::open(folder.0.join("atlas.app.db"))
            .unwrap()
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, '1')",
                [format!("restoring:{id}")],
            )
            .unwrap();
        made.push(own);
    }

    let _ = store.stage_with(Limits::default(), |_| Ok(()));

    assert!(made[0].join(pf::DB_FILE).is_file());
    assert!(made[1].join(pf::DB_FILE).is_file(), "a development one");
    assert!(!made[2].exists(), "the sweep did not run");
}

/// Kept fields are written sorted, which would put the reserved name first and leave a manifest
/// that cannot be read.
#[test]
fn a_kept_field_that_would_not_read_back_is_dropped() {
    let folder = Folder::new();
    let path = folder.0.join(pf::MANIFEST_FILE);
    fs::write(
        &path,
        r#"{"version":1,"id":"aaaaaaaaaaaaaaaa","name":"Ana","color":"red",
        "a":1,"$serde_json::private::RawValue":"x",
        "deep":[{"a":1,"$serde_json::private::RawValue":"x"}]}"#,
    )
    .unwrap();

    pf::write_manifest(
        &folder.0,
        &pf::Manifest {
            version: pf::VERSION,
            id: "aaaaaaaaaaaaaaaa".into(),
            name: "B".into(),
        },
    )
    .unwrap();

    assert_eq!(pf::read_manifest(&folder.0).unwrap().unwrap().name, "B");
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["color"], "red");
}
