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

use crate::db::{OLDEST_SCHEMA_VERSION, SCHEMA_VERSION, development_build, is_development};
use crate::folders::{replace_file, write_then_place};
use crate::{Error, Result};

pub const DB_FILE: &str = "profile.db";
pub const MANIFEST_FILE: &str = "profile.json";
pub const FILES_DIR: &str = "files";
pub const LOCK_FILE: &str = "profile.lock";
const JOURNAL_FILE: &str = "profile.db-journal";
/// The folder layout version this build writes and understands.
pub const VERSION: u64 = 1;
const MAX_DEPTH: usize = 8;
const MAX_FILES: usize = 10_000;
/// Every directory entry counts towards this, whatever it is.
const MAX_ENTRIES: usize = 20_000;
/// The largest manifest that is read.
pub(crate) const MAX_MANIFEST: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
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

/// Opens a regular file that is not a link, for reading. `None` when it is something else, which
/// is then never opened: opening a FIFO would wait for ever. A file swapped for a link between the
/// check and the open is noticed where the system can tell (Unix).
pub(crate) fn open_plain(path: &Path) -> std::io::Result<Option<fs::File>> {
    let seen = fs::symlink_metadata(path)?;
    if !seen.file_type().is_file() {
        return Ok(None);
    }
    let file = fs::File::open(path)?;
    let opened = file.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (seen.dev(), seen.ino()) != (opened.dev(), opened.ino()) {
            return Ok(None);
        }
    }
    Ok(opened.is_file().then_some(file))
}

/// The bytes of a small plain file. `None` when it is not plain or is over `limit`.
pub(crate) fn read_small(path: &Path, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    let Some(file) = open_plain(path)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

pub(crate) fn newer() -> Error {
    Error::Rejected("this profile was written by a newer version of the app".into())
}

fn is_newer(manifest: &serde_json::Value) -> bool {
    manifest
        .get("version")
        .and_then(|v| v.as_u64())
        .is_some_and(|v| v > VERSION)
}

/// The manifest as JSON, whatever it holds. `None` when it cannot be read as JSON.
fn manifest_value(folder: &Path) -> Option<serde_json::Value> {
    let bytes = read_small(&folder.join(MANIFEST_FILE), MAX_MANIFEST).ok()??;
    serde_json::from_slice(&bytes).ok()
}

/// Refuses a folder whose manifest is of a newer version. One that is missing or cannot be read
/// passes: a listed profile opens without it.
pub(crate) fn refuse_newer(folder: &Path) -> Result<()> {
    match manifest_value(folder) {
        Some(value) if is_newer(&value) => Err(newer()),
        _ => Ok(()),
    }
}

/// The schema version the database says. A change that was cut off leaves a journal that a
/// read-only connection cannot roll back, and then it is read from the header of the file, so that
/// a newer or a development database is still known for what it is.
pub(crate) fn peek_version(database: &Path) -> Option<i64> {
    if !is_plain_file(database) {
        return None;
    }
    if crate::db::is_emptied(database) {
        return Some(0);
    }
    Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|conn| conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)))
        .ok()
        .or_else(|| header_version(database))
}

/// `user_version` as the header of a SQLite file holds it.
pub(crate) fn header_version(database: &Path) -> Option<i64> {
    use std::io::Read;
    let mut header = [0u8; 64];
    open_plain(database).ok()??.read_exact(&mut header).ok()?;
    let version = header[60..].try_into().ok()?;
    header
        .starts_with(b"SQLite format 3\0")
        .then(|| i64::from(i32::from_be_bytes(version)))
}

/// The manifest or the database says a newer version wrote this folder.
pub(crate) fn holds_newer(folder: &Path) -> bool {
    refuse_newer(folder).is_err()
        || peek_version(&db_path(folder)).is_some_and(|version| version > SCHEMA_VERSION)
}

/// The database was made by a development build before the first release.
pub(crate) fn holds_development(folder: &Path) -> bool {
    peek_version(&db_path(folder)).is_some_and(is_development)
}

/// The name in the manifest, of whatever version it is.
pub(crate) fn any_name(folder: &Path) -> Option<String> {
    Some(manifest_value(folder)?.get("name")?.as_str()?.to_string())
}

/// A change that was cut off is still to be rolled back, so the database cannot be judged read-only.
pub(crate) fn has_journal(folder: &Path) -> bool {
    fs::metadata(folder.join(JOURNAL_FILE)).is_ok_and(|m| m.len() > 0)
}

/// `None` when there is no manifest. A newer `version` is refused, and so is a development
/// build's, which called it `format`.
pub fn read_manifest(folder: &Path) -> Result<Option<Manifest>> {
    let not_a_profile = || Error::Rejected("that folder does not hold a profile".into());
    let bytes = match read_small(&folder.join(MANIFEST_FILE), MAX_MANIFEST) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Err(not_a_profile()),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| not_a_profile())?;
    if is_newer(&value) {
        return Err(newer());
    }
    if value.get("version").is_none() && value.get("format").is_some() {
        return Err(development_build());
    }
    let manifest: Manifest = serde_json::from_value(value).map_err(|_| not_a_profile())?;
    Ok(Some(manifest))
}

/// Whether a field would leave the written manifest unreadable ([`crate::format::reserved_name`]).
fn unreadable(name: &str, value: &serde_json::Value) -> bool {
    use serde_json::Value;
    fn inside(value: &Value) -> bool {
        match value {
            Value::Object(map) => map.iter().any(|(n, v)| unreadable(n, v)),
            Value::Array(list) => list.iter().any(inside),
            _ => false,
        }
    }
    crate::format::reserved_name(name) || inside(value)
}

/// The bytes to write in `folder`. Fields of the manifest already there that this version does not
/// know are kept, and a newer manifest is never written over.
fn manifest_bytes(folder: &Path, manifest: &Manifest) -> Result<Vec<u8>> {
    let kept = match manifest_value(folder) {
        Some(value) if is_newer(&value) => return Err(newer()),
        Some(serde_json::Value::Object(mut fields)) => {
            for known in ["version", "id", "name"] {
                fields.remove(known);
            }
            fields.retain(|name, value| !unreadable(name, value));
            fields
        }
        _ => serde_json::Map::new(),
    };
    if kept.is_empty() {
        return Ok(serde_json::to_vec_pretty(manifest)?);
    }
    let mut value = serde_json::to_value(manifest)?;
    if let Some(fields) = value.as_object_mut() {
        fields.extend(kept);
    }
    let pretty = serde_json::to_vec_pretty(&value)?;
    // Indented, a manifest near the limit would no longer be read.
    if pretty.len() as u64 <= MAX_MANIFEST {
        Ok(pretty)
    } else {
        Ok(serde_json::to_vec(&value)?)
    }
}

pub fn write_manifest(folder: &Path, manifest: &Manifest) -> Result<()> {
    replace_file(
        &folder.join(MANIFEST_FILE),
        &manifest_bytes(folder, manifest)?,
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
        let bytes = manifest_bytes(from.unwrap_or(to), manifest)?;
        write_then_place(&manifest_path, |_, file| {
            use std::io::Write;
            Ok(file.write_all(&bytes)?)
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

/// The regular files under `from`, copied into new files. Symbolic links are skipped, never
/// followed, and `from` itself must be a plain folder. The tree is walked and its limits checked before anything is copied, so a refusal is quick and leaves nothing.
pub(crate) fn copy_files(from: &Path, to: &Path, made: &mut Vec<PathBuf>) -> Result<()> {
    copy_files_until(from, to, made, &|| false)
}

/// [`copy_files`], giving up once `stop` says so. What was copied by then is in `made`.
pub(crate) fn copy_files_until(
    from: &Path,
    to: &Path,
    made: &mut Vec<PathBuf>,
    stop: &dyn Fn() -> bool,
) -> Result<()> {
    let mut folders = vec![to.to_path_buf()];
    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut pending = vec![(from.to_path_buf(), to.to_path_buf(), 0_usize)];
    let mut seen = 0_usize;
    match fs::symlink_metadata(from) {
        Ok(found) if !found.is_dir() => {
            return Err(Error::Rejected(
                "the files folder of this profile is not a plain folder".into(),
            ));
        }
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    }
    while let Some((source, target, depth)) = pending.pop() {
        let entries = match fs::read_dir(&source) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let entry = entry?;
            seen += 1;
            if seen > MAX_ENTRIES {
                return Err(Error::Rejected(
                    "this profile has too many files to copy".into(),
                ));
            }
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
        write_then_place(&destination, |_, file| {
            let Some(mut from) = open_plain(&source)? else {
                return Err(Error::Rejected(
                    "a file of this profile changed while it was being copied".into(),
                ));
            };
            // Into a new file, so a mode such as read-only is not carried over.
            crate::backup::copy_until(&mut from, file, stop)?;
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
    check_folder(folder)
}

fn check_folder(folder: &Path) -> Result<Manifest> {
    if fs::symlink_metadata(folder.join(crate::backup::BACKUP_FILE)).is_ok() {
        return Err(Error::Rejected(
            "that folder is a backup; use Restore a backup".into(),
        ));
    }
    let manifest = read_manifest(folder)?
        .ok_or_else(|| Error::Rejected("that folder does not hold a profile".into()))?;
    check_database(folder, true)?;
    Ok(manifest)
}

/// A whole database of this build beside a manifest that cannot be read and does not name another
/// profile: what a listed profile opens with, so a rebuilt list takes it back. A missing manifest
/// does not count: a move that stopped half way leaves a database without one.
pub(crate) fn has_damaged_manifest_only(folder: &Path, id: &str) -> bool {
    let named = manifest_value(folder).and_then(|v| Some(v.get("id")?.as_str()?.to_string()));
    fs::symlink_metadata(folder.join(MANIFEST_FILE)).is_ok()
        && read_manifest(folder).is_err()
        && named.is_none_or(|named| named == id)
        && check_database(folder, false).is_ok()
}

fn check_database(folder: &Path, strict: bool) -> Result<()> {
    let db = db_path(folder);
    let unreadable = || Error::Rejected("that folder does not hold a readable profile".into());
    if !is_plain_file(&db) || crate::db::is_emptied(&db) {
        return Err(unreadable());
    }
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| unreadable())?;
    conn.execute_batch("PRAGMA trusted_schema = OFF;")
        .map_err(|_| unreadable())?;
    conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
        .map_err(|_| unreadable())?;
    // Asked of the header when the database cannot be read as it is, so the refusal says why.
    let asked: Option<i64> = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .ok();
    let version = asked
        .or_else(|| header_version(&db))
        .ok_or_else(unreadable)?;
    if version > SCHEMA_VERSION {
        return Err(Error::Rejected(
            "this profile was written by a newer version of the app".into(),
        ));
    }
    if is_development(version) {
        return Err(development_build());
    }
    if version < OLDEST_SCHEMA_VERSION {
        return Err(unreadable());
    }
    // A change that was cut off keeps a read-only connection from reading anything.
    if asked.is_none() && has_journal(folder) {
        return Err(Error::Rejected(
            "this copy has an unfinished change; if you still have the original, open it in Atlas Learn, close it and copy it again; if this is your only copy, Help, \"Profiles and your data\", says how to recover it".into(),
        ));
    }
    // Before anything reads the data, and so before a check that would run a rule of its own.
    if strict {
        crate::schema_check::check(&conn)?;
    }
    let answer: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|_| unreadable())?;
    if answer != "ok" {
        return Err(unreadable());
    }
    Ok(())
}

/// Gives the database, manifest and `files/` an inert name, so the folder no longer looks like a
/// profile and can hold one again. Nothing is deleted.
pub fn set_aside(folder: &Path, stamp: i64) -> Result<()> {
    for name in [
        DB_FILE,
        "profile.db-wal",
        "profile.db-shm",
        JOURNAL_FILE,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(label: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "atlas-folder-{label}-{:016x}",
            rand::random::<u64>()
        ));
        fs::create_dir_all(folder.join(FILES_DIR)).unwrap();
        folder
    }

    /// Case 33 of the backup plan: a linked `files/` or file is not followed.
    #[cfg(unix)]
    #[test]
    fn a_linked_files_folder_or_file_is_not_followed() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (from, to, outside) = (folder("from"), folder("to"), folder("outside"));
        fs::write(outside.join("secret"), "s").unwrap();
        fs::write(from.join("files/plain"), "p").unwrap();
        fs::set_permissions(from.join("files/plain"), fs::Permissions::from_mode(0o444)).unwrap();
        symlink(outside.join("secret"), from.join("files/link")).unwrap();
        let mut made = Vec::new();
        copy_files(&from.join(FILES_DIR), &to.join(FILES_DIR), &mut made).unwrap();
        assert!(!to.join("files/link").exists());
        let copied = fs::metadata(to.join("files/plain")).unwrap();
        assert!(!copied.permissions().readonly());

        fs::remove_dir_all(from.join(FILES_DIR)).unwrap();
        symlink(&outside, from.join(FILES_DIR)).unwrap();
        let again = folder("again");
        assert!(copy_files(&from.join(FILES_DIR), &again.join(FILES_DIR), &mut made).is_err());
        assert!(!again.join("files/secret").exists());
        for folder in [from, to, outside, again] {
            fs::remove_dir_all(folder).unwrap();
        }
    }

    /// Case 47: a manifest that is a link or a FIFO is refused at once.
    #[cfg(unix)]
    #[test]
    fn a_manifest_that_is_not_a_small_plain_file_is_refused_without_waiting() {
        let target = folder("manifest");
        let manifest = target.join(MANIFEST_FILE);
        let made = std::process::Command::new("mkfifo")
            .arg(&manifest)
            .status()
            .unwrap();
        assert!(made.success());
        assert!(read_manifest(&target).is_err());
        fs::remove_file(&manifest).unwrap();
        let real = target.join("real.json");
        fs::write(&real, br#"{"version":1,"id":"default","name":"A"}"#).unwrap();
        std::os::unix::fs::symlink(&real, &manifest).unwrap();
        assert!(read_manifest(&target).is_err());
        fs::remove_dir_all(target).unwrap();
    }

    #[test]
    fn a_manifest_that_is_too_large_is_refused() {
        let target = folder("large-manifest");
        let manifest = target.join(MANIFEST_FILE);
        // Trailing spaces are still valid JSON, so only the size can refuse it.
        let mut bytes = br#"{"version":1,"id":"default","name":"A"}"#.to_vec();
        bytes.resize(MAX_MANIFEST as usize, b' ');
        fs::write(&manifest, &bytes).unwrap();
        assert!(read_manifest(&target).unwrap().is_some());
        bytes.push(b' ');
        fs::write(&manifest, &bytes).unwrap();
        assert!(read_manifest(&target).is_err());
        fs::remove_dir_all(target).unwrap();
    }
}
