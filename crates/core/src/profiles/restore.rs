//! Turning a backup, or a profile folder copied by hand, into a new profile.
//!
//! **A restore always makes a new profile: no path here writes to, renames or removes a profile
//! that is there, or writes to the backup.** SQLite is never opened inside what the user picked,
//! which may be in WAL mode or crafted: everything happens on a copy in a locked folder of the
//! app's own, and what was previewed is exactly what is restored.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::backup::{BACKUP_FILE, KIND, Limits, VERSION, list_files};
use crate::db::{OLDEST_SCHEMA_VERSION, SCHEMA_VERSION};
use crate::profile_folder::{self, DB_FILE, FILES_DIR, LOCK_FILE, MANIFEST_FILE, Manifest};
use crate::profiles::{self, Agents, Figures, Profile, Profiles};
use crate::{Db, Error, Result};

const WAL_FILE: &str = "profile.db-wal";
const JOURNAL_FILE: &str = "profile.db-journal";
/// In a folder from the moment it is staged until its row is committed.
const MARKER: &str = ".restoring";
const STAGING: &str = ".restoring-";
const DELETING: &str = ".deleting-";
/// `meta` key in the app database, with the id after it: a restore that has not listed its profile.
/// It is what proves that a folder under an id is a restore's own, unfinished.
pub(crate) const PENDING: &str = "restoring:";

/// What a backup holds, for the user to look at before restoring it.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    /// The name proposed for the new profile.
    pub name: String,
    /// When the backup was made, when it says so. A copy made by hand does not.
    pub made_at: Option<i64>,
    /// The version of the app that made it.
    pub app: Option<String>,
    /// `None` when they could not be counted.
    pub figures: Option<Figures>,
    /// Fewer files are there than the backup says it held.
    pub files_missing: bool,
    /// Some rows name rows that are not there.
    pub broken_references: bool,
}

/// A checked copy of a backup, waiting to be restored. Dropping it removes the copy.
#[derive(Debug)]
pub struct Staged {
    staging: Staging,
    pub preview: Preview,
}

/// A locked folder of the app's own, under a name a sweep knows. Dropping it removes it.
#[derive(Debug)]
pub(crate) struct Staging {
    pub(crate) folder: PathBuf,
    id: String,
    lock: Option<File>,
}

impl Drop for Staging {
    fn drop(&mut self) {
        // The folder is under a name only this value uses, and holds only what it copied.
        if self.lock.take().is_some() {
            // A sweep takes what this cannot.
            crate::folders::remove_patiently(&self.folder);
        }
    }
}

fn rejected(message: &str) -> Error {
    Error::Rejected(message.into())
}

fn damaged() -> Error {
    rejected("the database of this backup is damaged")
}

fn newer() -> Error {
    rejected("this backup was made by a newer version of the app; update the app")
}

fn too_large() -> Error {
    rejected("this backup is too large to restore")
}

/// The limits are shared with backing up, whose message would be wrong here.
fn restoring(error: Error) -> Error {
    match error {
        Error::Rejected(m) if m.contains("too large to back up") => too_large(),
        other => other,
    }
}

fn not_a_backup() -> Error {
    rejected("that folder is not a backup")
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

const PIECE: u64 = 1024 * 1024;

/// Ends the copying once `stop` is set: the preview it was for is no longer wanted.
pub fn check_stop(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Relaxed) {
        return Err(rejected("the restore was cancelled"));
    }
    Ok(())
}

/// Copies a plain file into a new one, counting what is read against what is left of the limit.
fn copy_capped(from: &Path, to: &Path, left: &mut u64, stop: &AtomicBool) -> Result<()> {
    check_stop(stop)?;
    let source = profile_folder::open_plain(from)?
        .ok_or_else(|| rejected("a file of this backup is not a plain file"))?;
    let mut source = source.take(left.saturating_add(1));
    let mut target = OpenOptions::new().write(true).create_new(true).open(to)?;
    // A piece at a time, so a large file can be stopped half way. `io::copy` keeps the system's
    // fast copy within a piece.
    let mut copied = 0;
    loop {
        check_stop(stop)?;
        let piece = std::io::copy(&mut (&mut source).take(PIECE), &mut target)?;
        if piece == 0 {
            break;
        }
        copied += piece;
    }
    *left = left.checked_sub(copied).ok_or_else(too_large)?;
    Ok(())
}

/// Size and time of the database and its log, to notice a folder that is being written.
fn state(folder: &Path) -> [Option<(u64, Option<SystemTime>)>; 2] {
    [DB_FILE, WAL_FILE].map(|name| {
        fs::symlink_metadata(folder.join(name))
            .ok()
            .map(|m| (m.len(), m.modified().ok()))
    })
}

/// The JSON of a small plain file, with or without a byte order mark.
fn read_json(path: &Path) -> Result<serde_json::Value> {
    let bytes =
        profile_folder::read_small(path, profile_folder::MAX_MANIFEST)?.ok_or_else(not_a_backup)?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|_| not_a_backup())
}

/// What `backup.json`, or the manifest of a copy made by hand, says.
struct Says {
    name: Option<String>,
    made_at: Option<i64>,
    app: Option<String>,
    files: Option<(u64, u64)>,
}

fn says(folder: &Path) -> Result<Says> {
    let backup = folder.join(BACKUP_FILE);
    if exists(&backup) {
        let value = read_json(&backup)?;
        if value["kind"] != KIND {
            return Err(not_a_backup());
        }
        match value["version"].as_u64() {
            Some(VERSION) => {}
            Some(v) if v > VERSION => return Err(newer()),
            _ => return Err(not_a_backup()),
        }
        if value["schema"].as_i64().is_some_and(|v| v > SCHEMA_VERSION) {
            return Err(newer());
        }
        Ok(Says {
            name: value["profile"]["name"].as_str().map(String::from),
            made_at: value["made_at"].as_i64().and_then(profiles::shown_time),
            app: value["app"]
                .as_str()
                .filter(|a| {
                    (1..=40).contains(&a.chars().count())
                        && !a
                            .chars()
                            .any(|c| c.is_control() || crate::format::invisible(c))
                })
                .map(String::from),
            files: value["files"]["count"]
                .as_u64()
                .zip(value["files"]["bytes"].as_u64()),
        })
    } else if exists(&folder.join(MANIFEST_FILE)) {
        let manifest = profile_folder::read_manifest(folder)?.ok_or_else(not_a_backup)?;
        Ok(Says {
            name: Some(manifest.name),
            made_at: None,
            app: None,
            files: None,
        })
    } else {
        Err(not_a_backup())
    }
}

/// The copy, opened as a file from elsewhere: nothing in it is trusted to run.
fn hardened(db: &Path) -> Result<Connection> {
    // SQLite refuses a link anywhere in the path, and the way to the app's own folder may hold
    // one (a moved data folder, `/var` on macOS). Only the file itself must not be a link.
    let folder = db.parent().ok_or_else(damaged)?;
    let db = fs::canonicalize(folder)?.join(db.file_name().ok_or_else(damaged)?);
    let conn = Connection::open_with_flags(
        &db,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    conn.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA cell_size_check = ON;")?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.query_row("PRAGMA mmap_size = 0", [], |_| Ok(()))?;
    Ok(conn)
}

/// Checks the staged database: its version, then its schema, and only then its data.
fn inspect(db: &Path) -> Result<(Option<Figures>, bool)> {
    // Any failure of SQLite here means the file is not a database that can be used.
    let sql = |e: Error| match e {
        Error::Sql(_) => damaged(),
        other => other,
    };
    (|| -> Result<(Option<Figures>, bool)> {
        let mut conn = hardened(db)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(newer());
        }
        if crate::db::is_development(version) {
            return Err(crate::db::development_build());
        }
        if version < OLDEST_SCHEMA_VERSION {
            return Err(damaged());
        }
        crate::schema_check::check(&conn)?;
        let answer: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if answer != "ok" {
            return Err(damaged());
        }
        let broken = conn.prepare("PRAGMA foreign_key_check")?.exists([])?;
        // One row that cannot be counted does not stop what may be the only copy.
        let figures = profiles::count(&mut conn).ok().flatten();
        Ok((figures, broken))
    })()
    .map_err(sql)
}

impl Profiles {
    /// Copies a backup folder, or a profile folder copied by hand, and checks the copy.
    pub fn stage_backup(&self, source: &Path) -> Result<Staged> {
        self.stage_backup_within(source, Limits::default())
    }

    pub fn stage_backup_within(&self, source: &Path, limits: Limits) -> Result<Staged> {
        self.stage_backup_until(source, limits, &AtomicBool::new(false))
    }

    /// [`Self::stage_backup_within`], giving up and removing the copy once `stop` is set.
    pub fn stage_backup_until(
        &self,
        source: &Path,
        limits: Limits,
        stop: &AtomicBool,
    ) -> Result<Staged> {
        let source = fs::canonicalize(source).map_err(|e| match e.kind() {
            ErrorKind::NotFound => rejected("the folder does not exist"),
            _ => e.into(),
        })?;
        self.refuse_live(&source)?;
        let by_hand = !exists(&source.join(BACKUP_FILE));
        self.stage_with_until(limits, stop, |staging| {
            if by_hand && !exists(&source.join(MANIFEST_FILE)) {
                return Err(wrong_folder(&source));
            }
            if fs::metadata(source.join(JOURNAL_FILE)).is_ok_and(|m| m.len() > 0) {
                // Never copied: opening one rolls it back, and a crafted journal can name a
                // file elsewhere.
                return Err(rejected(
                    "this copy has an unfinished change; if you still have the original, open it in Atlas Learn, close it and copy it again; if this is your only copy, Help, \"Profiles and your data\", says how to recover it",
                ));
            }
            // Read before the copy, so a refusal is quick.
            says(&source)?;
            let before = state(&source);
            let files = list_files(&source.join(FILES_DIR), limits).map_err(restoring)?;
            let mut left = limits.bytes;
            for name in [BACKUP_FILE, MANIFEST_FILE] {
                if exists(&source.join(name)) {
                    let mut small = profile_folder::MAX_MANIFEST;
                    copy_capped(&source.join(name), &staging.join(name), &mut small, stop)?;
                }
            }
            if !exists(&source.join(DB_FILE)) {
                return Err(rejected("this backup has no database"));
            }
            copy_capped(&source.join(DB_FILE), &staging.join(DB_FILE), &mut left, stop)?;
            if exists(&source.join(WAL_FILE)) {
                copy_capped(&source.join(WAL_FILE), &staging.join(WAL_FILE), &mut left, stop)?;
            }
            for (file, _) in &files {
                let to = staging.join(FILES_DIR).join(file);
                if let Some(folder) = to.parent() {
                    fs::create_dir_all(folder)?;
                }
                copy_capped(&source.join(FILES_DIR).join(file), &to, &mut left, stop)?;
            }
            if by_hand && state(&source) != before {
                return Err(rejected(
                    "the copy changed while it was being read; try again",
                ));
            }
            Ok(())
        })
    }

    /// Makes a locked folder of the app's own, lets `fill` put a backup in it, and checks what
    /// is there. `fill` writes plain files with the names of a backup. A zip is unpacked here.
    pub fn stage_with(
        &self,
        limits: Limits,
        fill: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<Staged> {
        self.stage_with_until(limits, &AtomicBool::new(false), fill)
    }

    /// [`Self::stage_with`], not going on to the checks once `stop` is set. `fill` is to watch
    /// it too.
    pub fn stage_with_until(
        &self,
        limits: Limits,
        stop: &AtomicBool,
        fill: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<Staged> {
        check_stop(stop)?;
        let staging = self.new_staging()?;
        let mut staged = Staged {
            staging,
            preview: Preview {
                name: String::new(),
                made_at: None,
                app: None,
                figures: None,
                files_missing: false,
                broken_references: false,
            },
        };
        fs::create_dir(staged.staging.folder.join(FILES_DIR))?;
        fill(&staged.staging.folder)?;
        check_stop(stop)?;
        let says = says(&staged.staging.folder)?;
        let db = staged.staging.folder.join(DB_FILE);
        if !profile_folder::is_plain_file(&db) {
            return Err(rejected("this backup has no database"));
        }
        let (count, bytes) =
            crate::backup::measure_files(&staged.staging.folder.join(FILES_DIR), limits)
                .map_err(restoring)?;
        let (figures, broken_references) = inspect(&db)?;
        staged.preview = Preview {
            name: says
                .name
                .and_then(|name| profiles::valid_name(&name).ok())
                .filter(|name| !name.chars().any(crate::format::invisible))
                .unwrap_or_else(|| "Restored profile".into()),
            made_at: says.made_at,
            app: says.app,
            figures,
            files_missing: says
                .files
                .is_some_and(|(n, size)| (count as u64) < n || bytes < size),
            broken_references,
        };
        Ok(staged)
    }

    /// Makes and locks a folder of its own in the app's place for profiles.
    pub(crate) fn new_staging(&self) -> Result<Staging> {
        self.sweep_restores();
        let mut app = self.app()?;
        fs::create_dir_all(&self.root)?;
        // Under the app database's write lock, so no sweep sees it before it is held.
        app.immediate(|tx| {
            let id = loop {
                let id = format!("{:016x}", rand::random::<u64>());
                if !self.root.join(&id).exists() {
                    break id;
                }
            };
            let folder = self.root.join(format!("{STAGING}{id}"));
            fs::create_dir(&folder)?;
            let lock = profile_folder::lock(&folder)?.ok_or_else(damaged)?;
            fs::write(folder.join(MARKER), b"")?;
            crate::app_db::set_meta(tx, &format!("{PENDING}{id}"), "1")?;
            Ok(Staging {
                folder,
                id,
                lock: Some(lock),
            })
        })
    }

    /// Makes the staged copy a new profile and returns it. It is not opened, and AI agents can
    /// neither read nor write it until the user allows it.
    pub fn restore(&self, mut staged: Staged, _now: i64) -> Result<Profile> {
        let db = staged.staging.folder.join(DB_FILE);
        // A backup of a moved profile carries the mark that stops other programs.
        hardened(&db)?.pragma_update(None, "application_id", 0)?;
        // Brought to this build's schema, on the copy only.
        drop(Db::open(&db)?);
        match fs::remove_file(staged.staging.folder.join(BACKUP_FILE)) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        let base = staged.preview.name.clone();
        let id = staged.staging.id.clone();
        profile_folder::write_manifest(
            &staged.staging.folder,
            &Manifest {
                version: profile_folder::VERSION,
                id: id.clone(),
                name: base.clone(),
            },
        )?;
        let staging = staged.staging.folder.clone();
        let folder = self.root.join(&id);
        let lock = &mut staged.staging.lock;
        let listed = self.list_staged(&base, &id, &staging, &folder, Agents::Neither, || {
            // Windows does not rename a folder with an open file in it.
            lock.take();
            if !profile_folder::is_plain_file(&staging.join(DB_FILE)) {
                return Err(rejected("choose the backup again"));
            }
            Ok(())
        });
        let name = match listed {
            Ok(name) => name,
            Err(error) => {
                // Never listed: made by this call.
                let _ = fs::remove_dir_all(&staging);
                self.sweep_restores();
                return Err(error);
            }
        };
        let _ = fs::remove_file(folder.join(MARKER));
        Ok(Profile {
            location: folder.to_string_lossy().into_owned(),
            id,
            name,
            folder: None,
        })
    }

    /// Removes the mark of a restore from a profile's folder, if it is still there.
    pub(crate) fn unmark_restored(&self, id: &str) -> Result<()> {
        match fs::remove_file(self.root.join(id).join(MARKER)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            // No folder of its own in the app's place: nothing a sweep would look at.
            Err(_) if !self.root.join(id).is_dir() => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Removes what a restore that never finished left behind: its staging folder, and a folder
    /// under an id only while the app database still says that restore is pending. Anything else,
    /// whatever mark it carries, is kept: the list of profiles may have been lost since. Only
    /// folders nobody holds, and never a listed one. Best effort: it runs again later.
    pub fn sweep_restores(&self) {
        let _ = self.try_sweep();
    }

    fn try_sweep(&self) -> Result<()> {
        if !self.root.is_dir() {
            return Ok(());
        }
        let mut app = self.app()?;
        let doomed = app.immediate(|tx| {
            let rows = crate::app_db::list(tx)?;
            let mut doomed = Vec::new();
            for entry in fs::read_dir(&self.root)? {
                let path = entry?.path();
                if !path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.starts_with(DELETING) {
                    doomed.push(path);
                    continue;
                }
                let staged = name.starts_with(STAGING);
                if !staged && !exists(&path.join(MARKER)) {
                    continue;
                }
                if rows.iter().any(|r| r.id == name) {
                    let _ = fs::remove_file(path.join(MARKER));
                    crate::app_db::delete_meta(tx, &format!("{PENDING}{name}"))?;
                    continue;
                }
                let unfinished = staged
                    || crate::app_db::meta(tx, &format!("{PENDING}{name}"))?.is_some();
                if !unfinished {
                    continue;
                }
                // A restored profile that still has its mark, since written by a newer version, or
                // data of a development build, which is always left as it is.
                if !staged
                    && (profile_folder::holds_newer(&path)
                        || profile_folder::holds_development(&path))
                {
                    continue;
                }
                // Not `profile_folder::lock`, which would make a folder that has just gone.
                let free = OpenOptions::new()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(path.join(LOCK_FILE))
                    .is_ok_and(|f| f.try_lock().is_ok());
                if !free {
                    continue;
                }
                let aside = self
                    .root
                    .join(format!("{DELETING}{:016x}", rand::random::<u64>()));
                if fs::rename(&path, &aside).is_ok() {
                    doomed.push(aside);
                }
            }
            // Nothing is left of a pending restore whose folders are gone.
            for key in crate::app_db::meta_keys(tx, PENDING)? {
                let id = &key[PENDING.len()..];
                let gone = |name: String| {
                    matches!(fs::symlink_metadata(self.root.join(name)), Err(e) if e.kind() == ErrorKind::NotFound)
                };
                if gone(id.to_string()) && gone(format!("{STAGING}{id}")) {
                    crate::app_db::delete_meta(tx, &key)?;
                }
            }
            Ok(doomed)
        })?;
        for folder in doomed {
            let _ = fs::remove_dir_all(folder);
        }
        Ok(())
    }

    /// A profile in use is not copied file by file: that can tear its database from its log.
    fn refuse_live(&self, source: &Path) -> Result<()> {
        let live = || rejected("that is a profile in use; use Back up on it");
        let canonical = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if source.starts_with(canonical(&self.root)) {
            return Err(live());
        }
        let rows = self.app()?.list()?;
        if self
            .folders_of(&rows)
            .iter()
            .any(|(_, folder)| source.starts_with(canonical(folder)))
        {
            return Err(live());
        }
        if let Ok(Some(lock)) = profile_folder::open_plain(&source.join(LOCK_FILE))
            && matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock))
        {
            return Err(rejected("that profile is open in another copy of the app"));
        }
        Ok(())
    }
}

/// Says which folder to choose when the one picked holds a backup.
fn wrong_folder(picked: &Path) -> Error {
    let inside = fs::read_dir(picked).ok().and_then(|entries| {
        entries
            .flatten()
            .take(1000)
            .find(|e| exists(&e.path().join(BACKUP_FILE)))
    });
    match inside {
        Some(entry) => Error::Rejected(format!(
            "choose the folder \"{}\" inside that one",
            crate::import_check::cut(&entry.file_name().to_string_lossy())
        )),
        None => not_a_backup(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/profiles/restore.rs"]
mod tests;
