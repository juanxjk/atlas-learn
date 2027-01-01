use std::fs;
use std::path::PathBuf;

use atlas_core::app_db::{self, AppDb, Row};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-app-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
    fn db(&self) -> PathBuf {
        self.0.join("atlas.app.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn row(id: &str, name: &str, folder: Option<&str>, created: i64) -> Row {
    Row {
        id: id.into(),
        name: name.into(),
        folder: folder.map(String::from),
        created_at: created,
        last_opened_at: None,
    }
}

fn rejected(result: atlas_core::Result<impl std::fmt::Debug>, part: &str) {
    let message = result.unwrap_err().to_string();
    assert!(
        message.contains(part),
        "{message:?} should mention {part:?}"
    );
}

#[test]
fn profiles_are_listed_with_the_default_first_then_in_the_order_made() {
    let folder = Folder::new();
    let mut db = AppDb::open(&folder.db()).unwrap();
    db.immediate(|tx| {
        app_db::insert(tx, &row("bbbbbbbbbbbbbbbb", "Bia", None, 30))?;
        app_db::insert(tx, &row("aaaaaaaaaaaaaaaa", "Ana", None, 20))?;
        app_db::insert(tx, &row("default", "Default", None, 40))
    })
    .unwrap();
    let names: Vec<_> = db.list().unwrap().into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["Default", "Ana", "Bia"]);
    assert_eq!(db.get("aaaaaaaaaaaaaaaa").unwrap().unwrap().name, "Ana");
    assert!(db.get("nope").unwrap().is_none());
}

#[test]
fn names_and_folders_are_unique_ignoring_case() {
    let folder = Folder::new();
    let mut db = AppDb::open(&folder.db()).unwrap();
    db.immediate(|tx| app_db::insert(tx, &row("default", "Default", None, 1)))
        .unwrap();
    db.immediate(|tx| app_db::insert(tx, &row("aaaaaaaaaaaaaaaa", "Ana", Some("/Data/Ana"), 2)))
        .unwrap();
    rejected(
        db.immediate(|tx| app_db::insert(tx, &row("bbbbbbbbbbbbbbbb", "ANA", None, 3))),
        "already exists",
    );
    rejected(
        db.immediate(|tx| {
            app_db::insert(tx, &row("bbbbbbbbbbbbbbbb", "Bia", Some("/data/ana"), 3))
        }),
        "already used",
    );
    // Moving a profile onto a folder another one has is refused too.
    db.immediate(|tx| app_db::insert(tx, &row("bbbbbbbbbbbbbbbb", "Bia", None, 3)))
        .unwrap();
    rejected(
        db.immediate(|tx| app_db::set_folder(tx, "bbbbbbbbbbbbbbbb", Some("/DATA/ANA"))),
        "already used",
    );
    db.immediate(|tx| app_db::set_folder(tx, "bbbbbbbbbbbbbbbb", Some("/data/bia")))
        .unwrap();
    db.immediate(|tx| app_db::set_folder(tx, "bbbbbbbbbbbbbbbb", None))
        .unwrap();
    rejected(
        db.immediate(|tx| app_db::rename(tx, "bbbbbbbbbbbbbbbb", "ana")),
        "already exists",
    );
    db.immediate(|tx| app_db::rename(tx, "bbbbbbbbbbbbbbbb", "Beatriz"))
        .unwrap();
    rejected(
        db.immediate(|tx| app_db::rename(tx, "ffffffffffffffff", "Zed")),
        "does not exist",
    );
}

#[test]
fn what_was_used_last_and_when_is_remembered() {
    let folder = Folder::new();
    let mut db = AppDb::open(&folder.db()).unwrap();
    db.immediate(|tx| {
        app_db::insert(tx, &row("default", "Default", None, 1))?;
        app_db::set_meta(tx, "current", "default")?;
        app_db::mark_opened(tx, "default", 99)
    })
    .unwrap();
    assert_eq!(db.meta("current").unwrap().as_deref(), Some("default"));
    assert_eq!(db.get("default").unwrap().unwrap().last_opened_at, Some(99));
    db.immediate(|tx| app_db::set_meta(tx, "current", "other"))
        .unwrap();
    assert_eq!(db.meta("current").unwrap().as_deref(), Some("other"));
    db.immediate(|tx| app_db::delete_meta(tx, "current"))
        .unwrap();
    assert_eq!(db.meta("current").unwrap(), None);
}

#[test]
fn a_database_from_a_newer_version_is_refused_and_kept() {
    let folder = Folder::new();
    let conn = rusqlite::Connection::open(folder.db()).unwrap();
    conn.pragma_update(None, "user_version", 9).unwrap();
    drop(conn);
    let size = fs::metadata(folder.db()).unwrap().len();
    rejected(AppDb::open(&folder.db()), "newer version");
    assert_eq!(fs::metadata(folder.db()).unwrap().len(), size);
}

#[test]
fn two_copies_opening_a_new_file_at_once_both_get_the_tables() {
    let folder = Folder::new();
    let path = folder.db();
    let opens: Vec<_> = (0..4)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || AppDb::open(&path).map(|_| ()))
        })
        .collect();
    for open in opens {
        open.join().unwrap().unwrap();
    }
    let mut db = AppDb::open(&path).unwrap();
    db.immediate(|tx| app_db::insert(tx, &row("default", "Default", None, 1)))
        .unwrap();
}
