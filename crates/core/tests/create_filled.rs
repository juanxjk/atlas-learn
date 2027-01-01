//! A profile made by filling it first: nothing half-made is ever listed.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};

use atlas_core::profiles::{MAX_NAME, Profiles};
use atlas_core::{Error, ImportOptions};
use serde_json::json;

const NOW: i64 = 1_800_000_000;
const OPTIONS: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-filled-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn store(&self) -> Profiles {
        Profiles::new(self.0.join("atlas.db")).unwrap()
    }

    fn folders(&self) -> Vec<String> {
        let root = self.0.join("atlas.profiles");
        let mut names: Vec<String> = fs::read_dir(root)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn payload(topic: &str, key: &str, front: &str) -> String {
    json!({ "version": 1, "topic": [topic], "items": [
        { "type": "card", "key": key, "front": front, "back": "b" }
    ] })
    .to_string()
}

fn names(store: &Profiles) -> Vec<String> {
    store
        .load()
        .unwrap()
        .profiles
        .into_iter()
        .map(|p| p.name)
        .collect()
}

#[test]
fn a_filled_profile_is_listed_with_its_content() {
    let folder = Folder::new();
    let store = folder.store();
    let before = store.load().unwrap().profiles.len();
    let profile = store
        .create_filled("Calculus", |db| {
            db.import(&payload("A", "k1", "f1"), "github", OPTIONS, NOW)?;
            db.import(&payload("B", "k2", "f2"), "github", OPTIONS, NOW)?;
            Ok(())
        })
        .unwrap();
    assert_eq!(profile.name, "Calculus");
    assert_eq!(store.load().unwrap().profiles.len(), before + 1);
    let db = store.open(&profile.id, NOW).unwrap();
    assert_eq!(db.topics(NOW).unwrap().len(), 2);
}

#[test]
fn a_failure_leaves_no_profile_and_no_folder() {
    let folder = Folder::new();
    let store = folder.store();
    store.create("Mine").unwrap();
    let listed = names(&store);
    let folders = folder.folders();
    let failed = store.create_filled("Calculus", |db| {
        db.import(&payload("A", "k1", "f1"), "github", OPTIONS, NOW)?;
        // the same key with other content, in the same topic: refused
        db.import(&payload("A", "k1", "different"), "github", OPTIONS, NOW)?;
        Ok(())
    });
    assert!(matches!(failed, Err(Error::ExistingKeys(_))), "{failed:?}");
    assert_eq!(names(&store), listed);
    assert_eq!(folder.folders(), folders);
}

#[test]
fn a_listed_profile_is_never_deleted_by_a_failed_create() {
    let folder = Folder::new();
    let store = folder.store();
    let mine = store.create("Mine").unwrap();
    let _ = store.create_filled("Mine", |_| Err(Error::Rejected("no".into())));
    assert!(folder.folders().contains(&mine.id));
    assert!(names(&store).contains(&"Mine".to_string()));
}

#[test]
fn a_taken_name_gets_a_number_and_the_manifest_agrees() {
    let folder = Folder::new();
    let store = folder.store();
    store.create("Study").unwrap();
    let two = store.create_filled("study", |_| Ok(())).unwrap();
    let three = store.create_filled("STUDY", |_| Ok(())).unwrap();
    assert_eq!(
        (two.name.as_str(), three.name.as_str()),
        ("study (2)", "STUDY (3)")
    );
    let manifest = fs::read_to_string(
        folder
            .0
            .join("atlas.profiles")
            .join(&two.id)
            .join("profile.json"),
    )
    .unwrap();
    assert!(manifest.contains("study (2)"), "{manifest}");
}

#[test]
fn the_name_is_cut_so_the_suffix_fits() {
    let folder = Folder::new();
    let store = folder.store();
    let long = "n".repeat(MAX_NAME);
    let first = store.create_filled(&long, |_| Ok(())).unwrap();
    let second = store.create_filled(&long, |_| Ok(())).unwrap();
    assert_eq!(first.name.chars().count(), MAX_NAME);
    assert_eq!(second.name.chars().count(), MAX_NAME);
    assert!(second.name.ends_with(" (2)"));
}

#[test]
fn two_creates_of_one_name_at_once_both_succeed_with_different_names() {
    let folder = Folder::new();
    let main = folder.0.join("atlas.db");
    let gate = Arc::new(Barrier::new(4));
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let (main, gate) = (main.clone(), gate.clone());
            std::thread::spawn(move || {
                let store = Profiles::new(main).unwrap();
                gate.wait();
                store.create_filled("Same", |_| Ok(())).unwrap().name
            })
        })
        .collect();
    let mut found: Vec<String> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    found.sort();
    found.dedup();
    assert_eq!(found.len(), 4, "{found:?}");
}

#[test]
fn an_invalid_name_is_refused_before_anything_is_made() {
    let folder = Folder::new();
    let store = folder.store();
    let folders = folder.folders();
    assert!(store.create_filled("two\nlines", |_| Ok(())).is_err());
    assert!(store.create_filled("   ", |_| Ok(())).is_err());
    assert_eq!(folder.folders(), folders);
}

#[test]
fn what_was_imported_as_github_is_not_shipped() {
    let folder = Folder::new();
    let store = folder.store();
    let challenge = json!({ "version": 1, "topic": ["C"], "items": [{
        "type": "challenge", "title": "c", "difficulty": "easy", "prompt": "Return it.",
        "function": "same", "starter": { "lua": "function same(x) end" },
        "tests": [{ "args": [2.0], "expected": 2.0 }]
    }] })
    .to_string();
    let profile = store
        .create_filled("Shared", |db| {
            db.import(&challenge, "github", OPTIONS, NOW)?;
            Ok(())
        })
        .unwrap();
    let db = store.open(&profile.id, NOW).unwrap();
    let list = db.challenges().unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].shipped);
}

#[test]
fn a_half_made_profile_is_not_taken_for_one_later() {
    let folder = Folder::new();
    let store = folder.store();
    store.create("Mine").unwrap();
    let before = names(&store);
    // what a crash in the middle of a fill would leave behind
    let stale = folder
        .0
        .join("atlas.profiles")
        .join(".importing-0123456789abcdef");
    fs::create_dir_all(stale.join("files")).unwrap();
    fs::write(
        stale.join("profile.json"),
        r#"{ "version": 1, "id": "0123456789abcdef", "name": "Half" }"#,
    )
    .unwrap();
    assert_eq!(names(&folder.store()), before);
    // and a fill that works leaves no staging folder
    store.create_filled("Shared", |_| Ok(())).unwrap();
    assert!(
        folder
            .folders()
            .iter()
            .filter(|f| f.starts_with('.'))
            .count()
            == 1,
        "{:?}",
        folder.folders()
    );
}

#[test]
fn a_filled_profile_lets_agents_read_and_not_write() {
    let folder = Folder::new();
    let store = folder.store();
    let profile = store.create_filled("Shared", |_| Ok(())).unwrap();
    let access = store.agents_access(&profile.id).unwrap();
    assert_eq!((access.read, access.write), (true, false));
}
