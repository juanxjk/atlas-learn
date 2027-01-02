use super::*;

/// A folder under the system's temporary one, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "atlas-snapshot-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort();
    found
}

#[test]
fn a_snapshot_opens_with_the_same_data_and_version() {
    let scratch = Scratch::new("opens");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    db.conn
        .execute(
            "INSERT INTO topics (name, name_fold) VALUES ('Rust', 'rust')",
            [],
        )
        .unwrap();

    let copy = snapshot(&db.conn, &path, SCHEMA_VERSION, 1_000).unwrap();

    let opened = Connection::open(&copy).unwrap();
    let topics: i64 = opened
        .query_row("SELECT count(*) FROM topics", [], |r| r.get(0))
        .unwrap();
    let version: i64 = opened
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!((topics, version), (1, SCHEMA_VERSION));
}

#[test]
fn only_the_three_newest_snapshots_are_kept() {
    let scratch = Scratch::new("keeps");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    for now in [100, 200, 300, 400, 500] {
        snapshot(&db.conn, &path, 1, now).unwrap();
    }
    let kept = names(&scratch.0);
    assert_eq!(kept.len(), KEEP_SNAPSHOTS);
    assert!(kept[0].ends_with("00000000000000000300.db"));
    assert!(kept[2].ends_with("00000000000000000500.db"));
}

#[test]
fn another_database_in_the_folder_keeps_its_own_snapshots() {
    let scratch = Scratch::new("others");
    let first = scratch.0.join("one.db");
    let second = scratch.0.join("two.db");
    let one = Db::open(&first).unwrap();
    let two = Db::open(&second).unwrap();
    for now in [1, 2, 3, 4] {
        snapshot(&one.conn, &first, 1, now).unwrap();
    }
    snapshot(&two.conn, &second, 1, 5).unwrap();
    let all = names(&scratch.0);
    assert_eq!(all.iter().filter(|n| n.starts_with("one-")).count(), 3);
    assert_eq!(all.iter().filter(|n| n.starts_with("two-")).count(), 1);
}

#[test]
fn a_snapshot_never_overwrites_an_existing_file() {
    let scratch = Scratch::new("overwrite");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    snapshot(&db.conn, &path, 1, 7).unwrap();
    assert!(snapshot(&db.conn, &path, 1, 7).is_err());
}

#[test]
fn a_snapshot_that_cannot_be_made_is_an_error() {
    let scratch = Scratch::new("fails");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    // A file where the backups folder should be.
    std::fs::write(scratch.0.join("backups"), b"x").unwrap();
    assert!(snapshot(&db.conn, &path, 1, 1).is_err());
}

#[test]
fn the_new_snapshot_is_kept_even_when_the_clock_went_back() {
    let scratch = Scratch::new("clock");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    for now in [500, 600, 700] {
        snapshot(&db.conn, &path, 1, now).unwrap();
    }
    let copy = snapshot(&db.conn, &path, 1, 10).unwrap();
    assert!(copy.exists());
    let kept = names(&scratch.0);
    assert_eq!(kept.len(), KEEP_SNAPSHOTS);
    assert!(kept.iter().any(|n| n.ends_with("00000000000000000010.db")));
    assert!(kept.iter().any(|n| n.ends_with("00000000000000000700.db")));
}

#[test]
fn files_that_are_not_snapshots_of_this_database_are_left_alone() {
    let scratch = Scratch::new("strict");
    let path = scratch.0.join("a.db");
    let db = Db::open(&path).unwrap();
    let backups = scratch.0.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let stray = [
        "a-vault.db",
        "a-vacation.db",
        "a-v1-1.db",
        "a-v1-00000000000000000001.db.bak",
        "a-v-00000000000000000001.db",
        "ab-v1-00000000000000000001.db",
        "notes.txt",
    ];
    for name in stray {
        std::fs::write(backups.join(name), b"x").unwrap();
    }
    for now in [1, 2, 3, 4, 5] {
        snapshot(&db.conn, &path, 1, now).unwrap();
    }
    let all = names(&scratch.0);
    for name in stray {
        assert!(all.iter().any(|n| n == name), "{name} was removed");
    }
    let mine = all.iter().filter(|n| snapshot_time(n, "a").is_some());
    assert_eq!(mine.count(), KEEP_SNAPSHOTS);
}

#[test]
fn snapshots_of_older_and_newer_schemas_are_pruned_by_time() {
    let scratch = Scratch::new("versions");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    snapshot(&db.conn, &path, 1, 100).unwrap();
    snapshot(&db.conn, &path, 2, 200).unwrap();
    snapshot(&db.conn, &path, 1, 300).unwrap();
    snapshot(&db.conn, &path, 2, 400).unwrap();
    let kept = names(&scratch.0);
    assert_eq!(kept.len(), KEEP_SNAPSHOTS);
    assert!(kept.iter().all(|n| !n.ends_with("00000000000000000100.db")));
}

#[test]
fn a_copy_that_fails_leaves_no_file_behind() {
    let scratch = Scratch::new("partial");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    // VACUUM INTO cannot run inside a transaction, so it fails after the path checks pass.
    db.conn.execute_batch("BEGIN").unwrap();
    assert!(snapshot(&db.conn, &path, 1, 1).is_err());
    db.conn.execute_batch("ROLLBACK").unwrap();
    assert!(names(&scratch.0).is_empty());
}

#[cfg(unix)]
#[test]
fn a_backups_folder_that_is_a_link_is_refused() {
    let scratch = Scratch::new("link");
    let path = scratch.0.join("profile.db");
    let db = Db::open(&path).unwrap();
    let elsewhere = scratch.0.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, scratch.0.join("backups")).unwrap();
    assert!(snapshot(&db.conn, &path, 1, 1).is_err());
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
}
