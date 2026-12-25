use std::fs;
use std::path::PathBuf;

use atlas_core::profiles::{DEFAULT_ID, Figures, FolderMode, MAX_NAME, Profiles, Session, stats};
use atlas_core::study::Prompt;
use atlas_core::{Db, Error, ImportOptions};

const NOW: i64 = 1_800_000_000;
const MINE: &str =
    r#"{"version":1,"topic":["Mine"],"items":[{"type":"card","front":"q","back":"a"}]}"#;

/// A temporary folder, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-test-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn store(&self) -> Profiles {
        Profiles::new(self.0.join("atlas.db")).unwrap()
    }

    fn registry(&self) -> PathBuf {
        self.0.join("atlas.db.profiles.json")
    }

    /// Where a profile's database is in the data root.
    fn profile_db(&self, id: &str) -> PathBuf {
        self.0.join("atlas.profiles").join(id).join("profile.db")
    }

    /// The profile databases that exist, as `<id>/profile.db`.
    fn databases(&self) -> Vec<String> {
        let mut found = Vec::new();
        if let Ok(entries) = fs::read_dir(self.0.join("atlas.profiles")) {
            for entry in entries {
                let id = entry.unwrap().file_name().into_string().unwrap();
                if self.profile_db(&id).is_file() {
                    found.push(format!("{id}/profile.db"));
                }
            }
        }
        found.sort();
        found
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn add(db: &mut Db) {
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(MINE, "test", options, NOW).unwrap();
}

fn topic_names(db: &Db) -> Vec<String> {
    db.topics(NOW)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect()
}

fn names(store: &Profiles) -> Vec<String> {
    let registry = store.load().unwrap();
    registry.profiles.into_iter().map(|p| p.name).collect()
}

#[test]
fn an_existing_database_becomes_the_default_profile_untouched() {
    let folder = Folder::new();
    add(&mut Db::open(&folder.0.join("atlas.db")).unwrap());
    let store = folder.store();

    let registry = store.load().unwrap();
    assert_eq!(registry.default, DEFAULT_ID);
    assert_eq!(names(&store), ["Default"]);
    // Copied into its own folder; the old file stays where it was, untouched.
    assert_eq!(folder.databases(), ["default/profile.db"]);
    assert_eq!(
        topic_names(&Db::open(&folder.0.join("atlas.db")).unwrap()),
        ["Mine"]
    );

    store.create("Ana").unwrap();
    let db = store.open(DEFAULT_ID, NOW).unwrap();
    assert_eq!(topic_names(&db), ["Mine"], "not reseeded or replaced");
}

#[test]
fn profiles_do_not_share_data_and_only_the_default_is_seeded() {
    let folder = Folder::new();
    let store = folder.store();
    let seeded = topic_names(&store.open(DEFAULT_ID, NOW).unwrap());
    assert_eq!(seeded, ["Math", "Programming", "Languages", "Welcome"]);

    let ana = store.create("  Ana  ").unwrap();
    assert_eq!(ana.name, "Ana");
    assert_eq!(store.load().unwrap().default, DEFAULT_ID);
    let mut db = store.open(&ana.id, NOW).unwrap();
    assert!(db.is_empty().unwrap(), "a new profile starts empty");
    add(&mut db);
    drop(db);

    let bia = store.create("Bia").unwrap();
    assert!(store.open(&bia.id, NOW).unwrap().is_empty().unwrap());
    assert_eq!(topic_names(&store.open(&ana.id, NOW).unwrap()), ["Mine"]);
    assert_eq!(topic_names(&store.open(DEFAULT_ID, NOW).unwrap()), seeded);
}

#[test]
fn refuses_bad_names() {
    let folder = Folder::new();
    let store = folder.store();
    let ana = store.create("Ana").unwrap();

    for name in [
        "",
        "   ",
        "a\u{7}b",
        "two\nlines",
        "a\tb",
        &"x".repeat(MAX_NAME + 1),
    ] {
        assert!(
            matches!(store.create(name), Err(Error::Invalid(_))),
            "{name:?}"
        );
        assert!(
            matches!(store.rename(&ana.id, name), Err(Error::Invalid(_))),
            "{name:?}"
        );
    }
    for name in ["ana", " ANA ", "default"] {
        assert!(
            matches!(store.create(name), Err(Error::Rejected(_))),
            "{name:?}"
        );
    }
    assert!(matches!(
        store.rename(DEFAULT_ID, "aNa"),
        Err(Error::Rejected(_))
    ));
    assert_eq!(names(&store), ["Default", "Ana"]);
    assert_eq!(
        fs::read_dir(folder.0.join("atlas.profiles"))
            .unwrap()
            .count(),
        1,
        "one folder, for Ana"
    );

    store.create(&"é".repeat(MAX_NAME)).unwrap();
    // Composed and decomposed forms are the same name.
    store.create("Jos\u{e9}").unwrap();
    assert!(matches!(
        store.create("Jose\u{301}"),
        Err(Error::Rejected(_))
    ));
    store.rename(&ana.id, "ANA").unwrap();
    store.rename(DEFAULT_ID, "Me").unwrap();
    assert_eq!(names(&store)[..2], ["Me", "ANA"]);
}

#[test]
fn names_never_become_file_names() {
    let folder = Folder::new();
    let profile = folder.store().create("../../evil/name").unwrap();
    assert_eq!(profile.id.len(), 16);
    assert!(profile.id.bytes().all(|b| b.is_ascii_hexdigit()));
    let root: Vec<String> = folder
        .files()
        .into_iter()
        .filter(|n| !n.ends_with("-wal") && !n.ends_with("-shm"))
        .collect();
    assert_eq!(root, ["atlas.app.db", "atlas.profiles"]);
    assert_eq!(folder.databases(), [format!("{}/profile.db", profile.id)]);
}

/// An old layout: the default database, one more profile, and a registry that may be spoiled.
fn old_layout(registry: Option<&str>) -> (Folder, String) {
    let folder = Folder::new();
    add(&mut Db::open(&folder.0.join("atlas.db")).unwrap());
    let id = "0123456789abcdef".to_string();
    add(&mut Db::open(&folder.0.join(format!("atlas.db.profile-{id}.db"))).unwrap());
    if let Some(text) = registry {
        fs::write(folder.registry(), text).unwrap();
    }
    (folder, id)
}

#[test]
fn migration_rebuilds_a_missing_or_damaged_registry_from_the_files() {
    for damaged in [
        None,
        Some(""),
        Some("{\"version\":1,"),
        Some("[1,2]"),
        Some("{\"version\":1}"),
    ] {
        let (folder, id) = old_layout(damaged);
        let store = folder.store();
        assert_eq!(
            names(&store),
            ["Default", "Recovered profile 1"],
            "{damaged:?}"
        );
        assert_eq!(topic_names(&store.open(&id, NOW).unwrap()), ["Mine"]);
        // The old registry, spoiled or not, is left as it was.
        if let Some(text) = damaged {
            assert_eq!(fs::read_to_string(folder.registry()).unwrap(), text);
        }
    }
}

#[test]
fn migration_copies_every_profile_and_leaves_the_old_files_alone() {
    let (folder, id) = old_layout(Some(
        r#"{"version":1,"current":"0123456789abcdef","profiles":[
            {"id":"default","name":"Me"},{"id":"0123456789abcdef","name":"Ana"}]}"#,
    ));
    let store = folder.store();
    assert_eq!(names(&store), ["Me", "Ana"]);
    assert_eq!(store.load().unwrap().default, id);
    assert_eq!(folder.databases().len(), 2);
    assert!(folder.0.join("atlas.db.profiles.json.migrated").is_file());
    assert!(folder.registry().is_file(), "the old registry stays");
    // Each folder has its manifest and files folder.
    for p in ["default", id.as_str()] {
        let dir = folder.0.join("atlas.profiles").join(p);
        assert!(dir.join("profile.json").is_file() && dir.join("files").is_dir());
    }
    assert_eq!(
        topic_names(&Db::open(&folder.0.join("atlas.db")).unwrap()),
        ["Mine"]
    );
    // Run again: nothing is migrated twice.
    let before = folder.databases();
    assert_eq!(names(&folder.store()), ["Me", "Ana"]);
    assert_eq!(folder.databases(), before);
}

#[test]
fn migration_runs_once_even_when_two_copies_start_together() {
    let (folder, _) = old_layout(None);
    let opens: Vec<_> = (0..4)
        .map(|_| {
            let main = folder.0.join("atlas.db");
            std::thread::spawn(move || Profiles::new(main).unwrap().load().unwrap().profiles.len())
        })
        .collect();
    for open in opens {
        assert_eq!(open.join().unwrap(), 2);
    }
    assert_eq!(folder.databases().len(), 2);
}

#[test]
fn a_profile_that_cannot_be_copied_is_reported_and_the_others_still_move() {
    let folder = Folder::new();
    add(&mut Db::open(&folder.0.join("atlas.db")).unwrap());
    fs::write(
        folder.0.join("atlas.db.profile-0123456789abcdef.db"),
        b"junk",
    )
    .unwrap();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let list = session.list().unwrap();
    assert_eq!(list.profiles.len(), 1);
    assert!(list.warning.unwrap().contains("could not be moved"));
    assert_eq!(topic_names(session.db(DEFAULT_ID).unwrap()), ["Mine"]);
    assert_eq!(
        fs::read(folder.0.join("atlas.db.profile-0123456789abcdef.db")).unwrap(),
        b"junk",
        "its file is where it was"
    );
}

#[test]
fn ignores_tampered_ids_and_repairs_names() {
    let folder = Folder::new();
    let store = folder.store();
    fs::write(
        folder.registry(),
        r#"{"version":1,"current":"../outside","profiles":[
            {"id":"../outside","name":"Out"},
            {"id":"0123456789ABCDEF","name":"Upper"},
            {"id":"0123456789abcdef","name":"Default"},
            {"id":"0123456789abcdef","name":"Twice"}]}"#,
    )
    .unwrap();
    let registry = store.load().unwrap();
    let listed: Vec<(&str, &str)> = registry
        .profiles
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (DEFAULT_ID, "Default"),
            ("0123456789abcdef", "Recovered profile 1")
        ]
    );
    assert_eq!(registry.default, DEFAULT_ID);
    assert!(matches!(
        store.open("../outside", NOW),
        Err(Error::Rejected(_))
    ));
    assert!(matches!(
        store.set_default("../outside"),
        Err(Error::Rejected(_))
    ));
}

#[test]
fn does_not_replace_a_missing_database_or_a_newer_list() {
    let folder = Folder::new();
    let store = folder.store();
    let ana = store.create("Ana").unwrap();
    let file = folder.profile_db(&ana.id);
    fs::remove_file(&file).unwrap();
    assert!(matches!(store.open(&ana.id, NOW), Err(Error::Rejected(_))));
    assert!(!file.exists());

    let app = folder.0.join("atlas.app.db");
    let conn = rusqlite::Connection::open(&app).unwrap();
    conn.pragma_update(None, "user_version", 9).unwrap();
    drop(conn);
    let size = fs::metadata(&app).unwrap().len();
    assert!(matches!(store.load(), Err(Error::Rejected(_))));
    assert!(matches!(store.create("Bia"), Err(Error::Rejected(_))));
    assert_eq!(fs::metadata(&app).unwrap().len(), size);
}

#[test]
fn keeps_everything_beside_the_file_it_was_given() {
    // What ATLAS_LEARN_DB does: two files in one folder keep separate profiles.
    let folder = Folder::new();
    let one = Profiles::new(folder.0.join("one.db")).unwrap();
    let two = Profiles::new(folder.0.join("two.db")).unwrap();
    one.create("Ana").unwrap();
    assert_eq!(names(&two), ["Default"]);
    let files = folder.files();
    assert!(files.iter().any(|f| f.starts_with("one.")));
    assert!(
        files
            .iter()
            .all(|f| f.starts_with("one.") || f.starts_with("two.")),
        "{files:?}"
    );

    for bad in ["", ":memory:", "folder/.."] {
        assert!(Profiles::new(bad.into()).is_err(), "{bad:?}");
    }
}

#[test]
fn refuses_calls_made_for_a_profile_that_is_no_longer_open() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    assert_eq!(session.list().unwrap().active.as_deref(), Some(DEFAULT_ID));
    assert!(matches!(session.db(&ana), Err(Error::Rejected(_))));

    // Both profiles hold a card with the same id.
    session.switch(&ana, NOW).unwrap();
    add(session.db(&ana).unwrap());
    let topic = session.db(&ana).unwrap().topics(NOW).unwrap()[0].id;
    let Prompt::Card { id, .. } = session.db(&ana).unwrap().drill(topic, NOW).unwrap()[0] else {
        panic!("expected a card");
    };
    session.switch(DEFAULT_ID, NOW).unwrap();
    add(session.db(DEFAULT_ID).unwrap());
    let late = session
        .db(&ana)
        .and_then(|db| db.answer_card(id, true, 5, NOW));
    assert!(matches!(late, Err(Error::Rejected(_))));

    session.switch(&ana, NOW).unwrap();
    let queue = session.db(&ana).unwrap().drill(topic, NOW).unwrap();
    assert_eq!(
        queue.len(),
        1,
        "the late answer changed nothing here either"
    );
}

#[test]
fn opens_the_default_profile_and_falls_back_when_it_cannot() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    assert!(session.switch("0000000000000000", NOW).is_err());
    assert_eq!(
        session.list().unwrap().active.as_deref(),
        Some(ana.as_str())
    );
    // Switching during a session does not change which profile opens at start.
    assert_eq!(session.list().unwrap().default, DEFAULT_ID);
    drop(session);
    folder.store().set_default(&ana).unwrap();

    let again = Session::start(folder.store(), NOW).unwrap();
    assert_eq!(again.list().unwrap().active.as_deref(), Some(ana.as_str()));
    drop(again);

    fs::remove_file(folder.profile_db(&ana)).unwrap();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let list = session.list().unwrap();
    assert_eq!(list.active.as_deref(), Some(DEFAULT_ID));
    assert!(list.warning.unwrap().contains("Ana"));
    assert!(session.switch(&ana, NOW).is_err());
    assert_eq!(session.list().unwrap().active.as_deref(), Some(DEFAULT_ID));
    session.switch(DEFAULT_ID, NOW).unwrap();
    assert_eq!(session.list().unwrap().warning, None);
    assert_eq!(
        folder.store().load().unwrap().default,
        ana,
        "tried again next time"
    );
}

#[test]
fn a_first_start_creates_the_data_folder_and_seeds_the_default_profile() {
    let folder = Folder::new();
    let data = folder.0.join("not-yet").join("atlas-learn");
    let store = Profiles::new(data.join("atlas.db")).unwrap();
    let mut session = Session::start(store, NOW).unwrap();
    let list = session.list().unwrap();
    assert_eq!(
        (list.active.as_deref(), list.warning),
        (Some(DEFAULT_ID), None)
    );
    assert!(!session.db(DEFAULT_ID).unwrap().is_empty().unwrap());
    assert!(data.join("atlas.profiles/default/profile.db").is_file());
}

#[test]
fn figures_describe_each_profile_without_changing_it() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    let db = session.db(&ana).unwrap();
    add(db);
    let card = match db
        .drill(db.topics(NOW).unwrap()[0].id, NOW)
        .unwrap()
        .remove(0)
    {
        Prompt::Card { id, .. } => id,
        other => panic!("{other:?}"),
    };
    db.answer_card(card, true, 900, NOW + 60).unwrap();
    session.switch(DEFAULT_ID, NOW).unwrap();
    let bo = session.create("Bo").unwrap();

    let files = folder.databases();
    let counted = stats(session.files().unwrap());
    let of = |id: &str| {
        counted
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .figures
            .as_ref()
    };
    assert_eq!(
        of(&ana),
        Some(&Figures {
            topics: 1,
            cards: 1,
            last_studied: Some(NOW + 60),
            ..Figures::default()
        })
    );
    assert_eq!(of(&bo), Some(&Figures::default()));
    assert!(of(DEFAULT_ID).unwrap().questions > 0);
    // No database appears or goes.
    assert_eq!(folder.databases(), files);
}

#[test]
fn a_missing_damaged_or_empty_profile_has_no_figures_and_is_left_alone() {
    let folder = Folder::new();
    let session = Session::start(folder.store(), NOW).unwrap();
    let ids: Vec<String> = ["Gone", "Damaged", "Empty"]
        .iter()
        .map(|name| session.create(name).unwrap())
        .collect();
    let path = |id: &str| folder.profile_db(id);
    fs::remove_file(path(&ids[0])).unwrap();
    fs::write(path(&ids[1]), b"not a database").unwrap();
    // An empty file has schema version 0: it must not be given tables.
    fs::write(path(&ids[2]), b"").unwrap();

    let counted = stats(session.files().unwrap());
    for id in &ids[1..] {
        assert!(counted.iter().any(|s| &s.id == id && s.figures.is_none()));
    }
    // A missing file is still listed.
    assert!(
        counted
            .iter()
            .any(|s| s.id == ids[0] && s.figures.is_none())
    );
    assert!(counted[0].figures.is_some());
    assert!(!path(&ids[0]).exists());
    assert_eq!(fs::read(path(&ids[1])).unwrap(), b"not a database");
    assert_eq!(fs::read(path(&ids[2])).unwrap(), b"");
}

#[test]
fn losing_the_app_database_keeps_what_was_done_since_the_migration() {
    let (folder, old_id) = old_layout(None);
    let mut session = Session::start(folder.store(), NOW).unwrap();
    // Work done after the migration: in the default profile, and a profile made since.
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    session
        .db(DEFAULT_ID)
        .unwrap()
        .import(
            r#"{"version":1,"topic":["Newer"],"items":[{"type":"card","front":"q","back":"a"}]}"#,
            "test",
            options,
            NOW,
        )
        .unwrap();
    let bia = session.create("Bia").unwrap();
    session.switch(&bia, NOW).unwrap();
    add(session.db(&bia).unwrap());
    drop(session);

    // The app database is lost (a developer deleting it, a bad restore).
    for name in ["atlas.app.db", "atlas.app.db-wal", "atlas.app.db-shm"] {
        let _ = fs::remove_file(folder.0.join(name));
    }
    let store = folder.store();
    assert_eq!(names(&store), ["Default", "Recovered profile 1", "Bia"]);
    let default = topic_names(&store.open(DEFAULT_ID, NOW).unwrap());
    assert!(default.contains(&"Newer".to_string()), "{default:?}");
    assert_eq!(topic_names(&store.open(&bia, NOW).unwrap()), ["Mine"]);
    assert_eq!(topic_names(&store.open(&old_id, NOW).unwrap()), ["Mine"]);
    for id in [DEFAULT_ID, bia.as_str(), old_id.as_str()] {
        let access = store.agents_access(id).unwrap();
        assert_eq!((access.read, access.write), (false, false), "{id}");
    }
    // Nothing was deleted or set aside.
    let strays: Vec<_> = fs::read_dir(folder.0.join("atlas.profiles").join("default"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains(".moved-"))
        .collect();
    assert!(strays.is_empty(), "{strays:?}");
}

/// A folder that can no longer be adopted is copied again from the old file: agents stay shut out.
#[test]
fn a_profile_copied_again_after_losing_the_app_database_gets_no_agent_access() {
    let (folder, old_id) = old_layout(None);
    let store = folder.store();
    names(&store);
    let first = store.agents_access(&old_id).unwrap();
    assert_eq!((first.read, first.write), (true, true));
    for name in ["atlas.app.db", "atlas.app.db-wal", "atlas.app.db-shm"] {
        let _ = fs::remove_file(folder.0.join(name));
    }
    fs::write(folder.profile_db(&old_id), b"not a database").unwrap();
    let access = folder.store().agents_access(&old_id).unwrap();
    assert_eq!((access.read, access.write), (false, false));
}

/// The default profile moved out of the data root leaves a folder there with no profile in it.
#[test]
fn a_moved_default_profile_and_a_lost_app_database_give_no_agent_access() {
    for old in [false, true] {
        let folder = Folder::new();
        if old {
            add(&mut Db::open(&folder.0.join("atlas.db")).unwrap());
        }
        let there = folder.0.join("elsewhere");
        fs::create_dir_all(&there).unwrap();
        let mut session = Session::start(folder.store(), NOW).unwrap();
        session
            .set_folder(DEFAULT_ID, Some(&there), FolderMode::Move, NOW)
            .unwrap();
        drop(session);
        assert!(!folder.profile_db(DEFAULT_ID).exists());
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(folder.0.join(format!("atlas.app.db{suffix}")));
        }
        let access = folder.store().agents_access(DEFAULT_ID).unwrap();
        assert_eq!((access.read, access.write), (false, false), "old: {old}");
    }
}

#[test]
fn the_default_profile_is_chosen_and_never_changed_by_switching() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    assert_eq!(session.list().unwrap().default, DEFAULT_ID);
    session.set_default(&ana).unwrap();
    assert_eq!(session.list().unwrap().default, ana);
    rejected_text(session.set_default("0000000000000000"), "does not exist");
    drop(session);
    let session = Session::start(folder.store(), NOW).unwrap();
    assert_eq!(
        session.list().unwrap().active.as_deref(),
        Some(ana.as_str())
    );
}

#[test]
fn a_profile_can_be_made_in_a_folder_of_the_users_choice() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let there = folder.0.join("my-profile");
    fs::create_dir_all(&there).unwrap();
    fs::write(there.join("notes.txt"), b"mine").unwrap();
    let id = session.create_in("Elsewhere", &there).unwrap();
    session.switch(&id, NOW).unwrap();
    add(session.db(&id).unwrap());
    drop(session);
    assert_eq!(
        topic_names(&Db::open(&there.join("profile.db")).unwrap()),
        ["Mine"]
    );
    assert_eq!(fs::read(there.join("notes.txt")).unwrap(), b"mine");
    let listed = folder.store().load().unwrap();
    let p = listed.profiles.iter().find(|p| p.id == id).unwrap();
    assert_eq!(p.folder.as_deref(), there.canonicalize().unwrap().to_str());
    assert_eq!(p.location, p.folder.clone().unwrap());

    // A folder that already holds a profile, or is used by another, is refused and left alone.
    let store = folder.store();
    rejected_text(store.create_in("Again", &there).map(|_| ()), "already used");
    assert!(there.join("profile.db").is_file() && there.join("profile.json").is_file());
    // A profile nobody lists, or the folder that holds the data root, is refused as well.
    let stray = folder.0.join("stray");
    atlas_core::profile_folder::create_layout(
        &stray,
        &atlas_core::profile_folder::Manifest {
            version: atlas_core::profile_folder::VERSION,
            id: "dddddddddddddddd".into(),
            name: "Stray".into(),
        },
    )
    .unwrap();
    rejected_text(
        store.create_in("Next", &stray).map(|_| ()),
        "already holds a profile",
    );
    assert!(stray.join("profile.json").is_file(), "left alone");
    rejected_text(
        store.create_in("Wide", &folder.0).map(|_| ()),
        "already used",
    );
    let plain = folder.0.join("plain");
    fs::create_dir_all(&plain).unwrap();
    assert!(store.create_in("Ana", &plain).is_ok());
    let plain2 = folder.0.join("plain2");
    fs::create_dir_all(&plain2).unwrap();
    rejected_text(
        store.create_in("ana", &plain2).map(|_| ()),
        "already exists",
    );
    assert!(!plain.join("files").read_dir().unwrap().any(|_| true));
}

#[test]
fn a_failed_create_in_a_folder_leaves_what_was_there() {
    let folder = Folder::new();
    let store = folder.store();
    let there = folder.0.join("busy");
    fs::create_dir_all(there.join("files")).unwrap();
    fs::write(there.join("files/keep.txt"), b"k").unwrap();
    store.create("Taken").unwrap();
    rejected_text(
        store.create_in("taken", &there).map(|_| ()),
        "already exists",
    );
    assert_eq!(fs::read(there.join("files/keep.txt")).unwrap(), b"k");
    assert!(!there.join("profile.db").exists() && !there.join("profile.json").exists());
}

#[test]
fn a_folder_that_holds_a_profile_is_added_with_its_name_and_a_taken_id_is_replaced() {
    let folder = Folder::new();
    let session = Session::start(folder.store(), NOW).unwrap();
    // A profile made elsewhere, as another computer would have.
    let theirs = folder.0.join("theirs");
    let m = atlas_core::profile_folder::Manifest {
        version: atlas_core::profile_folder::VERSION,
        id: "eeeeeeeeeeeeeeee".into(),
        name: "Brought".into(),
    };
    atlas_core::profile_folder::create_layout(&theirs, &m).unwrap();
    add(&mut Db::open(&theirs.join("profile.db")).unwrap());

    let id = session.add_folder(&theirs).unwrap();
    assert_eq!(id, "eeeeeeeeeeeeeeee");
    let store = folder.store();
    assert!(names(&store).contains(&"Brought".to_string()));
    rejected_text(session.add_folder(&theirs).map(|_| ()), "already used");

    // A copy by hand carries a taken id: it becomes a profile of its own with a new id.
    let copy = folder.0.join("copy");
    fs::create_dir_all(&copy).unwrap();
    for name in ["profile.json", "profile.db"] {
        fs::copy(theirs.join(name), copy.join(name)).unwrap();
    }
    let copied = session.add_folder(&copy).unwrap();
    assert_ne!(copied, id);
    let manifest = atlas_core::profile_folder::read_manifest(&copy)
        .unwrap()
        .unwrap();
    assert_eq!(manifest.id, copied);
    assert!(names(&store).contains(&"Recovered profile 1".to_string()));
    // Not a profile at all.
    let empty = folder.0.join("empty");
    fs::create_dir_all(&empty).unwrap();
    rejected_text(
        session.add_folder(&empty).map(|_| ()),
        "does not hold a profile",
    );
}

#[test]
fn a_profile_is_taken_off_the_list_without_touching_its_files() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    let bia = session.create("Bia").unwrap();
    session.set_default(&bia).unwrap();
    session.switch(&ana, NOW).unwrap();
    rejected_text(session.forget(&ana), "is open");
    let db = folder.profile_db(&bia);
    assert!(db.is_file());
    session.forget(&bia).unwrap();
    assert!(db.is_file(), "its files stay");
    let list = session.list().unwrap();
    assert!(list.profiles.iter().all(|p| p.id != bia));
    assert_eq!(
        list.default, DEFAULT_ID,
        "the default moved to a profile that is left"
    );
    // The last one stays.
    session.switch(DEFAULT_ID, NOW).unwrap();
    session.forget(&ana).unwrap();
    rejected_text(session.forget(DEFAULT_ID), "is open");
}

fn rejected_text(result: atlas_core::Result<()>, part: &str) {
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(part),
        "{message:?} should mention {part:?}"
    );
}

#[test]
fn a_profile_removed_from_the_list_in_the_apps_own_place_can_be_opened_again() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    add(session.db(&ana).unwrap());
    session.switch(DEFAULT_ID, NOW).unwrap();
    session.forget(&ana).unwrap();
    let place = folder.0.join("atlas.profiles").join(&ana);
    assert!(place.join("profile.db").is_file(), "the files stay");

    let again = session.add_folder(&place).unwrap();
    assert_eq!(again, ana, "the same profile, in the same place");
    let listed = folder.store().load().unwrap();
    let p = listed.profiles.iter().find(|p| p.id == ana).unwrap();
    assert_eq!(p.folder, None);
    session.switch(&ana, NOW).unwrap();
    assert_eq!(topic_names(session.db(&ana).unwrap()), ["Mine"]);
}

#[test]
fn the_session_notices_a_write_by_another_program_and_not_its_own() {
    let dir = std::env::temp_dir().join(format!("atlas-outside-{:x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = Profiles::new(dir.join("atlas.db")).unwrap();
    let mut session = Session::start(store, 100).unwrap();
    let id = session.create("Ana").unwrap();
    session.switch(&id, 100).unwrap();
    let before = session.data_version().unwrap();
    assert_eq!(before.0, id);

    let options = atlas_core::ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    let card = r#"{"version":1,"topic":["T"],"items":[{"type":"card","front":"f","back":"b"}]}"#;
    session
        .db(&id)
        .unwrap()
        .import(card, "app", options, 100)
        .unwrap();
    assert_eq!(
        session.data_version().unwrap(),
        before,
        "its own write is not news"
    );

    let store = Profiles::new(dir.join("atlas.db")).unwrap();
    let found = store.resolve_shared(Some(&id)).unwrap();
    let mut outside = atlas_core::Db::open_shared(&found.db).unwrap();
    let other = card.replace("\"T\"", "\"Other\"");
    outside.import(&other, "mcp:test", options, 101).unwrap();
    assert_ne!(session.data_version().unwrap(), before);
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn agent_switches_default_on_for_old_profiles_and_write_off_for_new_ones() {
    let dir = Folder::new();
    add(&mut Db::open(&dir.0.join("atlas.db")).unwrap());
    let session = Session::start(dir.store(), NOW).unwrap();
    // The profile that was there before the switches keeps working as it did.
    let old = session.agents_access(DEFAULT_ID).unwrap();
    assert!(old.read && old.write);
    let made = session.create("Ana").unwrap();
    let new = session.agents_access(&made).unwrap();
    assert!(new.read && !new.write, "{new:?}");

    // Each switch is set on its own, per profile, and the server sees it.
    session
        .set_agents_access(&made, Some(false), Some(true))
        .unwrap();
    let again = session.agents_access(&made).unwrap();
    assert!(!again.read && again.write);
    assert!(session.agents_access(DEFAULT_ID).unwrap().write);
    session.set_agents_access(&made, None, Some(false)).unwrap();
    let kept = session.agents_access(&made).unwrap();
    assert!(!kept.read && !kept.write, "None leaves a switch alone");
    let shared = dir.store().resolve_shared(Some(&made)).unwrap();
    assert_eq!(shared.access, kept);

    assert!(
        session
            .set_agents_access("0000000000000000", Some(true), None)
            .is_err()
    );
    // A profile taken off the list and added back starts over as a new one.
    session.forget(&made).unwrap();
    assert!(session.agents_access(&made).unwrap().write);
}

fn default_access(store: Profiles) -> (bool, bool) {
    let session = Session::start(store, NOW).unwrap();
    let access = session.agents_access(DEFAULT_ID).unwrap();
    (access.read, access.write)
}

#[test]
fn a_new_install_starts_with_agent_writing_off_until_the_user_turns_it_on() {
    let folder = Folder::new();
    assert_eq!(default_access(folder.store()), (true, false));
    // Seen the same way by a program beside the app, and kept at the next start.
    let shared = folder.store().resolve_shared(None).unwrap();
    assert!(shared.id == DEFAULT_ID && !shared.access.write);
    assert_eq!(default_access(folder.store()), (true, false));

    let session = Session::start(folder.store(), NOW).unwrap();
    session
        .set_agents_access(DEFAULT_ID, None, Some(true))
        .unwrap();
    drop(session);
    assert_eq!(default_access(folder.store()), (true, true));
}

#[test]
fn a_new_install_stays_off_when_copies_start_together_or_the_first_start_is_cut_short() {
    let folder = Folder::new();
    let opens: Vec<_> = (0..4)
        .map(|_| {
            let main = folder.0.join("atlas.db");
            std::thread::spawn(move || Profiles::new(main).unwrap().load().unwrap())
        })
        .collect();
    for open in opens {
        open.join().unwrap();
    }
    assert_eq!(default_access(folder.store()), (true, false));

    // The app database exists, but the first start never committed anything into it.
    let folder = Folder::new();
    folder.store().load().unwrap();
    rusqlite::Connection::open(folder.0.join("atlas.app.db"))
        .unwrap()
        .execute_batch("DELETE FROM profile; DELETE FROM meta")
        .unwrap();
    assert_eq!(default_access(folder.store()), (true, false));
}

#[test]
fn a_default_profile_from_before_keeps_agent_writing_on() {
    // An old database.
    let folder = Folder::new();
    add(&mut Db::open(&folder.0.join("atlas.db")).unwrap());
    assert_eq!(default_access(folder.store()), (true, true));

    // An old registry, even a damaged one.
    let folder = Folder::new();
    fs::write(folder.registry(), "not json").unwrap();
    assert_eq!(default_access(folder.store()), (true, true));

    // An old database of another profile.
    let folder = Folder::new();
    add(&mut Db::open(&folder.0.join("atlas.db.profile-0123456789abcdef.db")).unwrap());
    assert_eq!(default_access(folder.store()), (true, true));

    // An app database with nothing stored for it, as earlier builds left it.
    let folder = Folder::new();
    default_access(folder.store());
    rusqlite::Connection::open(folder.0.join("atlas.app.db"))
        .unwrap()
        .execute("DELETE FROM meta WHERE key LIKE 'agents_%'", [])
        .unwrap();
    assert_eq!(default_access(folder.store()), (true, true));

    // A lost app database: the default profile's folder is adopted, with agents shut out.
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(folder.0.join(format!("atlas.app.db{suffix}")));
    }
    assert!(folder.profile_db(DEFAULT_ID).is_file());
    assert_eq!(default_access(folder.store()), (false, false));
}

/// With the app database and the data root both gone, only the old database says a profile was
/// here, so the mark left by the import is what keeps agents out.
#[test]
fn only_the_old_database_left_after_an_import_gives_agents_no_access() {
    let folder = Folder::new();
    add(&mut Db::open(&folder.0.join("atlas.db")).unwrap());
    let first = folder.store().agents_access(DEFAULT_ID).unwrap();
    assert_eq!((first.read, first.write), (true, true));
    for name in ["atlas.app.db", "atlas.app.db-wal", "atlas.app.db-shm"] {
        let _ = fs::remove_file(folder.0.join(name));
    }
    fs::remove_dir_all(folder.0.join("atlas.profiles")).unwrap();
    let access = folder.store().agents_access(DEFAULT_ID).unwrap();
    assert_eq!((access.read, access.write), (false, false));
}
