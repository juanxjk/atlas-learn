use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::*;
use crate::db::ImportOptions;

const NOW: i64 = 1_798_034_700;

struct Fixture {
    base: PathBuf,
    store: Profiles,
    id: String,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn fixture() -> Fixture {
    let base = std::env::temp_dir().join(format!("atlas-restore-{:016x}", rand::random::<u64>()));
    fs::create_dir_all(base.join("out")).unwrap();
    let base = fs::canonicalize(base).unwrap();
    let store = Profiles::new(base.join("data/atlas-learn.db")).unwrap();
    let id = store.create("Work").unwrap().id;
    let fixture = Fixture { base, store, id };
    let mut db = Db::open(&fixture.db()).unwrap();
    db.import(
        r#"{"version":1,"topic":["T"],"items":[
            {"type":"card","key":"k","front":"one","back":"b"},
            {"type":"card","front":"two","back":"b"}]}"#,
        "app",
        ImportOptions {
            create_topics: true,
            update_existing: false,
        },
        NOW,
    )
    .unwrap();
    fixture
}

impl Fixture {
    fn folder(&self) -> PathBuf {
        self.store.locate(&self.id).unwrap().1
    }
    fn db(&self) -> PathBuf {
        self.folder().join(DB_FILE)
    }
    fn backup(&self) -> PathBuf {
        self.backup_at(NOW)
    }
    fn backup_at(&self, now: i64) -> PathBuf {
        self.store
            .back_up(&self.id, &self.base.join("out"), "0.1.0", now)
            .unwrap()
            .path
    }
    fn root(&self) -> PathBuf {
        self.folder().parent().unwrap().to_path_buf()
    }
    /// What restores and sweeps leave behind.
    fn leftovers(&self) -> Vec<String> {
        fs::read_dir(self.root())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with('.'))
            .collect()
    }
    fn restore(&self, source: &Path) -> Result<Profile> {
        let staged = self.store.stage_backup(source)?;
        self.store.restore(staged, NOW)
    }
    fn refused(&self, source: &Path) -> String {
        let listed = self.store.load().unwrap().profiles.len();
        let error = self.restore(source).unwrap_err().to_string();
        assert_eq!(self.store.load().unwrap().profiles.len(), listed);
        assert_eq!(self.leftovers(), Vec::<String>::new(), "{error}");
        error
    }
}

/// Every row of every table, to compare two databases.
fn dump(path: &Path) -> Vec<String> {
    let conn = Connection::open(path).unwrap();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    let mut out = Vec::new();
    for table in tables {
        let mut statement = conn.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns = statement.column_count();
        let mut rows = statement.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let values: Vec<String> = (0..columns)
                .map(|i| format!("{:?}", row.get::<_, rusqlite::types::Value>(i).unwrap()))
                .collect();
            out.push(format!("{table} {values:?}"));
        }
    }
    out
}

fn snapshot_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .map(|p| (p.display().to_string(), fs::read(&p).unwrap()))
        .collect();
    files.sort();
    files
}

/// Cases 1, 11, 12, 13, 24 and 48: a new profile every time, the same rows, agents off, and
/// neither the original nor the backup changed.
#[test]
fn a_restore_always_makes_a_new_profile_with_the_same_rows() {
    let f = fixture();
    let backup = f.backup();
    let before = snapshot_of(&backup);
    let original = dump(&f.db());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for (file, _) in &before {
            fs::set_permissions(file, fs::Permissions::from_mode(0o444)).unwrap();
        }
    }
    let first = f.restore(&backup).unwrap();
    let second = f.restore(&backup).unwrap();
    assert_eq!(first.name, "Work (2)");
    assert_eq!(second.name, "Work (3)");
    assert_ne!(first.id, f.id);
    assert_ne!(first.id, second.id);
    let folder = PathBuf::from(&first.location);
    assert_eq!(dump(&folder.join(DB_FILE)), original);
    assert_eq!(dump(&f.db()), original);
    assert_eq!(snapshot_of(&backup), before);
    assert!(!folder.join(BACKUP_FILE).exists() && !folder.join(MARKER).exists());
    let manifest = profile_folder::read_manifest(&folder).unwrap().unwrap();
    assert_eq!((manifest.id, manifest.name), (first.id.clone(), first.name));
    let access = f.store.agents_access(&first.id).unwrap();
    assert!(!access.read && !access.write);
    assert!(f.store.agents_access(&f.id).unwrap().read);
    // Writable: it opens and takes a new item.
    drop(f.store.open(&first.id, NOW).unwrap());
    assert!(f.leftovers().is_empty());

    // Case 56: removed and added again, it follows the rules of any added folder.
    f.store.forget(&first.id).unwrap();
    let again = f.store.add_folder(&folder).unwrap();
    assert!(f.store.agents_access(&again.id).unwrap().read);
}

/// Cases 8 and 17: an older schema and the mark of a moved profile are dealt with on the copy.
#[test]
fn an_older_or_moved_backup_is_brought_up_to_date_on_the_copy_only() {
    let f = fixture();
    let backup = f.backup();
    let old = include_str!("../tests/fixtures/before_trash.sql");
    let v1 = old.split("CREATE TABLE learned").next().unwrap();
    fs::remove_file(backup.join(DB_FILE)).unwrap();
    let conn = Connection::open(backup.join(DB_FILE)).unwrap();
    conn.execute_batch(&format!(
        "{v1} PRAGMA user_version = 1; PRAGMA application_id = 1297045061;
         INSERT INTO topics (id, name, name_fold) VALUES (1, 'T', 't');
         INSERT INTO items (id, topic_id, kind, content, revision) VALUES (1, 1, 'note', '{{}}', 1);"
    ))
    .unwrap();
    drop(conn);
    let before = snapshot_of(&backup);
    let restored = f.restore(&backup).unwrap();
    let conn = Connection::open(Path::new(&restored.location).join(DB_FILE)).unwrap();
    let pragma = |name: &str| -> i64 { conn.pragma_query_value(None, name, |r| r.get(0)).unwrap() };
    assert_eq!(pragma("user_version"), SCHEMA_VERSION);
    assert_eq!(pragma("application_id"), 0);
    assert_eq!(snapshot_of(&backup), before);
}

/// Cases 20 and 21: a copy made by hand, with its latest changes only in the log.
#[test]
fn a_copy_made_by_hand_keeps_what_is_only_in_the_log() {
    let f = fixture();
    let writer = Connection::open(f.db()).unwrap();
    writer
        .execute_batch("PRAGMA wal_autocheckpoint = 0; UPDATE \"topics\" SET name = 'Latest'")
        .unwrap();
    let copy = f.base.join("copy");
    fs::create_dir(&copy).unwrap();
    for name in [DB_FILE, WAL_FILE, MANIFEST_FILE] {
        fs::copy(f.folder().join(name), copy.join(name)).unwrap();
    }
    drop(writer);
    let before = snapshot_of(&copy);
    let staged = f.store.stage_backup(&copy).unwrap();
    assert_eq!(staged.preview.name, "Work");
    assert_eq!(staged.preview.made_at, None);
    assert_eq!(staged.preview.figures.as_ref().unwrap().cards, 2);
    let restored = f.store.restore(staged, NOW).unwrap();
    let conn = Connection::open(Path::new(&restored.location).join(DB_FILE)).unwrap();
    let name: String = conn
        .query_row("SELECT name FROM \"topics\"", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Latest");
    assert_eq!(snapshot_of(&copy), before);

    // Case 46: a log cut short restores what passes the checks or is refused.
    let wal = fs::read(copy.join(WAL_FILE)).unwrap();
    fs::write(copy.join(WAL_FILE), &wal[..wal.len() / 2]).unwrap();
    let _ = f.restore(&copy);
    assert!(f.leftovers().is_empty());
}

/// Cases 14, 15, 16, 22 and 50: what is refused, leaving nothing and the source as it was.
#[test]
fn a_newer_damaged_or_crafted_backup_is_refused() {
    let f = fixture();
    let good = f.backup();
    let info = fs::read_to_string(good.join(BACKUP_FILE)).unwrap();
    let db = fs::read(good.join(DB_FILE)).unwrap();
    let write_info = |text: &str| fs::write(good.join(BACKUP_FILE), text).unwrap();
    for (from, to, message) in [
        ("\"version\": 1", "\"version\": 2", "newer version"),
        ("\"version\": 1", "\"version\": 0", "not a backup"),
        ("\"version\": 1", "\"version\": \"1\"", "not a backup"),
        ("\"version\": 1", "\"version\": 1.5", "not a backup"),
        ("\"version\": 1,", "", "not a backup"),
        ("\"schema\": 3", "\"schema\": 4", "newer version"),
        (KIND, "other", "not a backup"),
    ] {
        assert!(info.contains(from), "{from}");
        write_info(&info.replace(from, to));
        assert!(f.refused(&good).contains(message), "{to}");
    }
    write_info("not json");
    assert!(f.refused(&good).contains("not a backup"));
    let padded = |total: usize| format!("{info}{}", " ".repeat(total - info.len()));
    write_info(&padded(64 * 1024 + 1));
    assert!(f.refused(&good).contains("not a backup"));
    write_info(&padded(64 * 1024));
    drop(f.store.stage_backup(&good).unwrap());
    write_info(&format!("\u{feff}{info}"));
    drop(f.store.stage_backup(&good).unwrap());
    write_info(&info);

    assert!(
        f.store
            .add_folder(&good)
            .unwrap_err()
            .to_string()
            .contains("is a backup")
    );
    // Case 58: with a manifest too, it is still a backup.
    fs::copy(f.folder().join(MANIFEST_FILE), good.join(MANIFEST_FILE)).unwrap();
    assert!(
        f.store
            .add_folder(&good)
            .unwrap_err()
            .to_string()
            .contains("is a backup")
    );
    fs::remove_file(good.join(MANIFEST_FILE)).unwrap();

    for bytes in [&db[..db.len() / 2], b"nonsense".as_slice(), b""] {
        fs::write(good.join(DB_FILE), bytes).unwrap();
        assert!(f.refused(&good).contains("damaged"));
    }
    fs::remove_file(good.join(DB_FILE)).unwrap();
    assert!(f.refused(&good).contains("no database"));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(f.db(), good.join(DB_FILE)).unwrap();
        assert!(f.refused(&good).contains("not a plain file"));
        fs::remove_file(good.join(DB_FILE)).unwrap();
    }
    for extra in [
        "CREATE TRIGGER t AFTER INSERT ON topics BEGIN SELECT 1; END",
        "CREATE VIEW v AS SELECT 1",
    ] {
        fs::write(good.join(DB_FILE), &db).unwrap();
        Connection::open(good.join(DB_FILE))
            .unwrap()
            .execute_batch(extra)
            .unwrap();
        assert!(f.refused(&good).contains("laid out"));
    }
    fs::write(good.join(DB_FILE), &db).unwrap();
    Connection::open(good.join(DB_FILE))
        .unwrap()
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(f.refused(&good).contains("newer version"));
}

/// Cases 44, 45 and 57: a journal, a live folder and the parent of a backup.
#[test]
fn a_journal_a_live_folder_and_a_parent_are_refused() {
    let f = fixture();
    let backup = f.backup();
    let outside = f.base.join("outside");
    fs::write(&outside, "keep").unwrap();
    fs::write(
        backup.join(JOURNAL_FILE),
        outside.to_string_lossy().as_bytes(),
    )
    .unwrap();
    assert!(f.refused(&backup).contains("unfinished change"));
    assert!(outside.exists());
    fs::remove_file(backup.join(JOURNAL_FILE)).unwrap();

    for live in [f.folder(), f.folder().join(FILES_DIR), f.root()] {
        assert!(f.refused(&live).contains("in use"), "{live:?}");
    }
    let chosen = f.base.join("chosen");
    fs::create_dir(&chosen).unwrap();
    f.store.create_in("Elsewhere", &chosen).unwrap();
    assert!(f.refused(&chosen).contains("in use"));

    let lock = profile_folder::lock(&backup).unwrap().unwrap();
    assert!(f.refused(&backup).contains("another copy"));
    drop(lock);

    let parent = f.refused(&f.base.join("out"));
    assert!(
        parent.contains(backup.file_name().unwrap().to_str().unwrap()),
        "{parent}"
    );
    assert!(
        f.refused(&outside.parent().unwrap().join("data"))
            .contains("not a backup")
    );
}

/// Cases 38, 49, 51, 52, 53 and the warnings: odd but usable backups are restored.
#[test]
fn odd_backups_restore_with_safe_names_and_times() {
    let f = fixture();
    let backup = f.backup();
    let info = fs::read_to_string(backup.join(BACKUP_FILE)).unwrap();
    fs::remove_dir(backup.join(FILES_DIR)).unwrap();
    let with = |name: &str, made_at: &str, count: u32| {
        let mut value: serde_json::Value = serde_json::from_str(&info).unwrap();
        value["profile"]["name"] = name.into();
        value["made_at"] = serde_json::from_str(made_at).unwrap();
        value["files"]["count"] = count.into();
        value["app"] = "a\u{202e}b".into();
        value["later"] = "ignored".into();
        fs::write(backup.join(BACKUP_FILE), value.to_string()).unwrap();
        f.store.stage_backup(&backup).unwrap()
    };
    for name in ["", "a\nb", "x\u{202e}y", &"n".repeat(41)] {
        let staged = with(name, "-1", 0);
        assert_eq!(staged.preview.name, "Restored profile", "{name:?}");
        assert_eq!(staged.preview.made_at, None);
        assert_eq!(staged.preview.app, None);
    }
    assert!(
        with("A", "9223372036854775807", 0)
            .preview
            .made_at
            .is_none()
    );
    let staged = with(&"n".repeat(40), "5", 3);
    assert!(staged.preview.files_missing);
    let first = f.store.restore(staged, NOW).unwrap();
    assert!(Path::new(&first.location).join(FILES_DIR).is_dir());
    let second = f.store.restore(with(&"n".repeat(40), "5", 0), NOW).unwrap();
    assert_eq!(second.name, format!("{} (2)", "n".repeat(36)));
    f.store.create("Caf\u{e9}").unwrap();
    let composed = f.store.restore(with("Cafe\u{301}", "5", 0), NOW).unwrap();
    assert_eq!(composed.name, "Caf\u{e9} (2)");
    // A backup left under its working name restores.
    let unfinished = backup.with_file_name("x-unfinished");
    fs::rename(&backup, &unfinished).unwrap();
    f.restore(&unfinished).unwrap();
}

/// Cases 18, 19, 54 and 55: the copy is what gets restored, and leftovers are swept unless held.
#[test]
fn what_was_previewed_is_restored_and_leftovers_are_swept() {
    let f = fixture();
    let backup = f.backup();
    let staged = f.store.stage_backup(&backup).unwrap();
    // Another copy of the app sweeping leaves a held one alone.
    f.store.sweep_restores();
    assert_eq!(f.leftovers().len(), 1);
    fs::remove_dir_all(&backup).unwrap();
    let restored = f.store.restore(staged, NOW).unwrap();

    // A crash while staging, and one between the rename and the commit.
    let staging = f.root().join(format!("{STAGING}0123456789abcdef"));
    let renamed = f.root().join("fedcba9876543210");
    for folder in [&staging, &renamed] {
        fs::create_dir(folder).unwrap();
        fs::write(folder.join(MARKER), "").unwrap();
    }
    // A listed profile whose marker stayed is never touched, only the marker.
    let listed = Path::new(&restored.location);
    fs::write(listed.join(MARKER), "").unwrap();
    f.store.sweep_restores();
    assert!(!staging.exists() && !renamed.exists() && f.leftovers().is_empty());
    assert!(listed.join(DB_FILE).exists() && !listed.join(MARKER).exists());

    // A staged copy emptied under our feet is not listed.
    let staged = f.store.stage_backup(&f.backup()).unwrap();
    fs::remove_file(staged.staging.folder.join(DB_FILE)).unwrap();
    let listed_now = f.store.load().unwrap().profiles.len();
    assert!(f.store.restore(staged, NOW).is_err());
    assert_eq!(f.store.load().unwrap().profiles.len(), listed_now);
    assert!(f.leftovers().is_empty());
}

/// Case 70 on the way in.
#[test]
fn a_backup_over_a_limit_is_refused() {
    let f = fixture();
    let backup = f.backup();
    fs::write(backup.join(FILES_DIR).join("a"), "1234").unwrap();
    let exact = Limits {
        bytes: fs::metadata(backup.join(DB_FILE)).unwrap().len() + 4,
        files: 1,
        entries: 1,
    };
    drop(f.store.stage_backup_within(&backup, exact).unwrap());
    for over in [
        Limits {
            bytes: exact.bytes - 1,
            ..exact
        },
        Limits { files: 0, ..exact },
    ] {
        let error = f.store.stage_backup_within(&backup, over).unwrap_err();
        assert!(
            error.to_string().contains("too large to restore"),
            "{error}"
        );
    }
    assert!(f.leftovers().is_empty());
}

/// Case 30: what was in the Trash is still there, and can still be brought back.
#[test]
fn a_trashed_item_survives_backup_and_restore() {
    let f = fixture();
    let mut db = Db::open(&f.db()).unwrap();
    let topic = db.topics(NOW).unwrap()[0].id;
    let id = db.items(topic).unwrap()[0].id;
    db.trash_item(id, NOW).unwrap();
    drop(db);
    let original = dump(&f.db());
    let backup = f.backup();

    let staged = f.store.stage_backup(&backup).unwrap();
    assert_eq!(staged.preview.figures.as_ref().unwrap().cards, 1);
    let restored = f.store.restore(staged, NOW).unwrap();

    let path = Path::new(&restored.location).join(DB_FILE);
    assert_eq!(dump(&path), original);
    assert_eq!(dump(&f.db()), original);
    let mut db = Db::open(&path).unwrap();
    assert!(db.items(topic).unwrap().iter().all(|item| item.id != id));
    let trash = db.list_trash().unwrap();
    assert_eq!(trash.len(), 1);
    db.restore_entry(trash[0].id, Default::default(), NOW)
        .unwrap();
    assert!(db.items(topic).unwrap().iter().any(|item| item.id == id));
}

/// A backup whose database is the one a build before the Trash wrote, with one card in it.
fn backup_from_before_the_trash(f: &Fixture) -> PathBuf {
    let backup = f.backup();
    fs::remove_file(backup.join(DB_FILE)).unwrap();
    let old = include_str!("../tests/fixtures/before_trash.sql");
    let conn = Connection::open(backup.join(DB_FILE)).unwrap();
    conn.execute_batch(&format!(
        r#"{old} PRAGMA user_version = 3;
        INSERT INTO topics (id, name, name_fold) VALUES (1, 'T', 't');
        INSERT INTO items (id, topic_id, kind, key, content, revision)
          VALUES (7, 1, 'card', 'k', '{{"type":"card","key":"k","front":"f","back":"b"}}', 1);"#
    ))
    .unwrap();
    backup
}

/// Case 59: a backup made before the Trash is repaired in the copy, never where it was.
#[test]
fn a_backup_from_before_the_trash_is_repaired_in_the_copy_only() {
    let f = fixture();
    let backup = backup_from_before_the_trash(&f);
    let before = snapshot_of(&backup);

    let staged = f.store.stage_backup(&backup).unwrap();
    assert_eq!(staged.preview.figures.as_ref().unwrap().cards, 1);
    let restored = f.store.restore(staged, NOW).unwrap();

    assert_eq!(snapshot_of(&backup), before);
    assert!(!backup.join("backups").exists());
    let folder = Path::new(&restored.location);
    // The repair changes the file, so it keeps a copy of what it found, beside the new one.
    assert_eq!(fs::read_dir(folder.join("backups")).unwrap().count(), 1);
    let mut db = Db::open(&folder.join(DB_FILE)).unwrap();
    db.trash_item(7, NOW).unwrap();
    assert_eq!(db.list_trash().unwrap().len(), 1);
}

/// A backup that still has the video table of an earlier build passes the schema check, and only
/// the restored copy drops it, after keeping it in its own `backups/`.
#[test]
fn a_backup_with_the_old_video_table_drops_it_in_the_copy_only() {
    let f = fixture();
    let backup = f.backup();
    Connection::open(backup.join(DB_FILE))
        .unwrap()
        .execute_batch(
            "CREATE TABLE note_videos (
                 item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
                 video_id TEXT NOT NULL CHECK (length(video_id) = 11),
                 title TEXT NOT NULL DEFAULT '',
                 lang TEXT NOT NULL DEFAULT '',
                 source TEXT NOT NULL CHECK (source IN ('fetched', 'pasted')),
                 transcript TEXT NOT NULL DEFAULT '[]');",
        )
        .unwrap();
    let before = snapshot_of(&backup);
    let has_table = |path: &Path| {
        Connection::open(path)
            .unwrap()
            .table_exists(None, "note_videos")
            .unwrap()
    };

    let restored = f.restore(&backup).unwrap();

    assert_eq!(snapshot_of(&backup), before);
    let folder = Path::new(&restored.location);
    assert!(!has_table(&folder.join(DB_FILE)));
    let kept: Vec<_> = fs::read_dir(folder.join("backups")).unwrap().collect();
    assert_eq!(kept.len(), 1);
    assert!(has_table(&kept[0].as_ref().unwrap().path()));
}

/// The settings of each exam come back as they were, and a backup made before they were kept gets
/// the places for them in the copy only, with its exams unchanged.
#[test]
fn exam_settings_survive_backup_and_restore() {
    let f = fixture();
    let mut db = Db::open(&f.db()).unwrap();
    db.import(
        r#"{"version":1,"topic":["E"],"items":[{"type":"multiple_choice","prompt":"q?",
            "options":[{"text":"a","correct":true},{"text":"b","correct":false,"explanation":"no"}]}]}"#,
        "app",
        ImportOptions {
            create_topics: true,
            update_existing: false,
        },
        NOW,
    )
    .unwrap();
    let topic = db
        .topics(NOW)
        .unwrap()
        .iter()
        .find(|t| t.name == "E")
        .unwrap()
        .id;
    db.start_exam_with(&[topic], 5, true, NOW).unwrap();
    drop(db);
    let original = dump(&f.db());
    assert!(original.iter().any(|row| row.starts_with("exam_topics ")));
    let restored = f.restore(&f.backup()).unwrap();
    assert_eq!(dump(&Path::new(&restored.location).join(DB_FILE)), original);

    let old = f.backup_at(NOW + 1);
    fs::remove_file(old.join(DB_FILE)).unwrap();
    let before_settings = include_str!("../tests/fixtures/before_exam_settings.sql");
    Connection::open(old.join(DB_FILE))
        .unwrap()
        .execute_batch(&format!(
            "{before_settings} PRAGMA user_version = 3;
             INSERT INTO exams (id, started_at, finished_at, correct) VALUES (7, 1, 2, 3);"
        ))
        .unwrap();
    let before = snapshot_of(&old);
    let restored = f.restore(&old).unwrap();
    assert_eq!(snapshot_of(&old), before);
    let conn = Connection::open(Path::new(&restored.location).join(DB_FILE)).unwrap();
    let row: (i64, Option<i64>, Option<i64>, i64) = conn
        .query_row(
            "SELECT correct, requested, total, (SELECT count(*) FROM exam_topics) FROM exams",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(row, (3, None, None, 0));
}

/// Case 59: ids used up make a restored profile refuse new items, and reuse none.
#[test]
fn a_backup_with_no_ids_left_restores_and_refuses_new_items() {
    let f = fixture();
    let backup = f.backup();
    Connection::open(backup.join(DB_FILE))
        .unwrap()
        .execute(
            "INSERT OR REPLACE INTO item_ids (id, last) VALUES (1, ?1)",
            [i64::MAX],
        )
        .unwrap();
    let restored = f.restore(&backup).unwrap();
    let path = Path::new(&restored.location).join(DB_FILE);
    let before = dump(&path);
    let error = Db::open(&path)
        .unwrap()
        .import(
            r#"{"version":1,"topic":["T"],"items":[{"type":"card","front":"new","back":"b"}]}"#,
            "app",
            ImportOptions {
                create_topics: true,
                update_existing: false,
            },
            NOW,
        )
        .unwrap_err();
    assert!(error.to_string().contains("any more items"), "{error}");
    assert_eq!(dump(&path), before);
}

/// A mark that could not be removed after a restore must not let a later sweep delete a profile
/// the user only took off the list.
#[test]
fn a_forgotten_profile_is_never_swept() {
    let f = fixture();
    let restored = f.restore(&f.backup()).unwrap();
    let folder = PathBuf::from(&restored.location);
    fs::write(folder.join(MARKER), "").unwrap();
    f.store.forget(&restored.id).unwrap();
    f.store.sweep_restores();
    assert!(folder.join(DB_FILE).exists());
}

#[test]
fn a_stopped_preview_leaves_nothing_behind() {
    let fx = fixture();
    let backup = fx.backup();
    let stop = AtomicBool::new(true);
    let limits = Limits::default();
    assert!(fx.store.stage_backup_until(&backup, limits, &stop).is_err());
    // Stopped once the copy is there: it is removed, not checked and kept.
    let stop = AtomicBool::new(false);
    let stopped = fx.store.stage_with_until(limits, &stop, |into| {
        for name in [DB_FILE, BACKUP_FILE] {
            fs::copy(backup.join(name), into.join(name))?;
        }
        stop.store(true, Ordering::Relaxed);
        Ok(())
    });
    assert!(stopped.unwrap_err().to_string().contains("cancelled"));
    assert_eq!(fx.leftovers(), Vec::<String>::new());
    assert!(backup.join(DB_FILE).is_file());
}

#[test]
fn a_large_file_is_copied_whole_and_within_the_limit() {
    let fx = fixture();
    let from = fx.base.join("large");
    let bytes = vec![7_u8; (PIECE * 2 + 3) as usize];
    fs::write(&from, &bytes).unwrap();
    let stop = AtomicBool::new(false);
    let mut left = PIECE * 3;
    copy_capped(&from, &fx.base.join("copy"), &mut left, &stop).unwrap();
    assert_eq!(left, PIECE - 3);
    assert!(fs::read(fx.base.join("copy")).unwrap() == bytes);
    assert!(copy_capped(&from, &fx.base.join("over"), &mut left, &stop).is_err());
}
