//! The layouts of the first release. A change here is a change of what users' files hold: it needs a
//! new version and a migration from each released one (see `AGENTS.md`, "Released versions"). The
//! `.sql` files are frozen copies, never cut again from the code: a migration test starts from them.

use std::fs;
use std::path::PathBuf;

use atlas_core::app_db::{self, AppDb};
use atlas_core::{Db, backup, profile_folder};
use rusqlite::Connection;

const SCHEMA_V4: &str = include_str!("fixtures/schema_v4.sql");
const APP_SCHEMA_V1: &str = include_str!("fixtures/app_schema_v1.sql");

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-formats-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The version and every table and index, as SQLite keeps them, whatever the line ends.
fn shape(conn: &Connection) -> (i64, Vec<String>) {
    let version = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    let mut statement = conn
        .prepare("SELECT name || ': ' || ifnull(sql, '') FROM sqlite_schema ORDER BY name")
        .unwrap();
    let objects = statement
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(|o| o.unwrap().replace('\r', ""))
        .collect();
    (version, objects)
}

fn frozen(schema: &str, version: i64) -> (i64, Vec<String>) {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!("{schema} PRAGMA user_version = {version};"))
        .unwrap();
    shape(&conn)
}

#[test]
fn a_new_profile_database_is_schema_4() {
    let folder = Folder::new();
    let path = folder.0.join("profile.db");
    drop(Db::open(&path).unwrap());
    let made = shape(&Connection::open(&path).unwrap());
    assert_eq!(made, frozen(SCHEMA_V4, 4));
}

#[test]
fn a_new_app_database_is_version_1() {
    let folder = Folder::new();
    let path = folder.0.join("atlas.app.db");
    drop(AppDb::open(&path).unwrap());
    let made = shape(&Connection::open(&path).unwrap());
    assert_eq!(made, frozen(APP_SCHEMA_V1, 1));
}

#[test]
fn every_layout_keeps_its_own_number() {
    assert_eq!(app_db::VERSION, 1);
    assert_eq!(profile_folder::VERSION, 1);
    assert_eq!(backup::VERSION, 1);
}
