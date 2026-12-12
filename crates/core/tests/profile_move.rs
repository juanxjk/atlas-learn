use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::profile_folder::{self as pf, Manifest};
use atlas_core::profiles::{DEFAULT_ID, FolderMode, Profiles, Session, stats};
use atlas_core::{Db, ImportOptions};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-mv-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(fs::canonicalize(path).unwrap())
    }

    fn store(&self) -> Profiles {
        Profiles::new(self.0.join("atlas.db")).unwrap()
    }

    fn session(&self) -> Session {
        Session::start(self.store(), NOW).unwrap()
    }

    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn own_place(&self, id: &str) -> PathBuf {
        self.0.join("atlas.profiles").join(id)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn add(db: &mut Db, topic: &str) {
    let text = format!(
        r#"{{"version":1,"topic":["{topic}"],"items":[{{"type":"card","front":"q","back":"a"}}]}}"#
    );
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(&text, "test", options, NOW).unwrap();
}

fn topics(path: &Path) -> Vec<String> {
    let mut found: Vec<String> = Db::open(path)
        .unwrap()
        .topics(NOW)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    found.sort();
    found
}

fn rejected(result: atlas_core::Result<impl std::fmt::Debug>, part: &str) {
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(part),
        "{message:?} should mention {part:?}"
    );
}

/// A session that has an extra profile with one topic in it.
fn with_ana(folder: &Folder) -> (Session, String) {
    let mut session = folder.session();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    add(session.db(&ana).unwrap(), "Ana's topic");
    (session, ana)
}

#[test]
fn the_open_profile_moves_with_every_write_and_keeps_working() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let there = folder.dir("elsewhere");

    session
        .set_folder(&ana, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    // Written before and after the move, and both are in the new place.
    add(session.db(&ana).unwrap(), "After");
    drop(session);
    assert_eq!(topics(&pf::db_path(&there)), ["After", "Ana's topic"]);
    assert!(there.join("files").is_dir());
    assert_eq!(
        pf::read_manifest(&there).unwrap().unwrap().id,
        ana,
        "the manifest says whose it is"
    );
    // The old place no longer looks like a profile, and nothing was deleted.
    let old = folder.own_place(&ana);
    assert!(!pf::holds_profile(&old));
    let kept: Vec<String> = fs::read_dir(&old)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains(".moved-"))
        .collect();
    assert!(
        kept.iter().any(|n| n.starts_with("profile.db.moved-")),
        "{kept:?}"
    );
    // It opens from there at the next start, when it is the default, and is listed with its folder.
    folder.store().set_default(&ana).unwrap();
    let again = Session::start(folder.store(), NOW).unwrap();
    let list = again.list().unwrap();
    assert_eq!(list.active.as_deref(), Some(ana.as_str()));
    let listed = list.profiles.iter().find(|p| p.id == ana).unwrap();
    assert_eq!(listed.folder.as_deref(), there.to_str());
}

#[test]
fn another_profile_moves_while_it_is_not_open_and_a_profile_moves_back() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    fs::write(folder.own_place(&ana).join("files/note.txt"), b"keep me").unwrap();
    session.switch(DEFAULT_ID, NOW).unwrap();
    let there = folder.dir("drive");

    session
        .set_folder(&ana, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    assert_eq!(topics(&pf::db_path(&there)), ["Ana's topic"]);
    session.switch(&ana, NOW).unwrap();
    add(session.db(&ana).unwrap(), "Second");

    // Back to its own place in the data root: the old files there were set aside, so it works.
    session
        .set_folder(&ana, None, FolderMode::Move, NOW)
        .unwrap();
    add(session.db(&ana).unwrap(), "Third");
    drop(session);
    assert_eq!(
        topics(&pf::db_path(&folder.own_place(&ana))),
        ["Ana's topic", "Second", "Third"]
    );
    assert!(
        !pf::holds_profile(&there),
        "the folder it left is set aside too"
    );
    let registry = folder.store().load().unwrap();
    assert_eq!(
        registry
            .profiles
            .iter()
            .find(|p| p.id == ana)
            .unwrap()
            .folder,
        None
    );
    // And away again.
    let mut session = Session::start(folder.store(), NOW).unwrap();
    session
        .set_folder(&ana, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    assert_eq!(topics(&pf::db_path(&there)).len(), 3);
}

#[test]
fn a_move_that_fails_leaves_the_profile_working_where_it_was() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    // A tree too deep to copy fails after the database was already placed.
    let mut deep = folder.own_place(&ana).join("files");
    for n in 0..10 {
        deep = deep.join(format!("d{n}"));
    }
    fs::create_dir_all(&deep).unwrap();
    let there = folder.dir("target");

    rejected(
        session.set_folder(&ana, Some(&there), FolderMode::Move, NOW),
        "nested too deeply",
    );
    assert!(!pf::holds_profile(&there), "nothing is left behind");
    add(session.db(&ana).unwrap(), "Still here");
    assert_eq!(
        session.list().unwrap().active.as_deref(),
        Some(ana.as_str())
    );
    drop(session);
    assert_eq!(
        topics(&pf::db_path(&folder.own_place(&ana))),
        ["Ana's topic", "Still here"]
    );
}

#[test]
fn a_folder_that_holds_a_profile_is_never_overwritten_by_a_move() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let bia = session.create("Bia").unwrap();
    let there = folder.dir("busy");
    session
        .set_folder(&bia, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    let before = fs::read(pf::db_path(&there)).unwrap();
    rejected(
        session.set_folder(&ana, Some(&there), FolderMode::Move, NOW),
        "already used",
    );
    assert_eq!(fs::read(pf::db_path(&there)).unwrap(), before);
    // A folder with a profile that nobody lists is refused too, for a move.
    let stray = folder.dir("stray");
    pf::create_layout(
        &stray,
        &Manifest {
            version: pf::VERSION,
            id: "ffffffffffffffff".into(),
            name: "Stray".into(),
        },
    )
    .unwrap();
    rejected(
        session.set_folder(&ana, Some(&stray), FolderMode::Move, NOW),
        "already holds a profile",
    );
}

#[test]
fn two_profiles_cannot_share_a_folder_or_nest_folders_or_use_the_data_root() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let bia = session.create("Bia").unwrap();
    let there = folder.dir("shared");
    session
        .set_folder(&ana, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    let inside = there.join("inner");
    fs::create_dir_all(&inside).unwrap();
    for target in [&there, &inside, &folder.0] {
        rejected(
            session.set_folder(&bia, Some(target), FolderMode::Use, NOW),
            "already used",
        );
    }
    rejected(
        session.set_folder(
            &bia,
            Some(&folder.own_place(DEFAULT_ID)),
            FolderMode::Move,
            NOW,
        ),
        "already used",
    );
}

#[test]
fn using_a_folder_that_already_holds_a_profile_opens_what_it_holds() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    // A profile made elsewhere, as a copy brought from another computer would be.
    let foreign = folder.dir("foreign");
    let m = Manifest {
        version: pf::VERSION,
        id: "eeeeeeeeeeeeeeee".into(),
        name: "Elsewhere".into(),
    };
    pf::create_layout(&foreign, &m).unwrap();
    add(
        &mut Db::open(&pf::db_path(&foreign)).unwrap(),
        "From elsewhere",
    );

    session
        .set_folder(&ana, Some(&foreign), FolderMode::Use, NOW)
        .unwrap();
    assert_eq!(topics(&pf::db_path(&foreign)), ["From elsewhere"]);
    let names: Vec<String> = session
        .db(&ana)
        .unwrap()
        .topics(NOW)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["From elsewhere"], "the open profile switched to it");
    // Ana's old data was not touched.
    assert_eq!(
        topics(&pf::db_path(&folder.own_place(&ana))),
        ["Ana's topic"]
    );
}

#[test]
fn using_a_folder_that_is_not_a_good_profile_is_refused() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let empty = folder.dir("empty");
    rejected(
        session.set_folder(&ana, Some(&empty), FolderMode::Use, NOW),
        "does not hold a profile",
    );
    let newer = folder.dir("newer");
    pf::create_layout(
        &newer,
        &Manifest {
            version: pf::VERSION,
            id: "dddddddddddddddd".into(),
            name: "N".into(),
        },
    )
    .unwrap();
    let conn = Connection::open(pf::db_path(&newer)).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    rejected(
        session.set_folder(&ana, Some(&newer), FolderMode::Use, NOW),
        "newer version",
    );
    let format = folder.dir("format");
    fs::write(
        format.join("profile.json"),
        br#"{"version":9,"id":"x","name":"y"}"#,
    )
    .unwrap();
    rejected(
        session.set_folder(&ana, Some(&format), FolderMode::Use, NOW),
        "newer version",
    );
    assert_eq!(
        session.list().unwrap().active.as_deref(),
        Some(ana.as_str())
    );
}

#[test]
fn a_profile_open_in_another_copy_of_the_app_cannot_be_moved_or_opened() {
    let folder = Folder::new();
    let (first, ana) = with_ana(&folder);
    // A second copy of the app on the same data: it starts on the default profile.
    let mut second = Session::start(folder.store(), NOW).unwrap();
    let there = folder.dir("away");
    rejected(
        second.set_folder(&ana, Some(&there), FolderMode::Move, NOW),
        "another copy",
    );
    rejected(second.switch(&ana, NOW), "another copy");
    assert!(!pf::holds_profile(&there));
    drop(first);
    second.switch(&ana, NOW).unwrap();
}

#[test]
fn a_profile_whose_folder_is_gone_is_unavailable_and_never_recreated() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let drive = folder.dir("drive");
    let there = drive.join("ana");
    fs::create_dir_all(&there).unwrap();
    session
        .set_folder(&ana, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    session.switch(DEFAULT_ID, NOW).unwrap();
    fs::remove_dir_all(&drive).unwrap();

    let counted = stats(session.files().unwrap());
    let of = |id: &str| counted.iter().find(|s| s.id == id).unwrap();
    assert!(!of(&ana).available && of(&ana).figures.is_none());
    assert!(of(DEFAULT_ID).available);
    rejected(session.switch(&ana, NOW), "is missing");
    assert!(!drive.exists(), "the missing folder was not made again");
    // A start that finds it as the last used one falls back, with a reason.
    drop(session);
    let store = folder.store();
    store.set_default(&ana).unwrap();
    let again = Session::start(store, NOW).unwrap();
    let list = again.list().unwrap();
    assert_eq!(list.active.as_deref(), Some(DEFAULT_ID));
    assert!(list.warning.unwrap().contains("Ana"));
    assert!(!drive.exists());
}

/// The default profile moved to a drive, which is then not connected.
fn default_on_a_missing_drive(folder: &Folder) -> PathBuf {
    let drive = folder.dir("drive");
    let there = drive.join("me");
    fs::create_dir_all(&there).unwrap();
    let mut session = folder.session();
    session
        .set_folder(DEFAULT_ID, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    drop(session);
    fs::remove_dir_all(&drive).unwrap();
    drive
}

#[test]
fn the_app_starts_with_no_profile_open_when_none_can_be_opened() {
    let folder = Folder::new();
    let drive = default_on_a_missing_drive(&folder);

    let mut session = Session::start(folder.store(), NOW).unwrap();
    let list = session.list().unwrap();
    assert_eq!(list.active, None);
    assert!(list.warning.unwrap().contains("Default"));
    assert_eq!(list.profiles.len(), 1);
    // Data calls are refused, with a reason that says no profile is open.
    rejected(session.db(DEFAULT_ID).map(|_| ()), "no profile is open");
    assert!(!drive.exists(), "nothing was made in its place");

    // A new profile can be made and opened, and the missing one stays listed as unavailable.
    let bia = session.create("Bia").unwrap();
    session.switch(&bia, NOW).unwrap();
    assert_eq!(
        session.list().unwrap().active.as_deref(),
        Some(bia.as_str())
    );
    add(session.db(&bia).unwrap(), "Bia's topic");
    let counted = stats(session.files().unwrap());
    assert!(
        !counted
            .iter()
            .find(|s| s.id == DEFAULT_ID)
            .unwrap()
            .available
    );
}

#[test]
fn another_profile_opens_when_the_default_one_cannot() {
    let folder = Folder::new();
    let session = folder.session();
    let ana = session.create("Ana").unwrap();
    drop(session);
    default_on_a_missing_drive(&folder);

    let session = Session::start(folder.store(), NOW).unwrap();
    let list = session.list().unwrap();
    assert_eq!(list.active.as_deref(), Some(ana.as_str()));
    assert!(list.warning.unwrap().contains("Default"));
}

#[test]
fn a_folder_holding_a_copy_of_a_listed_profile_is_refused() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let bia = session.create("Bia").unwrap();
    // A copy of Ana's folder, as a file copied by hand would be.
    let copy = folder.dir("copy-of-ana");
    fs::copy(
        folder.own_place(&ana).join("profile.json"),
        copy.join("profile.json"),
    )
    .unwrap();
    let conn = Connection::open(pf::db_path(&folder.own_place(&ana))).unwrap();
    conn.execute("VACUUM INTO ?1", [pf::db_path(&copy).to_str().unwrap()])
        .unwrap();
    rejected(
        session.set_folder(&bia, Some(&copy), FolderMode::Use, NOW),
        "copy of a profile",
    );
}

#[test]
fn the_old_database_of_a_moved_profile_is_marked_so_an_outside_writer_stops() {
    let folder = Folder::new();
    let (mut session, ana) = with_ana(&folder);
    let there = folder.dir("elsewhere");
    session
        .set_folder(&ana, Some(&there), FolderMode::Move, NOW)
        .unwrap();
    drop(session);
    let old = folder.own_place(&ana);
    let kept = fs::read_dir(&old)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("profile.db.moved-") && !n.ends_with("wal"))
        })
        .expect("the old database is kept");
    let error = Db::open_shared(&kept).err().unwrap().to_string();
    assert!(error.contains("moved"), "{error}");
    // The app itself still opens the kept copy, so nothing is lost to recovery by hand.
    assert!(Db::open(&kept).is_ok());
    // The new place is untouched by the mark and opens for sharing.
    assert!(Db::open_shared(&pf::db_path(&there)).is_ok());
}
