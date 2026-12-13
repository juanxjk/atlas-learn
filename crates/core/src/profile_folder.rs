//! The folder that holds one profile.
//!
//! ```text
//! <profile folder>/
//!   profile.json   manifest: { "version": 1, "id": "...", "name": "..." }
//!   profile.db     the profile's SQLite database (and -wal, -shm while open)
//!   files/         files that belong to the profile (empty today)
//! ```
//!
//! Every name here is fixed; none comes from user text. A folder is easy to export
//! as a zip, and the manifest's `version` is what an import can rely on.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::db::{OLDEST_SCHEMA_VERSION, SCHEMA_VERSION};
use crate::folders::{replace_file, write_then_place};
use crate::{Error, Result};

pub const DB_FILE: &str = "profile.db";
pub const MANIFEST_FILE: &str = "profile.json";
pub const FILES_DIR: &str = "files";
pub const LOCK_FILE: &str = "profile.lock";
/// The folder layout version this build writes and understands.
pub const VERSION: u64 = 1;
const MAX_DEPTH: usize = 8;
const MAX_FILES: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Called `format` in manifests written while this was being built; both are read.
    #[serde(alias = "format")]
    pub version: u64,
    pub id: String,
    pub name: String,
}

pub fn db_path(folder: &Path) -> PathBuf {
    folder.join(DB_FILE)
}

/// The folder holds a profile, or part of one.
pub fn holds_profile(folder: &Path) -> bool {
    folder.join(DB_FILE).exists() || folder.join(MANIFEST_FILE).exists()
}

/// `None` when there is no manifest. A newer `format` is refused.
pub fn read_manifest(folder: &Path) -> Result<Option<Manifest>> {
    let bytes = match fs::read(folder.join(MANIFEST_FILE)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let not_a_profile = || Error::Rejected("that folder does not hold a profile".into());
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| not_a_profile())?;
    let version = value.get("version").or_else(|| value.get("format"));
    if version
        .and_then(|v| v.as_u64())
        .is_some_and(|v| v > VERSION)
    {
        return Err(Error::Rejected(
            "this profile was written by a newer version of the app".into(),
        ));
    }
    let manifest: Manifest = serde_json::from_value(value).map_err(|_| not_a_profile())?;
    Ok(Some(manifest))
}

pub fn write_manifest(folder: &Path, manifest: &Manifest) -> Result<()> {
    replace_file(
        &folder.join(MANIFEST_FILE),
        &serde_json::to_vec_pretty(manifest)?,
    )
}

/// Makes the folder, `files/` and the manifest. The database is made when the profile is opened.
pub fn create_layout(folder: &Path, manifest: &Manifest) -> Result<()> {
    fs::create_dir_all(folder.join(FILES_DIR))?;
    write_manifest(folder, manifest)
}

/// Copies a profile into `to`: the database from `source` (a consistent copy, WAL content
/// included), the manifest, and, when `from` is a profile folder, the regular files under its `files/`. Every file goes through a
/// temporary name, and none that is already there is replaced. Returns the files placed, so a
/// caller can remove them if a later step fails; on failure here they are already removed.
pub fn copy_into(
    source: &Connection,
    from: Option<&Path>,
    to: &Path,
    manifest: &Manifest,
) -> Result<Vec<PathBuf>> {
    let mut made: Vec<PathBuf> = Vec::new();
    let result = (|| -> Result<()> {
        fs::create_dir_all(to.join(FILES_DIR))?;
        let db = db_path(to);
        write_then_place(&db, |temporary, _| {
            let target = temporary
                .to_str()
                .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
            source.execute("VACUUM INTO ?1", [target])?;
            quick_check(temporary)
        })?;
        made.push(db);
        let manifest_path = to.join(MANIFEST_FILE);
        write_then_place(&manifest_path, |_, file| {
            use std::io::Write;
            Ok(file.write_all(&serde_json::to_vec_pretty(manifest)?)?)
        })?;
        made.push(manifest_path);
        match from {
            Some(from) => copy_files(&from.join(FILES_DIR), &to.join(FILES_DIR), &mut made),
            None => Ok(()),
        }
    })();
    if result.is_err() {
        for file in &made {
            let _ = fs::remove_file(file);
        }
        return result.map(|()| Vec::new());
    }
    Ok(made)
}

/// The regular files under `from`, copied. Symbolic links are skipped, never followed. The tree is
/// walked and its limits checked before anything is copied, so a refusal is quick and leaves nothing.
fn copy_files(from: &Path, to: &Path, made: &mut Vec<PathBuf>) -> Result<()> {
    let mut folders = vec![to.to_path_buf()];
    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut pending = vec![(from.to_path_buf(), to.to_path_buf(), 0_usize)];
    while let Some((source, target, depth)) = pending.pop() {
        let entries = match fs::read_dir(&source) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let entry = entry?;
            let kind = fs::symlink_metadata(entry.path())?.file_type();
            let destination = target.join(entry.file_name());
            if kind.is_dir() {
                if depth + 1 > MAX_DEPTH {
                    return Err(Error::Rejected(
                        "this profile has folders nested too deeply to copy".into(),
                    ));
                }
                folders.push(destination.clone());
                pending.push((entry.path(), destination, depth + 1));
            } else if kind.is_file() {
                if files.len() >= MAX_FILES {
                    return Err(Error::Rejected(
                        "this profile has too many files to copy".into(),
                    ));
                }
                files.push((entry.path(), destination));
            }
        }
    }
    for folder in folders {
        fs::create_dir_all(folder)?;
    }
    for (source, destination) in files {
        write_then_place(&destination, |temporary, _| {
            fs::copy(&source, temporary)?;
            Ok(())
        })?;
        made.push(destination);
    }
    Ok(())
}

/// `PRAGMA quick_check` on a database file, read-only.
fn quick_check(path: &Path) -> Result<()> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let answer: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if answer != "ok" {
        return Err(Error::Rejected(
            "the copy of the database did not pass its integrity check".into(),
        ));
    }
    Ok(())
}

/// A regular file that is not a link: a link in a profile folder could lead to another profile's
/// database.
pub fn is_plain_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

/// Checks a folder the user points at before it is used as a profile. Its database never went
/// through import validation, so it is opened read-only with the schema not trusted.
pub fn check_foreign(folder: &Path) -> Result<Manifest> {
    let manifest = read_manifest(folder)?
        .ok_or_else(|| Error::Rejected("that folder does not hold a profile".into()))?;
    let db = db_path(folder);
    let unreadable = || Error::Rejected("that folder does not hold a readable profile".into());
    if !is_plain_file(&db) {
        return Err(unreadable());
    }
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| unreadable())?;
    conn.execute_batch("PRAGMA trusted_schema = OFF;")
        .map_err(|_| unreadable())?;
    conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
        .map_err(|_| unreadable())?;
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|_| unreadable())?;
    if version > SCHEMA_VERSION {
        return Err(Error::Rejected(
            "this profile was written by a newer version of the app".into(),
        ));
    }
    if version < OLDEST_SCHEMA_VERSION {
        return Err(unreadable());
    }
    let answer: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|_| unreadable())?;
    if answer != "ok" {
        return Err(unreadable());
    }
    Ok(manifest)
}

/// Gives the database, manifest and `files/` an inert name, so the folder no longer looks like a
/// profile and can hold one again. Nothing is deleted.
pub fn set_aside(folder: &Path, stamp: i64) -> Result<()> {
    for name in [
        DB_FILE,
        "profile.db-wal",
        "profile.db-shm",
        MANIFEST_FILE,
        FILES_DIR,
    ] {
        let from = folder.join(name);
        if !from.exists() {
            continue;
        }
        let to = (0_u32..)
            .map(|n| {
                if n == 0 {
                    folder.join(format!("{name}.moved-{stamp}"))
                } else {
                    folder.join(format!("{name}.moved-{stamp}-{n}"))
                }
            })
            .find(|p| !p.exists())
            .expect("the range does not end");
        fs::rename(from, to)?;
    }
    Ok(())
}

/// A lock on the folder for as long as the returned file is held. `None` when another process holds it.
pub fn lock(folder: &Path) -> Result<Option<fs::File>> {
    fs::create_dir_all(folder)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(LOCK_FILE))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}
