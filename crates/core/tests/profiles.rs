use std::fs;
use std::path::PathBuf;

use atlas_core::profiles::{DEFAULT_ID, Figures, MAX_NAME, Profiles, Session, stats};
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
    assert_eq!(registry.current, DEFAULT_ID);
    assert_eq!(names(&store), ["Default"]);
    assert_eq!(folder.files(), ["atlas.db"], "reading writes nothing");

    store.create("Ana").unwrap();
    let db = store.open(DEFAULT_ID, NOW).unwrap();
    assert_eq!(topic_names(&db), ["Mine"], "not reseeded or replaced");
}

#[test]
fn profiles_do_not_share_data_and_only_the_default_is_seeded() {
    let folder = Folder::new();
    let store = folder.store();
    let seeded = topic_names(&store.open(DEFAULT_ID, NOW).unwrap());
    assert_eq!(seeded, ["Math", "Programming"]);

    let ana = store.create("  Ana  ").unwrap();
    assert_eq!(ana.name, "Ana");
    assert_eq!(store.load().unwrap().current, DEFAULT_ID);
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
        folder.files().len(),
        3,
        "one database, the registry and its lock"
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
    assert_eq!(
        folder.files(),
        [
            format!("atlas.db.profile-{}.db", profile.id),
            "atlas.db.profiles.json".into(),
            "atlas.db.profiles.lock".into()
        ]
    );
}

#[test]
fn rebuilds_a_missing_or_damaged_registry_from_the_files() {
    let folder = Folder::new();
    let store = folder.store();
    let ana = store.create("Ana").unwrap();
    add(&mut store.open(&ana.id, NOW).unwrap());
    store.set_current(&ana.id).unwrap();

    fs::remove_file(folder.registry()).unwrap();
    assert_eq!(names(&store), ["Default", "Recovered profile 1"]);
    assert_eq!(topic_names(&store.open(&ana.id, NOW).unwrap()), ["Mine"]);

    for damaged in ["", "{\"version\":1,", "[1,2]", "{\"version\":1}"] {
        fs::write(folder.registry(), damaged).unwrap();
        assert_eq!(
            names(&store),
            ["Default", "Recovered profile 1"],
            "{damaged}"
        );
    }
    store.rename(&ana.id, "Ana").unwrap();
    let aside = folder.0.join("atlas.db.profiles.damaged-1.json");
    assert_eq!(fs::read_to_string(aside).unwrap(), "{\"version\":1}");
    assert_eq!(names(&store), ["Default", "Ana"]);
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
    assert_eq!(registry.current, DEFAULT_ID);
    assert!(matches!(
        store.open("../outside", NOW),
        Err(Error::Rejected(_))
    ));
    assert!(matches!(
        store.set_current("../outside"),
        Err(Error::Rejected(_))
    ));
}

#[test]
fn does_not_replace_a_missing_database_or_a_newer_registry() {
    let folder = Folder::new();
    let store = folder.store();
    let ana = store.create("Ana").unwrap();
    let file = folder.0.join(format!("atlas.db.profile-{}.db", ana.id));
    fs::remove_file(&file).unwrap();
    assert!(matches!(store.open(&ana.id, NOW), Err(Error::Rejected(_))));
    assert!(!file.exists());

    let newer = r#"{"version":2,"people":[]}"#;
    fs::write(folder.registry(), newer).unwrap();
    assert!(matches!(store.load(), Err(Error::Rejected(_))));
    assert!(matches!(store.create("Bia"), Err(Error::Rejected(_))));
    assert_eq!(fs::read_to_string(folder.registry()).unwrap(), newer);
}

#[test]
fn keeps_everything_beside_the_file_it_was_given() {
    // What ATLAS_LEARN_DB does: two files in one folder keep separate profiles.
    let folder = Folder::new();
    let one = Profiles::new(folder.0.join("one.db")).unwrap();
    let two = Profiles::new(folder.0.join("two.db")).unwrap();
    one.create("Ana").unwrap();
    assert_eq!(names(&two), ["Default"]);
    assert!(folder.files().iter().all(|f| f.starts_with("one.db.")));

    for bad in ["", ":memory:", "folder/.."] {
        assert!(Profiles::new(bad.into()).is_err(), "{bad:?}");
    }
}

#[test]
fn refuses_calls_made_for_a_profile_that_is_no_longer_open() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    assert_eq!(session.list().unwrap().active, DEFAULT_ID);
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
fn opens_the_last_used_profile_and_falls_back_when_it_cannot() {
    let folder = Folder::new();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let ana = session.create("Ana").unwrap();
    session.switch(&ana, NOW).unwrap();
    assert!(session.switch("0000000000000000", NOW).is_err());
    assert_eq!(session.list().unwrap().active, ana);
    drop(session);

    let again = Session::start(folder.store(), NOW).unwrap();
    assert_eq!(again.list().unwrap().active, ana);
    drop(again);

    fs::remove_file(folder.0.join(format!("atlas.db.profile-{ana}.db"))).unwrap();
    let mut session = Session::start(folder.store(), NOW).unwrap();
    let list = session.list().unwrap();
    assert_eq!(list.active, DEFAULT_ID);
    assert!(list.warning.unwrap().contains("Ana"));
    assert!(session.switch(&ana, NOW).is_err());
    assert_eq!(session.list().unwrap().active, DEFAULT_ID);
    session.switch(DEFAULT_ID, NOW).unwrap();
    assert_eq!(session.list().unwrap().warning, None);
    assert_eq!(
        folder.store().load().unwrap().current,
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
    assert_eq!((list.active.as_str(), list.warning), (DEFAULT_ID, None));
    assert!(!session.db(DEFAULT_ID).unwrap().is_empty().unwrap());
    assert!(data.join("atlas.db").is_file());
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

    let files = folder.files();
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
    // SQLite may keep its own -wal and -shm files; no database appears or goes.
    let databases = |names: Vec<String>| {
        let mut names = names;
        names.retain(|n| !n.ends_with("-wal") && !n.ends_with("-shm"));
        names
    };
    assert_eq!(databases(folder.files()), databases(files));
}

#[test]
fn a_missing_damaged_or_empty_profile_has_no_figures_and_is_left_alone() {
    let folder = Folder::new();
    let session = Session::start(folder.store(), NOW).unwrap();
    let ids: Vec<String> = ["Gone", "Damaged", "Empty"]
        .iter()
        .map(|name| session.create(name).unwrap())
        .collect();
    let path = |id: &str| folder.0.join(format!("atlas.db.profile-{id}.db"));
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
