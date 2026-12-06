use std::fs;
use std::path::PathBuf;

use atlas_core::profiles::{DEFAULT_ID, MAX_NAME, Profiles};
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
    assert_eq!(folder.files().len(), 2, "one database and the registry");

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
            "atlas.db.profiles.json".into()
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
