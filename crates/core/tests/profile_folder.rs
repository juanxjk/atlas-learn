use std::fs;
use std::path::{Path, PathBuf};

use atlas_core::profile_folder::{self as pf, Manifest};
use atlas_core::{Db, ImportOptions};
use rusqlite::{Connection, OpenFlags};

const NOW: i64 = 1_800_000_000;
const MINE: &str =
    r#"{"version":1,"topic":["Mine"],"items":[{"type":"card","front":"q","back":"a"}]}"#;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-pf-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(fs::canonicalize(path).unwrap())
    }
    fn dir(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn manifest(id: &str) -> Manifest {
    Manifest {
        version: pf::VERSION,
        id: id.into(),
        name: "Ana".into(),
    }
}

/// A profile folder with a database that holds one topic.
fn profile(folder: &Path) -> Manifest {
    let m = manifest("aaaaaaaaaaaaaaaa");
    pf::create_layout(folder, &m).unwrap();
    let mut db = Db::open(&pf::db_path(folder)).unwrap();
    let options = ImportOptions {
        create_topics: true,
        update_existing: false,
    };
    db.import(MINE, "test", options, NOW).unwrap();
    m
}

fn topics(path: &Path) -> Vec<String> {
    Db::open(path)
        .unwrap()
        .topics(NOW)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect()
}

fn rejected(result: atlas_core::Result<impl std::fmt::Debug>, part: &str) {
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(part),
        "{message:?} should mention {part:?}"
    );
}

fn ro(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

#[test]
fn the_layout_and_manifest_round_trip_and_a_newer_format_is_refused() {
    let folder = Folder::new();
    let p = folder.dir("p");
    assert!(!pf::holds_profile(&p));
    assert_eq!(pf::read_manifest(&p).unwrap(), None);
    let m = manifest("default");
    pf::create_layout(&p, &m).unwrap();
    assert!(p.join("files").is_dir() && pf::holds_profile(&p));
    assert_eq!(pf::read_manifest(&p).unwrap(), Some(m.clone()));
    // Renaming rewrites it in place.
    let renamed = Manifest {
        name: "Bia".into(),
        ..m
    };
    pf::write_manifest(&p, &renamed).unwrap();
    assert_eq!(pf::read_manifest(&p).unwrap().unwrap().name, "Bia");

    fs::write(
        p.join("profile.json"),
        br#"{"version":99,"id":"x","name":"y"}"#,
    )
    .unwrap();
    rejected(pf::read_manifest(&p), "newer version");
    fs::write(p.join("profile.json"), b"not json").unwrap();
    rejected(pf::read_manifest(&p), "does not hold a profile");
}

#[test]
fn copying_keeps_the_database_the_manifest_and_the_files() {
    let folder = Folder::new();
    let from = folder.dir("from");
    let m = profile(&from);
    fs::create_dir_all(from.join("files/pics")).unwrap();
    fs::write(from.join("files/a.txt"), b"hello").unwrap();
    fs::write(from.join("files/pics/b.png"), b"png").unwrap();
    let to = folder.dir("to");

    let made = pf::copy_into(&ro(&pf::db_path(&from)), Some(&from), &to, &m).unwrap();
    assert_eq!(made.len(), 4);
    assert_eq!(topics(&pf::db_path(&to)), ["Mine"]);
    assert_eq!(pf::read_manifest(&to).unwrap(), Some(m));
    assert_eq!(fs::read(to.join("files/a.txt")).unwrap(), b"hello");
    assert_eq!(fs::read(to.join("files/pics/b.png")).unwrap(), b"png");
    assert!(pf::check_foreign(&to).is_ok());
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_in_files_is_skipped_and_never_followed() {
    let folder = Folder::new();
    let from = folder.dir("from");
    let m = profile(&from);
    let secret = folder.0.join("secret.txt");
    fs::write(&secret, b"private").unwrap();
    std::os::unix::fs::symlink(&secret, from.join("files/link.txt")).unwrap();
    std::os::unix::fs::symlink(folder.0.join("from"), from.join("files/loop")).unwrap();
    let to = folder.dir("to");

    pf::copy_into(&ro(&pf::db_path(&from)), Some(&from), &to, &m).unwrap();
    assert!(!to.join("files/link.txt").exists());
    assert!(!to.join("files/loop").exists());
}

#[test]
fn a_too_deep_or_too_large_tree_is_refused_and_leaves_nothing() {
    let folder = Folder::new();
    let from = folder.dir("from");
    let m = profile(&from);
    let mut deep = from.join("files");
    for n in 0..10 {
        deep = deep.join(format!("d{n}"));
    }
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("x"), b"x").unwrap();
    let to = folder.dir("to");
    rejected(
        pf::copy_into(&ro(&pf::db_path(&from)), Some(&from), &to, &m),
        "nested too deeply",
    );
    assert!(!pf::db_path(&to).exists() && !to.join("profile.json").exists());

    let from = folder.dir("many");
    let m = profile(&from);
    for n in 0..10_001 {
        fs::write(from.join("files").join(format!("f{n}")), b"").unwrap();
    }
    let to = folder.dir("to2");
    rejected(
        pf::copy_into(&ro(&pf::db_path(&from)), Some(&from), &to, &m),
        "too many files",
    );
    assert!(!pf::db_path(&to).exists());
}

#[test]
fn a_file_already_in_the_target_is_never_replaced() {
    let folder = Folder::new();
    let from = folder.dir("from");
    let m = profile(&from);
    let to = folder.dir("to");
    fs::write(pf::db_path(&to), b"someone else's").unwrap();
    assert!(pf::copy_into(&ro(&pf::db_path(&from)), Some(&from), &to, &m).is_err());
    assert_eq!(fs::read(pf::db_path(&to)).unwrap(), b"someone else's");
}

#[test]
fn a_foreign_folder_is_checked_before_it_is_used() {
    let folder = Folder::new();
    let p = folder.dir("p");
    rejected(pf::check_foreign(&p), "does not hold a profile");
    let m = profile(&p);
    assert_eq!(pf::check_foreign(&p).unwrap(), m);

    // A manifest without a database, a database that is not one, a newer schema.
    let q = folder.dir("q");
    pf::create_layout(&q, &m).unwrap();
    rejected(pf::check_foreign(&q), "readable profile");
    fs::write(pf::db_path(&q), b"this is not a database at all").unwrap();
    rejected(pf::check_foreign(&q), "readable profile");
    fs::remove_file(pf::db_path(&q)).unwrap();
    let conn = Connection::open(pf::db_path(&q)).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    rejected(pf::check_foreign(&q), "newer version");
}

#[test]
fn setting_aside_renames_the_database_and_manifest_and_nothing_else() {
    let folder = Folder::new();
    let p = folder.dir("p");
    profile(&p);
    fs::write(p.join("files/keep.txt"), b"k").unwrap();
    pf::set_aside(&p, 77).unwrap();
    assert!(!pf::holds_profile(&p));
    assert!(p.join("profile.db.moved-77").exists());
    assert!(p.join("profile.json.moved-77").exists());
    assert!(p.join("files.moved-77/keep.txt").exists());
    assert!(!p.join("files").exists());
    // Again later: a name that is taken gets a counter, nothing is overwritten.
    profile(&p);
    pf::set_aside(&p, 77).unwrap();
    assert!(p.join("profile.db.moved-77-1").exists());
}

#[test]
fn only_one_process_owns_a_profile_folder() {
    let folder = Folder::new();
    let p = folder.dir("p");
    let first = pf::lock(&p).unwrap();
    assert!(first.is_some());
    assert!(pf::lock(&p).unwrap().is_none(), "held elsewhere");
    drop(first);
    assert!(pf::lock(&p).unwrap().is_some());
}

#[test]
fn a_manifest_written_with_the_old_field_name_is_still_read() {
    let folder = Folder::new();
    let p = folder.dir("p");
    fs::write(
        p.join("profile.json"),
        br#"{"format":1,"id":"x","name":"y"}"#,
    )
    .unwrap();
    assert_eq!(pf::read_manifest(&p).unwrap().unwrap().version, 1);
    fs::write(
        p.join("profile.json"),
        br#"{"format":99,"id":"x","name":"y"}"#,
    )
    .unwrap();
    rejected(pf::read_manifest(&p), "newer version");
}
