use super::*;
use atlas_core::ImportOptions;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-refresh-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn topics(db: &Path) -> serde_json::Value {
    let stats = profiles::stats(vec![(DEFAULT_ID.into(), db.into())]);
    serde_json::json!(stats)[0].clone()
}

#[test]
fn replaces_changes_with_the_seeds_and_keeps_the_old_database() {
    let dir = scratch("replace");
    let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
    assert!(first.old.is_none());
    let seeded = topics(&first.db);

    let extra =
        r#"{"version":1,"topic":["Extra"],"items":[{"type":"note","title":"Mine","body":"x"}]}"#;
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    Db::open(&first.db)
        .unwrap()
        .import(extra, "app", options, 101)
        .unwrap();
    assert_ne!(topics(&first.db), seeded);

    let again = refresh(dir.join("dev.db"), 100, seed).unwrap();
    assert_eq!(topics(&again.db), seeded);
    assert_ne!(topics(&again.old.unwrap()), seeded);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn leaves_an_open_profile_alone() {
    let dir = scratch("open");
    let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
    let folder = first.db.parent().unwrap();
    let held = profile_folder::lock(folder).unwrap().unwrap();
    let before = fs::read_dir(folder).unwrap().count();
    assert!(refresh(dir.join("dev.db"), 101, seed).is_err());
    assert_eq!(fs::read_dir(folder).unwrap().count(), before);
    drop(held);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_seed_that_fails_changes_nothing() {
    let dir = scratch("bad-seed");
    let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
    let folder = first.db.parent().unwrap();
    let before = fs::read(&first.db).unwrap();
    let files = fs::read_dir(folder).unwrap().count();
    let broken = |staging: &Path, now| {
        seed(staging, now)?;
        Err(Error::Rejected("bad seed".into()))
    };
    assert!(refresh(dir.join("dev.db"), 101, broken).is_err());
    assert_eq!(fs::read(&first.db).unwrap(), before);
    assert_eq!(fs::read_dir(folder).unwrap().count(), files);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_while_another_program_has_the_database_open() {
    let dir = scratch("shared");
    let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
    let other = Db::open_shared(&first.db).unwrap();
    let refused = refresh(dir.join("dev.db"), 101, seed).err().unwrap();
    assert!(refused.to_string().contains("another program"), "{refused}");
    drop(other);
    assert!(refresh(dir.join("dev.db"), 102, seed).is_ok());
    fs::remove_dir_all(dir).unwrap();
}
