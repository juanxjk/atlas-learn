use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::*;

const NOW: i64 = 1_798_034_700;

/// A data root, a profile with one card, and a folder to back up into.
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

fn card(front: &str) -> String {
    format!(
        r#"{{"version":1,"topic":["T"],"items":[{{"type":"card","front":"{front}","back":"b"}}]}}"#
    )
}

fn add(db: &Path, front: &str) {
    let mut db = crate::Db::open(db).unwrap();
    db.import(
        &card(front),
        "app",
        crate::db::ImportOptions {
            create_topics: true,
            update_existing: false,
        },
        NOW,
    )
    .unwrap();
}

fn fixture(name: &str) -> Fixture {
    let base = std::env::temp_dir().join(format!("atlas-backup-{:016x}", rand::random::<u64>()));
    fs::create_dir_all(base.join("out")).unwrap();
    let base = fs::canonicalize(base).unwrap();
    let store = Profiles::new(base.join("data/atlas-learn.db")).unwrap();
    let id = store.create(name).unwrap().id;
    let fixture = Fixture {
        out: base.join("out"),
        base,
        store,
        id,
    };
    add(&fixture.db(), "first");
    fixture
}

impl Fixture {
    fn folder(&self) -> PathBuf {
        self.store.locate(&self.id).unwrap().1
    }
    fn db(&self) -> PathBuf {
        self.folder().join(DB_FILE)
    }
    fn back_up(&self) -> Result<Backup> {
        self.store.back_up(&self.id, &self.out, "0.1.0", NOW)
    }
    fn made(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.out)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
    /// The message of a refused backup, which must leave nothing behind.
    fn refused(&self) -> String {
        let error = self.back_up().unwrap_err().to_string();
        assert!(self.made().is_empty(), "{:?}", self.made());
        error
    }
}

fn cards(db: &Path) -> i64 {
    Connection::open(db)
        .unwrap()
        .query_row("SELECT count(*) FROM item_revisions", [], |r| r.get(0))
        .unwrap()
}

/// The copy holds what is only in the `-wal` and no uncommitted write of another connection, and
/// is one checked file.
#[test]
fn a_backup_is_one_moment_with_the_latest_writes() {
    let f = fixture("Work");
    let writer = crate::Db::open(&f.db()).unwrap();
    add(&f.db(), "second");
    let other = Connection::open(f.db()).unwrap();
    other
        .execute_batch("BEGIN IMMEDIATE; UPDATE topics SET name = 'not committed'")
        .unwrap();
    let backup = f.back_up().unwrap();
    other.execute_batch("ROLLBACK").unwrap();
    drop(writer);

    assert_eq!(backup.figures.as_ref().unwrap().cards, 2);
    let mut names: Vec<_> = fs::read_dir(&backup.path)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["backup.json", "files", "profile.db"]);
    assert_eq!(cards(&backup.path.join(DB_FILE)), 2);
    let info: serde_json::Value =
        serde_json::from_slice(&fs::read(backup.path.join(BACKUP_FILE)).unwrap()).unwrap();
    assert_eq!(info["version"], 1);
    assert_eq!(info["kind"], KIND);
    assert_eq!(info["schema"], SCHEMA_VERSION);
    assert_eq!(info["profile"]["name"], "Work");
}

/// Names are safe, and nothing already there is replaced.
#[test]
fn names_are_safe_and_never_replace_anything() {
    let f = fixture("../X: 日本 CON");
    let stamp = stamp(NOW).unwrap();
    let first = format!("atlas-learn-backup-x-con-{stamp}");
    fs::create_dir(f.out.join(format!("{first}{UNFINISHED}"))).unwrap();
    fs::write(f.out.join(format!("{first}{UNFINISHED}/mine")), "x").unwrap();
    let one = f.back_up().unwrap().path;
    let two = f.back_up().unwrap().path;
    assert_eq!(one, f.out.join(format!("{first}-2")));
    assert_eq!(two, f.out.join(format!("{first}-3")));
    assert!(f.out.join(format!("{first}{UNFINISHED}/mine")).exists());

    let japanese = fixture("日本");
    let made = japanese.back_up().unwrap().path;
    assert_eq!(
        made.file_name().unwrap().to_str().unwrap(),
        format!("atlas-learn-backup-{stamp}")
    );
}

/// A destination that would mix a backup with a profile, or that is not there, is refused.
#[test]
fn a_destination_inside_a_profile_or_missing_is_refused() {
    let mut f = fixture("Work");
    let refused = |f: &Fixture, to: &Path| {
        f.store
            .back_up(&f.id, to, "0.1.0", NOW)
            .unwrap_err()
            .to_string()
    };
    let root = f.folder().parent().unwrap().to_path_buf();
    for inside in [root, f.folder(), f.folder().join(FILES_DIR)] {
        assert!(refused(&f, &inside).contains("inside the folder of a profile"));
    }
    let elsewhere = f.base.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let other = f.store.create_in("Other", &elsewhere).unwrap();
    assert!(refused(&f, &elsewhere).contains("inside the folder of a profile"));
    assert!(refused(&f, &f.base.join("gone")).contains("does not exist"));
    // The folder that merely holds a profile folder is fine.
    f.out = f.base.clone();
    assert!(f.back_up().is_ok());
    drop(other);
}

/// A source that is damaged, empty, missing or newer is refused and leaves nothing.
#[test]
fn a_missing_damaged_empty_or_newer_source_is_refused() {
    let f = fixture("Work");
    let db = f.db();
    let bytes = fs::read(&db).unwrap();
    for side in ["profile.db-wal", "profile.db-shm"] {
        let _ = fs::remove_file(f.folder().join(side));
    }
    fs::write(
        &db,
        b"not a database, not at all, and long enough to be read as a header....",
    )
    .unwrap();
    assert!(f.refused().contains("damaged"));
    fs::write(&db, b"").unwrap();
    assert!(f.refused().contains("damaged"));
    fs::remove_file(&db).unwrap();
    assert!(f.refused().contains("missing"));
    assert!(!db.exists(), "no empty profile is made");
    fs::write(&db, &bytes).unwrap();
    Connection::open(&db)
        .unwrap()
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(f.refused().contains("newer version"));
}

/// A linked database or `files/` is not followed.
#[cfg(unix)]
#[test]
fn a_linked_database_or_files_folder_is_refused() {
    use std::os::unix::fs::symlink;
    let f = fixture("Work");
    let outside = f.base.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::remove_dir(f.folder().join(FILES_DIR)).unwrap();
    symlink(&outside, f.folder().join(FILES_DIR)).unwrap();
    assert!(f.refused().contains("not a plain folder"));
    fs::remove_file(f.folder().join(FILES_DIR)).unwrap();
    fs::rename(f.db(), outside.join(DB_FILE)).unwrap();
    symlink(outside.join(DB_FILE), f.db()).unwrap();
    assert!(f.refused().contains("missing"));
}

/// A row that breaks a rule of the schema is refused, naming its table, and the source is left as
/// it is.
#[test]
fn a_row_that_breaks_a_check_is_reported() {
    let f = fixture("Work");
    let conn = Connection::open(f.db()).unwrap();
    conn.execute_batch(
        "PRAGMA ignore_check_constraints = ON;
         INSERT INTO highlight_notes (item_id, hid, note, status) VALUES (1, 'abcd', '', 'bad');",
    )
    .unwrap();
    assert!(f.refused().contains("highlight_notes"));
    let rows: i64 = conn
        .query_row("SELECT count(*) FROM highlight_notes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1);
}

/// What a restore would refuse (odd names, long paths, a limit passed) is not written.
#[test]
fn long_paths_odd_names_and_limits_are_refused_before_writing() {
    let mut f = fixture("Work");
    let files = f.folder().join(FILES_DIR);
    for name in ["A.png", "con", "a:b", "end.", "com1.txt"] {
        if fs::write(files.join(name), "x").is_err() {
            continue;
        }
        let made: Vec<_> = fs::read_dir(&files)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        // Windows takes `a:b` for a hidden stream of a file `a`: then no file has the odd name.
        if made.iter().any(|m| m == name) {
            assert!(f.refused().contains("other systems"), "{name}");
        }
        for file in made {
            fs::remove_file(files.join(file)).unwrap();
        }
    }
    fs::create_dir(files.join("sub")).unwrap();
    fs::write(files.join("sub/a.png"), "1234").unwrap();
    let used = fs::metadata(f.db()).unwrap().len()
        + fs::metadata(f.folder().join("profile.db-wal")).map_or(0, |m| m.len())
        + 4;
    let back_up =
        |f: &Fixture, limits: Limits| f.store.back_up_within(&f.id, &f.out, "0.1.0", NOW, limits);
    let exact = Limits {
        bytes: used,
        files: 1,
        entries: 2,
    };
    assert!(back_up(&f, exact).is_ok());
    for over in [
        Limits { bytes: 4, ..exact },
        Limits { files: 0, ..exact },
        Limits {
            entries: 1,
            ..exact
        },
    ] {
        assert!(
            back_up(&f, over)
                .unwrap_err()
                .to_string()
                .contains("too large")
        );
    }
    assert_eq!(f.made().len(), 1);

    // A path over SQLite's limit, in characters of three bytes.
    let mut deep = f.out.clone();
    for _ in 0..3 {
        deep.push("深".repeat(60));
    }
    fs::create_dir_all(&deep).unwrap();
    f.out = deep;
    assert!(f.back_up().unwrap_err().to_string().contains("too long"));
    assert!(f.made().is_empty());
}

/// A held file is tried again, and a rename that keeps failing is given up.
#[test]
fn a_held_file_is_waited_for_and_then_the_backup_stays_where_it_is() {
    let named = std::env::temp_dir().join(format!("atlas-none-{:016x}", rand::random::<u64>()));
    let mut tries = 0;
    let done = rename_patiently(&named, || {
        tries += 1;
        if tries < 3 {
            Err(std::io::Error::other("held"))
        } else {
            Ok(())
        }
    });
    assert_eq!(done, Some(named.clone()));
    assert_eq!(
        rename_patiently(&named, || Err(std::io::Error::other("held"))),
        None
    );
}

/// A backup that restoring would refuse is never made.
#[test]
fn a_layout_restore_would_refuse_is_refused_when_backing_up() {
    for extra in [
        "CREATE TABLE extra (a)",
        "CREATE VIEW v AS SELECT 1",
        "ANALYZE",
    ] {
        let f = fixture("Work");
        Connection::open(f.db())
            .unwrap()
            .execute_batch(extra)
            .unwrap();
        assert!(f.refused().contains("did not write"), "{extra}");
    }
}

/// `.DS_Store` is left out of the count, and a path too long for a zip is refused.
#[test]
fn what_a_zip_would_leave_out_or_refuse_is_treated_the_same_in_a_folder() {
    let f = fixture("Work");
    let files = f.folder().join(FILES_DIR);
    fs::create_dir_all(&files).unwrap();
    fs::write(files.join(".DS_Store"), "x").unwrap();
    assert_eq!(measure_files(&files, Limits::default()).unwrap(), (0, 0));
    let deep = files.join("a".repeat(100)).join("b".repeat(100));
    fs::create_dir_all(deep.parent().unwrap()).unwrap();
    fs::write(&deep, "x").unwrap();
    assert!(f.refused().contains("other systems"));
}

/// The long part of a backup is one statement, so the statement itself must be able to stop.
#[test]
fn copying_and_checking_a_database_can_be_interrupted() {
    let base = std::env::temp_dir().join(format!("atlas-stop-{:016x}", rand::random::<u64>()));
    fs::create_dir_all(&base).unwrap();
    let mut conn = Connection::open(base.join("from.db")).unwrap();
    conn.execute_batch(
        "CREATE TABLE t (i INTEGER PRIMARY KEY, x TEXT);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20000)
         INSERT INTO t SELECT i, printf('%0100d', i) FROM n;",
    )
    .unwrap();
    watch(&mut conn, &(std::sync::Arc::new(|| true) as Stop)).unwrap();
    let to = base.join("to.db").to_string_lossy().into_owned();
    for error in [
        conn.execute("VACUUM INTO ?1", [to]).map(drop),
        conn.query_row("PRAGMA integrity_check", [], |_| Ok(())),
    ] {
        assert_eq!(
            error.unwrap_err().sqlite_error_code(),
            Some(rusqlite::ErrorCode::OperationInterrupted)
        );
    }
    drop(conn);
    fs::remove_dir_all(base).unwrap();
}

/// A cancel asked between steps also ends a backup, so this looks at what ended it: only a
/// statement that was stopped half way tells that its connection is watched.
#[test]
fn a_backup_stops_the_statement_that_is_running() {
    let f = fixture("Work");
    // Enough rows that copying and checking them both take many steps.
    let mut db = crate::Db::open(&f.db()).unwrap();
    let cards: Vec<_> = (0..300)
        .map(|i| serde_json::json!({"type": "card", "front": format!("card {i}"), "back": "b"}))
        .collect();
    let content = serde_json::json!({"version": 1, "topic": ["T"], "items": cards});
    let options = crate::db::ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(&content.to_string(), "app", options, NOW)
        .unwrap();
    drop(db);
    let source = f.store.source(&f.id, Limits::default()).unwrap();
    let run = |name: &str, stop: &Stop| {
        let working = f.out.join(name);
        fs::create_dir(&working).unwrap();
        write_backup(&source, &working, "0.1.0", NOW, Limits::default(), stop)
    };
    // The copy of the database: cancelled once the first check, before it starts, has passed.
    let error = run("copy", &stop_after(1)).unwrap_err();
    assert!(
        matches!(&error, Error::Sql(e)
            if e.sqlite_error_code() == Some(rusqlite::ErrorCode::OperationInterrupted)),
        "{error}"
    );
    // The check of the copy: cancelled once the database has been copied.
    let copied = f.out.join("check").join(FILES_DIR);
    let stop: Stop = std::sync::Arc::new(move || copied.is_dir());
    let error = run("check", &stop).unwrap_err();
    // Not the answer of the next check between steps: the integrity check itself was cut off.
    assert_eq!(error.to_string(), damaged().to_string());
}

/// A watch that cannot be set up is an error, never a connection that goes on unwatched. SQLite
/// only refuses one when it is out of memory, and that limit is the whole process's, so the test
/// runs itself again alone.
#[test]
fn a_watch_that_cannot_be_set_up_is_an_error() {
    const ALONE: &str = "ATLAS_TEST_NO_MEMORY";
    if std::env::var_os(ALONE).is_none() {
        let name = std::thread::current().name().unwrap().to_owned();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name.as_str(), "--exact", "--nocapture"])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{text}");
        assert!(text.contains("1 passed"), "{text}");
        return;
    }
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "hard_heap_limit", 1).unwrap();
    let watched = watch(&mut conn, &(std::sync::Arc::new(|| true) as Stop));
    assert!(
        matches!(&watched, Err(Error::Sql(e))
            if e.sqlite_error_code() == Some(rusqlite::ErrorCode::OutOfMemory)),
        "{:?}",
        watched.err()
    );
}

/// Answers `true` from the `k`th time it is asked.
fn stop_after(k: usize) -> Stop {
    let asked = std::sync::atomic::AtomicUsize::new(0);
    std::sync::Arc::new(move || asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= k)
}

/// Every file under `folder` with its bytes.
fn contents(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if !path.to_string_lossy().ends_with("-shm") {
                let bytes = fs::read(&path).unwrap();
                // Reading a database may leave an empty log beside it.
                if !(bytes.is_empty() && path.to_string_lossy().ends_with("-wal")) {
                    all.push((path, bytes));
                }
            }
        }
    }
    all.sort();
    all
}

/// Cancelling at any moment leaves nothing, and never touches the profile. Both kinds of backup,
/// stopped at each place that asks, until it is allowed to finish.
#[test]
fn a_backup_cancelled_at_any_moment_leaves_nothing() {
    let f = fixture("Work");
    let files = f.folder().join(FILES_DIR);
    fs::create_dir_all(files.join("deep")).unwrap();
    fs::write(files.join("deep/large.bin"), vec![7_u8; 3 * PIECE as usize]).unwrap();
    let source = contents(&f.folder());
    let root = f.base.join("data/atlas-learn.profiles");
    let staged = || {
        fs::read_dir(&root)
            .unwrap()
            .filter(|e| {
                let name = e.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with('.')
            })
            .count()
    };
    for zip in [false, true] {
        let mut k = 0;
        loop {
            let stop = stop_after(k);
            let made = if zip {
                f.store
                    .back_up_for_zip_until(&f.id, &f.out, "0.1.0", NOW, &stop)
                    .map(drop)
            } else {
                f.store
                    .back_up_until(&f.id, &f.out, "0.1.0", NOW, Limits::default(), &stop)
                    .map(drop)
            };
            assert_eq!(contents(&f.folder()), source, "zip {zip}, stop {k}");
            assert_eq!(staged(), 0, "zip {zip}, stop {k}");
            match made {
                Ok(()) => break,
                Err(e) => assert_eq!(e.to_string(), CANCELLED, "zip {zip}, stop {k}"),
            }
            assert!(f.made().is_empty(), "zip {zip}, stop {k}: {:?}", f.made());
            k += 1 + k / 50;
        }
        // It was asked on the way, between the pieces of the large file too.
        assert!(k >= 6, "{k}");
        // The finished folder; the first half of a zip backup writes nothing there.
        let made = f.made();
        assert_eq!(made.len(), usize::from(!zip), "{made:?}");
        for name in made {
            fs::remove_dir_all(f.out.join(name)).unwrap();
        }
    }
}

/// "Nothing was saved" is only said when that is known.
#[test]
fn a_cancel_that_cannot_see_its_copy_go_says_so() {
    let base = std::env::temp_dir().join(format!("atlas-gone-{:016x}", rand::random::<u64>()));
    fs::create_dir_all(&base).unwrap();
    let stop: Stop = std::sync::Arc::new(|| true);
    let told = |made: &Path| cancelled_or(damaged(), &stop, made).to_string();
    let made = base.join("copy-unfinished");
    assert_eq!(told(&made), CANCELLED);
    fs::create_dir(&made).unwrap();
    assert_ne!(told(&made), CANCELLED);
    assert!(remove_patiently(&made));
    // The folder it was in has gone, as with a drive pulled out.
    let away = base.join("drive/copy-unfinished");
    assert_ne!(told(&away), CANCELLED);
    assert!(!remove_patiently(&away));
    fs::remove_dir_all(base).unwrap();
}
