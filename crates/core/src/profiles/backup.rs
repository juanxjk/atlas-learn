//! A complete, checked copy of a profile, and turning one back into a new profile.
//!
//! ```text
//! atlas-learn-backup-<name>-<YYYYMMDD-HHMMSS>/
//!   profile.db     one consistent database file, no -wal or -shm
//!   files/         as in the profile
//!   backup.json    written last: a folder without it is not a finished backup
//! ```
//!
//! Nothing here replaces or deletes anything that was there before the call. A backup that is
//! cancelled removes what it made.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::db::{OLDEST_SCHEMA_VERSION, SCHEMA_VERSION};
use crate::folders::{self, remove_patiently, write_then_place};
use crate::profile_folder::{self, DB_FILE, FILES_DIR};
use crate::profiles::{self, Figures, Profiles};
use crate::{Error, Result};

pub const BACKUP_FILE: &str = "backup.json";
/// The layout of a backup this build writes and understands.
pub const VERSION: u64 = 1;
pub(crate) const KIND: &str = "atlas-learn-backup";
const UNFINISHED: &str = "-unfinished";
/// SQLite's limit on a path, counting its journal's suffix.
const MAX_PATH_BYTES: usize = 512;
const MAX_DEPTH: usize = 8;
/// Of a path below `files/`, so that it still fits in a zip under the folder's name.
const MAX_BELOW_BYTES: usize = 200;
/// The refusal of a cancelled backup. Nothing it made is left.
pub const CANCELLED: &str = "the backup was cancelled";
/// SQLite instructions between two looks at whether to stop.
const STEPS: i32 = 1000;
/// Bytes copied between two looks at whether to stop.
const PIECE: u64 = 1024 * 1024;

/// Asked over and over while a backup is made. Once it answers `true` it must go on doing so.
pub type Stop = Arc<dyn Fn() -> bool + Send + Sync>;

/// A [`Stop`] for a backup nobody can cancel.
pub fn never() -> Stop {
    Arc::new(|| false)
}

/// Ends the backup once `stop` says so.
pub fn check_cancel(stop: &Stop) -> Result<()> {
    if stop() {
        return Err(Error::Rejected(CANCELLED.into()));
    }
    Ok(())
}

/// Copies all of `from` into `to` a piece at a time, so a large file can be stopped half way.
/// `io::copy` keeps the system's fast copy within a piece.
pub fn copy_until(
    from: &mut impl Read,
    to: &mut impl Write,
    stop: &dyn Fn() -> bool,
) -> Result<u64> {
    let mut copied = 0;
    loop {
        if stop() {
            return Err(Error::Rejected(CANCELLED.into()));
        }
        let piece = std::io::copy(&mut (&mut *from).take(PIECE), to)?;
        if piece == 0 {
            return Ok(copied);
        }
        copied += piece;
    }
}

/// What a backup that failed tells. A cancelled one says only that, whatever failed because of
/// it, unless `made`, what it was writing, is not known to be gone. The caller has tried to remove
/// it: nothing is removed here, as the name may be another backup's by now.
pub fn cancelled_or(error: Error, stop: &Stop, made: &Path) -> Error {
    if !stop() {
        return error;
    }
    let gone = matches!(made.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound)
        && made.parent().is_some_and(Path::is_dir);
    if gone {
        Error::Rejected(CANCELLED.into())
    } else {
        Error::Rejected(
            "the backup was cancelled, but an unfinished copy could not be removed from the folder you chose"
                .into(),
        )
    }
}

/// Makes a statement of `conn` end with an error soon after `stop` says so. An error here must
/// end the work: a long statement could not be stopped, and the connection must not be used again.
fn watch(conn: &mut Connection, stop: &Stop) -> Result<()> {
    let stop = stop.clone();
    conn.progress_handler(STEPS, Some(move || stop()))?;
    Ok(())
}

/// The same limits for writing and reading: the app never writes what it would refuse to restore.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Database, `-wal` and files together.
    pub bytes: u64,
    /// Files under `files/`.
    pub files: usize,
    /// Every directory entry under `files/`.
    pub entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 10 * 1024 * 1024 * 1024,
            files: 10_000,
            entries: 20_000,
        }
    }
}

#[derive(Debug, Serialize)]
struct Info<'a> {
    version: u64,
    kind: &'a str,
    made_at: i64,
    app: &'a str,
    schema: i64,
    profile: InfoProfile<'a>,
    files: InfoFiles,
}

#[derive(Debug, Serialize)]
struct InfoProfile<'a> {
    id: &'a str,
    name: &'a str,
}

#[derive(Debug, Serialize)]
struct InfoFiles {
    count: usize,
    bytes: u64,
}

/// A backup folder made in the app's own place, to be packed into a zip in the chosen one.
/// Dropping it removes it.
#[derive(Debug)]
pub struct Unpacked {
    /// The finished backup folder.
    pub folder: PathBuf,
    /// `atlas-learn-backup-...`, the name of the folder and, with `.zip`, of the zip.
    pub name: String,
    pub figures: Option<Figures>,
    /// Holds the lock that keeps a sweep away, and removes everything when dropped.
    _staging: crate::restore::Staging,
}

/// A finished backup.
#[derive(Debug, Serialize)]
pub struct Backup {
    pub path: PathBuf,
    /// `None` when the figures could not be counted.
    pub figures: Option<Figures>,
}

pub(crate) fn too_big() -> Error {
    Error::Rejected("this profile is too large to back up".into())
}

/// Whether a name under `files/` moves between systems: lower case, digits, `.`, `_` and `-`,
/// no trailing dot, and not a name Windows keeps for itself.
pub fn portable_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let reserved = matches!(stem, "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit());
    !name.is_empty()
        && name.len() <= 100
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
        && !name.ends_with('.')
        && !reserved
}

/// The plain files under `files`, as paths below it with their sizes, refusing what a restore
/// would refuse. Links are left out, as the copy leaves them.
pub(crate) fn list_files(files: &Path, limits: Limits) -> Result<Vec<(PathBuf, u64)>> {
    let mut found_files = Vec::new();
    let mut entries = 0_usize;
    match fs::symlink_metadata(files) {
        Ok(found) if !found.is_dir() => {
            return Err(Error::Rejected(
                "the files folder of this profile is not a plain folder".into(),
            ));
        }
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(found_files),
        Err(e) => return Err(e.into()),
    }
    let mut pending = vec![(PathBuf::new(), 0_usize)];
    while let Some((below, depth)) = pending.pop() {
        for entry in fs::read_dir(files.join(&below))? {
            let entry = entry?;
            entries += 1;
            if entries > limits.entries {
                return Err(too_big());
            }
            let found = fs::symlink_metadata(entry.path())?;
            if !found.is_dir() && !found.is_file() {
                continue;
            }
            let name = entry.file_name();
            // What a file manager leaves behind is not part of the profile.
            if name == ".DS_Store" && found.is_file() {
                continue;
            }
            if !name.to_str().is_some_and(portable_name)
                || below.join(&name).as_os_str().len() > MAX_BELOW_BYTES
            {
                return Err(Error::Rejected(
                    "a file of this profile has a name that other systems cannot use".into(),
                ));
            }
            if found.is_dir() {
                if depth + 1 > MAX_DEPTH {
                    return Err(too_big());
                }
                pending.push((below.join(name), depth + 1));
            } else {
                if found_files.len() >= limits.files {
                    return Err(too_big());
                }
                found_files.push((below.join(name), found.len()));
            }
        }
    }
    Ok(found_files)
}

/// The count and size of the files under `files`.
pub(crate) fn measure_files(files: &Path, limits: Limits) -> Result<(usize, u64)> {
    let list = list_files(files, limits)?;
    let bytes = list.iter().fold(0_u64, |sum, f| sum.saturating_add(f.1));
    Ok((list.len(), bytes))
}

/// The local date and time of `now`, as used in the name of a backup.
fn stamp(now: i64) -> Result<String> {
    let conn = Connection::open_in_memory()?;
    let stamp: Option<String> = conn.query_row(
        "SELECT strftime('%Y%m%d-%H%M%S', ?1, 'unixepoch', 'localtime')",
        [now],
        |r| r.get(0),
    )?;
    Ok(stamp.unwrap_or_else(|| "undated".into()))
}

fn read_only(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.busy_timeout(Duration::from_secs(10))?;
    conn.execute_batch("PRAGMA trusted_schema = OFF;")?;
    Ok(conn)
}

fn damaged() -> Error {
    Error::Rejected("the database of this profile is damaged, so no backup was made".into())
}

/// What there is to back up, checked before anything is written.
struct Source {
    id: String,
    name: String,
    folder: PathBuf,
    schema: i64,
}

impl Profiles {
    fn source(&self, id: &str, limits: Limits) -> Result<Source> {
        let (profile, folder) = self.locate(id)?;
        let db = profile_folder::db_path(&folder);
        let missing = || Error::Rejected("the file of this profile is missing".into());
        if !profile_folder::is_plain_file(&db) {
            return Err(missing());
        }
        let mut size = fs::metadata(&db)?.len();
        if size == 0 {
            return Err(damaged());
        }
        let wal = folder.join("profile.db-wal");
        size = size.saturating_add(fs::metadata(&wal).map_or(0, |m| m.len()));
        let (_, files) = measure_files(&folder.join(FILES_DIR), limits)?;
        if size.saturating_add(files) > limits.bytes {
            return Err(too_big());
        }
        let schema: i64 = read_only(&db)?
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| damaged())?;
        if schema > SCHEMA_VERSION {
            return Err(Error::Rejected(
                "this profile was written by a newer version of the app".into(),
            ));
        }
        if crate::db::is_development(schema) {
            return Err(crate::db::development_build());
        }
        if schema < OLDEST_SCHEMA_VERSION {
            return Err(damaged());
        }
        Ok(Source {
            id: profile.id,
            name: profile.name,
            folder,
            schema,
        })
    }

    /// Writes a backup folder of a profile inside `parent`, a folder the user picked. The
    /// profile is only read, and stays usable.
    pub fn back_up(&self, id: &str, parent: &Path, app: &str, now: i64) -> Result<Backup> {
        self.back_up_within(id, parent, app, now, Limits::default())
    }

    pub fn back_up_within(
        &self,
        id: &str,
        parent: &Path,
        app: &str,
        now: i64,
        limits: Limits,
    ) -> Result<Backup> {
        self.back_up_until(id, parent, app, now, limits, &never())
    }

    /// [`Self::back_up_within`], giving up and removing what it made once `stop` says so. After
    /// the backup has its name it is finished, and is returned.
    pub fn back_up_until(
        &self,
        id: &str,
        parent: &Path,
        app: &str,
        now: i64,
        limits: Limits,
        stop: &Stop,
    ) -> Result<Backup> {
        check_cancel(stop)?;
        let parent = folders::validate_folder_unless(parent, |f| self.refuse_other_channel(f))?;
        self.outside_profiles(&parent)?;
        let source = self.source(id, limits)?;
        let base = backup_name(&source.name, now)?;
        let (name, working) = claim(&parent, &base)?;
        let written = write_backup(&source, &working, app, now, limits, stop).and_then(|figures| {
            check_cancel(stop)?;
            Ok(figures)
        });
        match written {
            Ok(figures) => Ok(Backup {
                path: finish(&working, &parent.join(name)),
                figures,
            }),
            Err(error) => {
                // Made just now, by this call, and holds only what this call wrote.
                remove_patiently(&working);
                Err(cancelled_or(error, stop, &working))
            }
        }
    }

    /// The first half of a zip backup: the backup folder, made in the app's own place and not in
    /// the chosen folder, which may be synced. `parent` is checked before anything is written.
    pub fn back_up_for_zip(
        &self,
        id: &str,
        parent: &Path,
        app: &str,
        now: i64,
    ) -> Result<(Unpacked, PathBuf)> {
        self.back_up_for_zip_until(id, parent, app, now, &never())
    }

    /// [`Self::back_up_for_zip`], giving up and removing what it made once `stop` says so.
    pub fn back_up_for_zip_until(
        &self,
        id: &str,
        parent: &Path,
        app: &str,
        now: i64,
        stop: &Stop,
    ) -> Result<(Unpacked, PathBuf)> {
        check_cancel(stop)?;
        let limits = Limits::default();
        let parent = folders::validate_folder_unless(parent, |f| self.refuse_other_channel(f))?;
        self.outside_profiles(&parent)?;
        let source = self.source(id, limits)?;
        let name = backup_name(&source.name, now)?;
        let staging = self.new_staging()?;
        let folder = staging.folder.join(&name);
        fs::create_dir(&folder)?;
        let figures = write_backup(&source, &folder, app, now, limits, stop).map_err(|error| {
            // Dropping the staging folder removes it, and a sweep does if that fails.
            if stop() {
                Error::Rejected(CANCELLED.into())
            } else {
                error
            }
        })?;
        Ok((
            Unpacked {
                folder,
                name,
                figures,
                _staging: staging,
            },
            parent,
        ))
    }

    /// Refuses a destination inside the app's own place for profiles or inside a listed one.
    fn outside_profiles(&self, target: &Path) -> Result<()> {
        let inside =
            || Error::Rejected("a backup cannot be kept inside the folder of a profile".into());
        let canonical = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if target.starts_with(canonical(&self.root)) {
            return Err(inside());
        }
        let rows = self.app()?.list()?;
        if self
            .folders_of(&rows)
            .iter()
            .any(|(_, folder)| target.starts_with(canonical(folder)))
        {
            return Err(inside());
        }
        Ok(())
    }
}

/// `atlas-learn-backup-<name>-<date>`; the name is left out when nothing of it can be used.
fn backup_name(profile: &str, now: i64) -> Result<String> {
    let slug = folders::slug(profile, "");
    let dash = if slug.is_empty() { "" } else { "-" };
    Ok(format!("atlas-learn-backup-{slug}{dash}{}", stamp(now)?))
}

/// Makes a working folder under a name nothing has, `-2`, `-3`... when taken.
fn claim(parent: &Path, base: &str) -> Result<(String, PathBuf)> {
    for n in 1..100 {
        let name = if n == 1 {
            base.to_string()
        } else {
            format!("{base}-{n}")
        };
        let working = parent.join(format!("{name}{UNFINISHED}"));
        // The longest path that will be opened: the database in the working folder, and its
        // journal.
        let longest = working.join(format!("{DB_FILE}-journal"));
        if longest.as_os_str().len() >= MAX_PATH_BYTES {
            return Err(Error::Rejected("the folder path is too long".into()));
        }
        if parent.join(&name).symlink_metadata().is_ok() {
            continue;
        }
        match fs::create_dir(&working) {
            // Another backup may have finished under this name since it was looked for.
            Ok(()) if parent.join(&name).symlink_metadata().is_ok() => {
                let _ = fs::remove_dir(&working);
            }
            Ok(()) => return Ok((name, working)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::Rejected(
        "there are too many backups with this name there".into(),
    ))
}

fn write_backup(
    source: &Source,
    working: &Path,
    app: &str,
    now: i64,
    limits: Limits,
    stop: &Stop,
) -> Result<Option<Figures>> {
    check_cancel(stop)?;
    let db = working.join(DB_FILE);
    let target = db
        .to_str()
        .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
    // The database first, so the files are never older than the rows that name them.
    let mut from = read_only(&profile_folder::db_path(&source.folder))?;
    watch(&mut from, stop)?;
    from.execute("VACUUM INTO ?1", [target])
        .map_err(copy_failed)?;
    drop(from);
    let mut made = Vec::new();
    fs::create_dir(working.join(FILES_DIR))?;
    profile_folder::copy_files_until(
        &source.folder.join(FILES_DIR),
        &working.join(FILES_DIR),
        &mut made,
        &**stop,
    )?;
    // Again on the copy: the profile may have grown in the meantime.
    let (count, bytes) = measure_files(&working.join(FILES_DIR), limits)?;
    if fs::metadata(&db)?.len().saturating_add(bytes) > limits.bytes {
        return Err(too_big());
    }
    let figures = {
        // Our own file, opened for writing although nothing is written: the bundled SQLite does
        // not test `CHECK` rules in an integrity check on a read-only connection.
        let mut copy = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        copy.execute_batch("PRAGMA trusted_schema = OFF;")?;
        watch(&mut copy, stop)?;
        // What restore would refuse is refused now, while there is still a profile to fix.
        crate::schema_check::check(&copy).map_err(|e| match e {
            Error::Rejected(_) => Error::Rejected(
                "the database of this profile holds something Atlas Learn did not write, so no backup was made"
                    .into(),
            ),
            other => other,
        })?;
        let answer: String = copy
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|_| damaged())?;
        if answer != "ok" {
            return Err(Error::Rejected(format!(
                "the copy of the database did not pass its check, so no backup was made: {}",
                answer.chars().take(200).collect::<String>()
            )));
        }
        profiles::count(&mut copy).ok().flatten()
    };
    // The count swallows its errors, being stopped included.
    check_cancel(stop)?;
    // Windows flushes only a handle that may write.
    fs::OpenOptions::new().write(true).open(&db)?.sync_all()?;
    let info = Info {
        version: VERSION,
        kind: KIND,
        made_at: now,
        app,
        schema: source.schema,
        profile: InfoProfile {
            id: &source.id,
            name: &source.name,
        },
        files: InfoFiles { count, bytes },
    };
    let text = serde_json::to_vec_pretty(&info)?;
    write_then_place(&working.join(BACKUP_FILE), |_, file| {
        Ok(file.write_all(&text)?)
    })?;
    Ok(figures)
}

fn copy_failed(error: rusqlite::Error) -> Error {
    match &error {
        rusqlite::Error::SqliteFailure(e, _)
            if matches!(
                e.code,
                rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
            ) =>
        {
            damaged()
        }
        _ => error.into(),
    }
}

/// Gives the finished folder its name. A scanner or a sync tool may hold a file for a moment
/// (Windows), so it tries for about two seconds; if it still cannot, the backup is kept under its
/// working name, which restores just as well, and that path is returned.
fn finish(working: &Path, named: &Path) -> PathBuf {
    rename_patiently(named, || fs::rename(working, named)).unwrap_or_else(|| working.to_path_buf())
}

fn rename_patiently(
    named: &Path,
    mut rename: impl FnMut() -> std::io::Result<()>,
) -> Option<PathBuf> {
    for attempt in 0..10 {
        // A folder is never renamed onto one that is there, even an empty one.
        if named.symlink_metadata().is_ok() {
            return None;
        }
        if rename().is_ok() {
            return Some(named.to_path_buf());
        }
        if attempt < 9 {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    None
}

#[cfg(test)]
#[path = "../../tests/unit/profiles/backup.rs"]
mod tests;
