//! A backup made by each released version still restores. The folders under `backups/<version>/`
//! were made by that version and are never remade; a release adds its own (the `release` skill).
//! The zip fixtures are tested in `crates/archive`.

use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::Db;
use atlas_core::profiles::Profiles;
use rusqlite::Connection;

fn contents(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(contents(&path));
        } else {
            found.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    found.sort();
    found
}

#[test]
fn a_backup_of_every_released_version_restores() {
    let released = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/backups");
    let mut tried = 0;
    for entry in fs::read_dir(&released).unwrap() {
        let source = entry.unwrap().path().join("folder");
        let before = contents(&source);
        let base = std::env::temp_dir().join(format!("atlas-released-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&base).unwrap();
        let store = Profiles::new(base.join("atlas.db")).unwrap();

        let staged = store.stage_backup(&source).unwrap();
        let restored = store.restore(staged, 1).unwrap();

        let folder = Path::new(&restored.location);
        let path = folder.join("profile.db");
        drop(Db::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        for (table, rows) in [
            ("topics", 2),
            ("items", 3),
            ("highlight_notes", 1),
            ("review_log", 1),
            ("exams", 1),
            ("learned", 1),
        ] {
            let count: i64 = conn
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, rows, "{table} of {}", source.display());
        }
        assert!(folder.join("files/attachment.txt").is_file());
        assert_eq!(
            contents(&source),
            before,
            "the backup itself is not changed"
        );
        drop(conn);
        let _ = fs::remove_dir_all(base);
        tried += 1;
    }
    assert!(tried > 0, "no released backup to restore");
}
