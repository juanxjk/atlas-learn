//! A backup zip made by each released version still restores. See `released_backups.rs` in
//! `atlas-core` for the folders and the rule.

use std::fs;
use std::path::Path;

use atlas_archive::unpack;
use atlas_core::backup::Limits;
use atlas_core::profiles::Profiles;
use rusqlite::Connection;

#[test]
fn a_backup_zip_of_every_released_version_restores() {
    let released = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/backups");
    let mut tried = 0;
    for entry in fs::read_dir(&released).unwrap() {
        let zip = entry.unwrap().path().join("backup.zip");
        let base = std::env::temp_dir().join(format!("atlas-released-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&base).unwrap();
        let store = Profiles::new(base.join("atlas.db")).unwrap();

        let staged = store
            .stage_with(Limits::default(), |into| {
                unpack(&zip, into, Limits::default())
            })
            .unwrap();
        let restored = store.restore(staged, 1).unwrap();

        let folder = Path::new(&restored.location);
        let conn = Connection::open(folder.join("profile.db")).unwrap();
        let items: i64 = conn
            .query_row("SELECT count(*) FROM items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(items, 3, "{}", zip.display());
        assert!(folder.join("files/attachment.txt").is_file());
        drop(conn);
        let _ = fs::remove_dir_all(base);
        tried += 1;
    }
    assert!(tried > 0, "no released backup to restore");
}
