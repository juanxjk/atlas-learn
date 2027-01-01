//! A backup made and restored, as a folder and as a zip.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use atlas_archive::{pack, pack_until, unpack};
use atlas_core::backup::{CANCELLED, Limits, Stop, Unpacked};
use atlas_core::profiles::Profiles;
use atlas_core::{Db, ImportOptions};
use rusqlite::Connection;
use serde_json::json;

const NOW: i64 = 1_800_000_000;

/// A data root with one profile, and a folder to back up into.
struct Fixture {
    base: PathBuf,
    store: Profiles,
    id: String,
    out: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

impl Fixture {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!("atlas-zip-{:016x}", rand::random::<u64>()));
        fs::create_dir_all(base.join("out")).unwrap();
        let base = fs::canonicalize(base).unwrap();
        let store = Profiles::new(base.join("data/atlas.db")).unwrap();
        let id = store.create("Work").unwrap().id;
        Self {
            out: base.join("out"),
            base,
            store,
            id,
        }
    }

    fn database(&self) -> PathBuf {
        self.base
            .join("data/atlas.profiles")
            .join(&self.id)
            .join("profile.db")
    }

    fn for_zip(&self) -> (Unpacked, PathBuf) {
        self.store
            .back_up_for_zip(&self.id, &self.out, "0.1.0", NOW)
            .unwrap()
    }

    fn made(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.out)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

/// Every row of every table.
fn rows(database: &Path) -> BTreeSet<String> {
    let conn = Connection::open(database).unwrap();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut out = BTreeSet::new();
    for table in tables {
        let mut statement = conn.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns = statement.column_count();
        let mut found = statement.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let values: Vec<rusqlite::types::Value> =
                (0..columns).map(|i| row.get(i).unwrap()).collect();
            out.insert(format!("{table} {values:?}"));
        }
    }
    out
}

/// The profile stays open while it is copied, so what is only in its log is copied too.
#[test]
fn a_restored_backup_holds_every_row_of_the_profile() {
    let f = Fixture::new();
    let mut db: Db = f.store.open(&f.id, NOW).unwrap();
    let content = json!({"version": 1, "topic": ["A", "B"], "items": [
        {"type": "note", "key": "n", "title": "N", "body": "text ==marked== more"},
        {"type": "card", "key": "c", "front": "e\u{301} \u{1f469}", "back": "b\nc"},
        {"type": "multiple_choice", "key": "q", "prompt": "one?", "options": [
            {"text": "a", "correct": true},
            {"text": "b", "correct": false, "explanation": "no"}]},
    ]});
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(&content.to_string(), "mcp:test", options, NOW)
        .unwrap();
    let topic = db.create_topic(None, "Side").unwrap();
    db.trash_topic(topic, NOW).unwrap();
    let original = rows(&f.database());

    let folder = f.store.back_up(&f.id, &f.out, "0.1.0", NOW).unwrap();
    let (made, parent) = f.for_zip();
    let zip = pack(&made.folder, &made.name, &parent).unwrap();
    drop(made);

    let from_folder = f.store.stage_backup(&folder.path).unwrap();
    let from_zip = f
        .store
        .stage_with(Limits::default(), |into| {
            unpack(&zip, into, Limits::default())
        })
        .unwrap();
    for staged in [from_folder, from_zip] {
        let restored = f.store.restore(staged, NOW).unwrap();
        let copy = Path::new(&restored.location).join("profile.db");
        assert_eq!(rows(&copy), original);
    }
    assert_eq!(rows(&f.database()), original);

    // A zip cut short or changed in the middle is not taken.
    let bytes = fs::read(&zip).unwrap();
    let mut changed = bytes.clone();
    changed[bytes.len() / 3] ^= 0xff;
    for (what, bad) in [
        ("cut", &bytes[..bytes.len() / 2]),
        ("changed", &changed[..]),
    ] {
        let path = f.base.join("bad.zip");
        fs::write(&path, bad).unwrap();
        let staged = f.store.stage_with(Limits::default(), |into| {
            unpack(&path, into, Limits::default())
        });
        assert!(staged.is_err(), "{what}");
    }
}

#[test]
fn a_cancelled_zip_leaves_nothing_in_the_chosen_folder() {
    let f = Fixture::new();
    let (made, parent) = f.for_zip();
    let large = vec![7_u8; 3 * 1024 * 1024];
    fs::write(made.folder.join("files/large.bin"), large).unwrap();
    let mut k = 0;
    let zip = loop {
        let asked = AtomicUsize::new(0);
        let stop: Stop = Arc::new(move || asked.fetch_add(1, Ordering::SeqCst) >= k);
        match pack_until(&made.folder, &made.name, &parent, &stop) {
            Ok(zip) => break zip,
            Err(e) => assert_eq!(e.to_string(), CANCELLED, "stop {k}"),
        }
        assert!(f.made().is_empty(), "stop {k}: {:?}", f.made());
        k += 1;
    };
    // Asked between the pieces of the large file, both writing and reading it back.
    assert!(k > 8, "{k}");
    assert_eq!(f.made(), [zip.file_name().unwrap().to_str().unwrap()]);
}

/// Two copies of the app, or two windows of work, can pick the same name in the same second.
#[test]
fn zip_backups_made_at_once_all_get_a_name_of_their_own() {
    let f = Fixture::new();
    for round in 0..5 {
        let made: Vec<_> = (0..6).map(|_| f.for_zip()).collect();
        std::thread::scope(|scope| {
            let packing: Vec<_> = made
                .iter()
                .map(|(made, parent)| scope.spawn(|| pack(&made.folder, &made.name, parent)))
                .collect();
            for one in packing {
                one.join().unwrap().unwrap();
            }
        });
        let names = f.made();
        assert_eq!(names.len(), (round + 1) * 6, "{names:?}");
        assert!(names.iter().all(|n| n.ends_with(".zip")), "{names:?}");
    }
}

/// The app's data folder can sit behind a link: a home folder moved to another disk.
#[cfg(unix)]
#[test]
fn a_backup_restores_when_the_data_folder_is_reached_through_a_link() {
    let f = Fixture::new();
    let link = f.base.join("link");
    std::os::unix::fs::symlink(f.base.join("data"), &link).unwrap();
    let store = Profiles::new(link.join("atlas.db")).unwrap();
    let folder = store.back_up(&f.id, &f.out, "0.1.0", NOW).unwrap();
    let staged = store.stage_backup(&folder.path).unwrap();
    store.restore(staged, NOW).unwrap();
}
