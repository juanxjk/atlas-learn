//! What a development build made, before the first release, is refused with a message that says
//! so, and left exactly as it was. And what cannot be judged is never deleted.

use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::Db;
use atlas_core::profile_folder as pf;
use atlas_core::profiles::{FolderMode, Profiles, Session};
use rusqlite::{Connection, OpenFlags};

const NOW: i64 = 1_800_000_000;
const NEWER: i64 = 99;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-dev-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(fs::canonicalize(path).unwrap())
    }

    fn store(&self) -> Profiles {
        Profiles::new(self.0.join("atlas.db")).unwrap()
    }

    fn profile(&self, id: &str) -> PathBuf {
        self.0.join("atlas.profiles").join(id)
    }

    fn lose_the_list(&self) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(self.0.join(format!("atlas.app.db{suffix}")));
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn message(result: atlas_core::Result<impl Sized>) -> String {
    match result {
        Ok(_) => panic!("it was accepted"),
        Err(e) => e.to_string(),
    }
}

fn set_version(database: &Path, version: i64) {
    Connection::open(database)
        .unwrap()
        .pragma_update(None, "user_version", version)
        .unwrap();
}

/// A profile list with the default profile and a second one, "Ana", which is open.
fn two_profiles(folder: &Folder) -> (Session, String) {
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    (session, ana)
}

#[test]
fn a_development_database_is_refused_and_not_one_byte_changes() {
    for version in 1..4 {
        for journal in ["DELETE", "WAL"] {
            let folder = Folder::new();
            let source = folder.0.join("live.db");
            let writer = Connection::open(&source).unwrap();
            writer.pragma_update(None, "journal_mode", journal).unwrap();
            writer
                .execute_batch(&format!(
                    "CREATE TABLE topics (x); INSERT INTO topics VALUES ('kept');
                     PRAGMA user_version = {version};"
                ))
                .unwrap();
            // Copied while the writer is open, as after a crash: in WAL mode the rows are
            // still only in the log.
            let own = folder.0.join("copy");
            fs::create_dir(&own).unwrap();
            let path = own.join("profile.db");
            fs::copy(&source, &path).unwrap();
            let wal = own.join("profile.db-wal");
            if journal == "WAL" {
                fs::copy(folder.0.join("live.db-wal"), &wal).unwrap();
            }
            drop(writer);
            let before = (fs::read(&path).unwrap(), fs::read(&wal).ok());

            for opened in [Db::open(&path), Db::open_shared(&path)] {
                assert!(message(opened).contains("development version"), "{version}");
            }

            assert_eq!((fs::read(&path).unwrap(), fs::read(&wal).ok()), before);
            assert!(!own.join("backups").exists());
        }
    }
}

#[test]
fn the_app_starts_beside_a_list_of_development_profiles() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let databases = [pf::DB_FILE; 2]
        .iter()
        .zip(["default", ana.as_str()])
        .map(|(file, id)| folder.profile(id).join(file))
        .collect::<Vec<_>>();
    for database in &databases {
        set_version(database, 3);
    }
    let before: Vec<_> = databases.iter().map(|d| fs::read(d).unwrap()).collect();

    let mut session = Session::start(folder.store(), NOW).unwrap();

    let list = session.list().unwrap();
    assert_eq!(list.active, None);
    assert!(list.warning.unwrap().contains("development version"));
    let cards = atlas_core::profiles::stats(session.files().unwrap());
    assert!(cards.iter().all(|c| c.development && !c.newer));
    let target = folder.0.join("backups");
    fs::create_dir(&target).unwrap();
    assert!(
        message(folder.store().back_up(&ana, &target, "0.1.0", NOW))
            .contains("development version")
    );
    let made = session.create("New").unwrap();
    session.switch(&made, NOW).unwrap();
    for (database, before) in databases.iter().zip(before) {
        assert_eq!(fs::read(database).unwrap(), before);
    }
}

#[test]
fn a_rebuilt_list_still_lists_a_development_profile_and_a_folder_of_one_is_refused() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let database = folder.profile(&ana).join(pf::DB_FILE);
    set_version(&database, 3);
    let outside = folder.0.join("outside");
    fs::create_dir(&outside).unwrap();
    for name in [pf::DB_FILE, pf::MANIFEST_FILE] {
        fs::copy(folder.profile(&ana).join(name), outside.join(name)).unwrap();
    }
    folder.lose_the_list();

    let store = folder.store();
    assert!(store.load().unwrap().profiles.iter().any(|p| p.id == ana));
    assert!(message(store.add_folder(&outside)).contains("development version"));
}

/// A database of `version` whose last change was cut off, so that its journal is still to be
/// rolled back, copied into `to`.
fn cut_off(folder: &Folder, to: &Path, version: i64) {
    cut_off_changing_to(folder, to, version, version);
}

/// The change that was cut off had also set the version to `uncommitted`, which is journaled.
fn cut_off_changing_to(folder: &Folder, to: &Path, version: i64, uncommitted: i64) {
    let source = folder.0.join(format!("cut-{:x}.db", rand::random::<u64>()));
    cut_off_in(&source, to, version, uncommitted);
}

/// The change is made to `source`, a new file or a copy of a profile's database.
fn cut_off_in(source: &Path, to: &Path, version: i64, uncommitted: i64) {
    let writer = Connection::open(source).unwrap();
    writer
        .execute_batch(&format!(
            "PRAGMA journal_mode = DELETE; PRAGMA cache_size = 1;
             CREATE TABLE later (x TEXT);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
               INSERT INTO later SELECT hex(zeroblob(1000)) FROM n;
             PRAGMA user_version = {version};
             BEGIN; PRAGMA user_version = {uncommitted}; UPDATE later SET x = hex(randomblob(1000));"
        ))
        .unwrap();
    // The changed pages go to the file now, after the journal is synced, whatever the page cache
    // of the other tests leaves this one.
    writer.cache_flush().unwrap();
    let database = to.join(pf::DB_FILE);
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(to.join(format!("{}{suffix}", pf::DB_FILE)));
    }
    fs::copy(source, &database).unwrap();
    fs::copy(
        source.with_extension("db-journal"),
        to.join("profile.db-journal"),
    )
    .unwrap();
    // What makes the case: a read-only connection cannot even ask the version.
    let read = Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let asked = read.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
    let journal = fs::read(to.join("profile.db-journal")).unwrap();
    assert!(
        asked.is_err(),
        "{asked:?}, journal of {} bytes starting {:?}",
        journal.len(),
        &journal[..journal.len().min(32)]
    );
}

#[test]
fn a_newer_database_with_a_journal_is_listed_named_as_newer_and_never_swept() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let own = folder.profile(&ana);
    cut_off(&folder, &own, NEWER);
    fs::write(own.join(".restoring"), b"").unwrap();
    folder.lose_the_list();

    let store = folder.store();
    assert!(store.load().unwrap().profiles.iter().any(|p| p.id == ana));
    let outside = folder.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::copy(own.join(pf::MANIFEST_FILE), outside.join(pf::MANIFEST_FILE)).unwrap();
    cut_off(&folder, &outside, NEWER);
    assert!(message(store.add_folder(&outside)).contains("newer version"));
    store.sweep_restores();
    assert!(own.join(pf::DB_FILE).is_file() && own.join("profile.db-journal").is_file());
}

#[test]
fn a_newer_database_with_a_journal_is_not_moved() {
    let folder = Folder::new();
    let (mut session, ana) = two_profiles(&folder);
    session.switch("default", NOW).unwrap();
    cut_off(&folder, &folder.profile(&ana), NEWER);
    let target = folder.0.join("elsewhere");
    fs::create_dir(&target).unwrap();

    let refused = session.set_folder(&ana, Some(&target), FolderMode::Move, NOW);

    assert!(message(refused).contains("newer version"));
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}

/// Only what the app database says is an unfinished restore is removed. A mark alone proves
/// nothing once the list was lost.
#[test]
fn a_marked_folder_survives_a_lost_list_even_with_a_damaged_manifest() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let own = folder.profile(&ana);
    fs::write(own.join(".restoring"), b"").unwrap();
    fs::write(own.join(pf::MANIFEST_FILE), "damaged").unwrap();
    folder.lose_the_list();

    let store = folder.store();
    store.load().unwrap();
    store.sweep_restores();

    assert!(own.join(pf::DB_FILE).is_file());
}

/// Default never opens what says it is another profile's.
#[test]
fn a_folder_with_another_profiles_manifest_is_not_opened() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let own = folder.profile("default");
    fs::copy(
        folder.profile(&ana).join(pf::MANIFEST_FILE),
        own.join(pf::MANIFEST_FILE),
    )
    .unwrap();
    folder.lose_the_list();

    assert!(message(folder.store().open("default", NOW)).contains("another profile"));
}

/// The header alone can say what was never committed, so only the check under the write lock
/// sees what the rolled back database is. Rolling it back is what asking costs.
#[test]
fn a_move_asks_the_version_again_under_the_lock() {
    for (committed, refusal) in [(NEWER, "newer version"), (3, "development version")] {
        let folder = Folder::new();
        let (mut session, ana) = two_profiles(&folder);
        session.switch("default", NOW).unwrap();
        let own = folder.profile(&ana);
        cut_off_changing_to(&folder, &own, committed, 4);
        let database = own.join(pf::DB_FILE);
        let mut bytes = fs::read(&database).unwrap();
        bytes[60..64].copy_from_slice(&4_i32.to_be_bytes());
        fs::write(&database, bytes).unwrap();
        let target = folder.0.join("elsewhere");
        fs::create_dir(&target).unwrap();

        let refused = session.set_folder(&ana, Some(&target), FolderMode::Move, NOW);

        assert!(message(refused).contains(refusal), "{committed}");
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }
}

#[test]
fn a_cut_off_database_that_is_not_this_builds_is_not_rolled_back() {
    for (version, refusal) in [(NEWER, "newer version"), (3, "development version")] {
        let folder = Folder::new();
        let own = folder.0.join("copy");
        fs::create_dir(&own).unwrap();
        cut_off(&folder, &own, version);
        let database = own.join(pf::DB_FILE);
        let journal = own.join("profile.db-journal");
        let before = (fs::read(&database).unwrap(), fs::read(&journal).unwrap());

        assert!(message(Db::open(&database)).contains(refusal));
        assert!(message(Db::open_shared(&database)).contains(refusal));
        if version == NEWER {
            assert!(message(atlas_core::app_db::AppDb::open(&database)).contains(refusal));
        }

        let after = (fs::read(&database).unwrap(), fs::read(&journal).unwrap());
        assert!(after == before, "{version}");
    }
}

#[test]
fn an_emptied_profile_is_not_set_up_again() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let own = folder.profile(&ana);
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(own.join(format!("{}{suffix}", pf::DB_FILE)));
    }
    let database = own.join(pf::DB_FILE);
    fs::write(&database, b"").unwrap();

    assert!(message(folder.store().open(&ana, NOW)).contains("not laid out"));
    assert_eq!(fs::read(&database).unwrap(), b"");
}

#[test]
fn a_database_of_something_else_without_a_version_is_not_written() {
    let folder = Folder::new();
    let database = folder.0.join(pf::DB_FILE);
    Connection::open(&database)
        .unwrap()
        .execute_batch("CREATE TABLE other (x); INSERT INTO other VALUES (1);")
        .unwrap();
    let before = fs::read(&database).unwrap();

    assert!(message(Db::open(&database)).contains("not laid out"));
    assert_eq!(fs::read(&database).unwrap(), before);
}

/// As after a crash right after setting up: the file's header still says nothing, the log has it.
#[test]
fn a_profile_whose_schema_is_still_in_the_log_opens() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let source = folder.0.join("live.db");
    let live = Db::open(&source).unwrap();
    let own = folder.profile(&ana);
    let _ = fs::remove_file(own.join(format!("{}-shm", pf::DB_FILE)));
    let database = own.join(pf::DB_FILE);
    let wal = own.join(format!("{}-wal", pf::DB_FILE));
    fs::copy(&source, &database).unwrap();
    fs::copy(folder.0.join("live.db-wal"), &wal).unwrap();
    drop(live);
    assert_eq!(fs::read(&database).unwrap()[60..64], [0; 4]);

    folder.store().open(&ana, NOW).unwrap();
}

/// A first start that was cut off leaves the default profile with an empty file.
#[test]
fn an_empty_default_profile_is_set_up() {
    let folder = Folder::new();
    let own = folder.profile("default");
    let store = folder.store();
    store.load().unwrap();
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join(pf::DB_FILE), b"").unwrap();

    store.open("default", NOW).unwrap();
}

#[test]
fn a_rebuilt_list_takes_back_a_profile_with_a_damaged_manifest() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    let other = session.create("Bo").unwrap();
    let gone = session.create("Cy").unwrap();
    drop(session);
    fs::write(folder.profile(&ana).join(pf::MANIFEST_FILE), "damaged").unwrap();
    // It names another profile, so it is not taken for this one.
    fs::write(
        folder.profile(&other).join(pf::MANIFEST_FILE),
        format!(r#"{{"id":"{ana}"}}"#),
    )
    .unwrap();
    fs::remove_file(folder.profile(&gone).join(pf::MANIFEST_FILE)).unwrap();
    folder.lose_the_list();

    let store = folder.store();
    let listed: Vec<String> = store
        .load()
        .unwrap()
        .profiles
        .into_iter()
        .map(|p| p.id)
        .collect();

    assert!(listed.contains(&ana), "{listed:?}");
    assert!(
        !listed.contains(&other) && !listed.contains(&gone),
        "{listed:?}"
    );
    let access = store.agents_access(&ana).unwrap();
    assert!(!access.read && !access.write);
    store.open(&ana, NOW).unwrap();
}

#[test]
fn a_folder_with_a_cut_off_change_is_refused_in_words() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let outside = folder.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::copy(
        folder.profile(&ana).join(pf::MANIFEST_FILE),
        outside.join(pf::MANIFEST_FILE),
    )
    .unwrap();
    cut_off(&folder, &outside, 4);

    assert!(message(folder.store().add_folder(&outside)).contains("if this is your only copy"));
}

/// What Help tells the owner of an only copy to run: SQLite rolls the change back, and the folder
/// is taken.
#[test]
fn a_cut_off_change_finished_by_hand_lets_the_only_copy_be_added() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let outside = folder.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::copy(
        folder.profile(&ana).join(pf::MANIFEST_FILE),
        outside.join(pf::MANIFEST_FILE),
    )
    .unwrap();
    let source = folder.0.join("copy-of-ana.db");
    Connection::open(folder.profile(&ana).join(pf::DB_FILE))
        .unwrap()
        .execute("VACUUM INTO ?1", [source.to_str().unwrap()])
        .unwrap();
    cut_off_in(&source, &outside, 4, 4);
    assert!(message(folder.store().add_folder(&outside)).contains("unfinished change"));

    let owner = Connection::open(outside.join(pf::DB_FILE)).unwrap();
    let answer: String = owner
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(answer, "ok");
    // The table is only the test's way of making a change large enough to be journaled.
    owner.execute_batch("DROP TABLE later").unwrap();
    drop(owner);
    drop(folder.store().stage_backup(&outside).unwrap());
    folder.store().add_folder(&outside).unwrap();
}

/// Bo's folder ends up holding what is Ana's, by hand or by a sync tool.
#[test]
fn another_profiles_folder_is_not_backed_up_moved_or_written() {
    let folder = Folder::new();
    let (mut session, ana) = two_profiles(&folder);
    let bo = session.create("Bo").unwrap();
    let manifest = folder.profile(&bo).join(pf::MANIFEST_FILE);
    fs::copy(folder.profile(&ana).join(pf::MANIFEST_FILE), &manifest).unwrap();
    let theirs = fs::read(&manifest).unwrap();
    let target = folder.0.join("elsewhere");
    fs::create_dir(&target).unwrap();

    let store = folder.store();
    assert!(message(store.back_up(&bo, &target, "0.1.0", NOW)).contains("another profile"));
    let moved = session.set_folder(&bo, Some(&target), FolderMode::Move, NOW);
    assert!(message(moved).contains("another profile"));
    session.rename(&bo, "Bob").unwrap();

    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    assert_eq!(fs::read(&manifest).unwrap(), theirs);
}

#[test]
fn a_used_folder_of_an_unlisted_profile_still_opens_the_next_time() {
    let folder = Folder::new();
    let (mut session, ana) = two_profiles(&folder);
    let other = folder.0.join("other");
    let theirs = pf::Manifest {
        version: pf::VERSION,
        id: "eeeeeeeeeeeeeeee".into(),
        name: "Elsewhere".into(),
    };
    pf::create_layout(&other, &theirs).unwrap();
    drop(Db::open(&other.join(pf::DB_FILE)).unwrap());

    session
        .set_folder(&ana, Some(&other), FolderMode::Use, NOW)
        .unwrap();
    drop(session);

    folder.store().open(&ana, NOW).unwrap();
}

/// `chflags` is what makes replacing one file fail without making its folder read-only.
#[cfg(target_os = "macos")]
#[test]
fn a_copy_whose_new_id_cannot_be_written_is_not_listed() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let copy = folder.0.join("copy");
    fs::create_dir(&copy).unwrap();
    for name in [pf::DB_FILE, pf::MANIFEST_FILE] {
        fs::copy(folder.profile(&ana).join(name), copy.join(name)).unwrap();
    }
    let manifest = copy.join(pf::MANIFEST_FILE);
    let flag = |value: &str| {
        let status = std::process::Command::new("chflags")
            .arg(value)
            .arg(&manifest)
            .status()
            .unwrap();
        assert!(status.success());
    };
    let store = folder.store();
    let before = store.load().unwrap().profiles.len();

    flag("uchg");
    let added = store.add_folder(&copy);
    flag("nouchg");

    assert!(added.is_err());
    assert_eq!(store.load().unwrap().profiles.len(), before);
}

#[test]
fn a_rebuilt_list_takes_back_a_profile_with_a_damaged_database() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let own = folder.profile(&ana);
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(own.join(format!("{}{suffix}", pf::DB_FILE)));
    }
    fs::write(own.join(pf::DB_FILE), [7u8; 4096]).unwrap();
    folder.lose_the_list();

    let store = folder.store();
    assert!(store.load().unwrap().profiles.iter().any(|p| p.id == ana));
    assert!(store.open(&ana, NOW).is_err());
    assert_eq!(fs::read(own.join(pf::DB_FILE)).unwrap(), [7u8; 4096]);
}

/// SQLite would delete the log beside an empty file on merely reading it.
#[test]
fn an_emptied_database_keeps_its_logs() {
    let folder = Folder::new();
    let (mut session, ana) = two_profiles(&folder);
    session.switch("default", NOW).unwrap();
    let target = folder.0.join("elsewhere");
    fs::create_dir(&target).unwrap();
    for id in ["default", ana.as_str()] {
        if id == "default" {
            session.switch(&ana, NOW).unwrap();
        }
        let own = folder.profile(id);
        let database = own.join(pf::DB_FILE);
        let _ = fs::remove_file(own.join(format!("{}-shm", pf::DB_FILE)));
        fs::write(&database, b"").unwrap();
        let logs = ["-wal", "-journal"].map(|s| own.join(format!("{}{s}", pf::DB_FILE)));
        for log in &logs {
            fs::write(log, [7u8; 4096]).unwrap();
        }

        let store = folder.store();
        assert!(store.open(id, NOW).is_err(), "{id}");
        assert!(Db::open_shared(&database).is_err(), "{id}");
        atlas_core::profiles::stats(vec![(id.into(), database.clone())]);
        let _ = store.back_up(id, &target, "0.1.0", NOW);
        let _ = session.set_folder(id, Some(&target), FolderMode::Move, NOW);

        for log in &logs {
            assert_eq!(fs::read(log).unwrap(), [7u8; 4096], "{id} {log:?}");
        }
        assert_eq!(fs::read(&database).unwrap(), b"");
        session.switch("default", NOW).ok();
    }
}

#[test]
fn a_default_profile_that_was_used_and_emptied_is_not_set_up_again() {
    let folder = Folder::new();
    drop(Session::start(folder.store(), NOW).unwrap());
    let own = folder.profile("default");
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(own.join(format!("{}{suffix}", pf::DB_FILE)));
    }
    fs::write(own.join(pf::DB_FILE), b"").unwrap();

    assert!(message(folder.store().open("default", NOW)).contains("not laid out"));
}

#[cfg(unix)]
#[test]
fn a_rebuilt_list_does_not_take_back_a_linked_database() {
    let folder = Folder::new();
    let (session, ana) = two_profiles(&folder);
    drop(session);
    let database = folder.profile(&ana).join(pf::DB_FILE);
    fs::remove_file(&database).unwrap();
    std::os::unix::fs::symlink(folder.profile("default").join(pf::DB_FILE), &database).unwrap();
    folder.lose_the_list();

    let listed = folder.store().load().unwrap().profiles;

    assert!(!listed.iter().any(|p| p.id == ana));
}

#[test]
fn a_folder_open_elsewhere_does_not_get_a_new_id() {
    let folder = Folder::new();
    let (mut session, ana) = two_profiles(&folder);
    session.switch("default", NOW).unwrap();
    let other = folder.0.join("other");
    let theirs = pf::Manifest {
        version: pf::VERSION,
        id: ana.clone(),
        name: "Elsewhere".into(),
    };
    pf::create_layout(&other, &theirs).unwrap();
    drop(Db::open(&other.join(pf::DB_FILE)).unwrap());
    let held = pf::lock(&other).unwrap().unwrap();
    let bo = session.create("Bo").unwrap();

    // The id is taken, so adding it would give it a new one.
    assert!(message(folder.store().add_folder(&other)).contains("another copy"));
    // Not listed there, so using it would give it Bo's.
    let unlisted = pf::Manifest {
        id: "eeeeeeeeeeeeeeee".into(),
        ..theirs
    };
    pf::write_manifest(&other, &unlisted).unwrap();
    let used = session.set_folder(&bo, Some(&other), FolderMode::Use, NOW);
    assert!(message(used).contains("another copy"));
    assert_eq!(pf::read_manifest(&other).unwrap().unwrap(), unlisted);
    drop(held);
}
