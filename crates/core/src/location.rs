//! Where the data folder lives.
//!
//! The default is the system data folder. The user can pick another folder, and
//! the choice is a small file in the system config folder, never in a database
//! (it says where the databases are). `ATLAS_LEARN_DB` overrides both, for
//! development. A saved folder that cannot be used is reported and the default
//! one opens instead; it never replaces data with an empty database.
//!
//! Nothing here deletes or overwrites a user's file. Moving copies each
//! database with `VACUUM INTO`, which refuses an existing target.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::db::SCHEMA_VERSION;
use crate::profiles::Profiles;
use crate::{Error, Result};

/// The default profile's file in every data folder.
pub const DB_NAME: &str = "atlas.db";
const VERSION: u64 = 1;
const MAX_PATH: usize = 1024;

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u64,
    folder: String,
    /// The database to copy into the folder at the next start (the "move my data" choice).
    /// Doing it at start means nothing written before the restart is left behind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    move_from: Option<String>,
}

/// Why a saved folder was not used. `reason` names the situation and `message` is the English
/// text of the refusal behind it, which the interface translates.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Warning {
    pub reason: &'static str,
    pub message: String,
}

/// The data folder in use.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resolved {
    /// The default profile's database. Every other file sits beside it.
    pub main: PathBuf,
    /// A folder the user chose.
    pub custom: bool,
    /// `ATLAS_LEARN_DB` is set, so it decides and the choice is ignored.
    pub env: bool,
    /// Why a saved folder was not used.
    pub warning: Option<Warning>,
}

/// What a candidate folder already holds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Target {
    /// It has Atlas Learn databases, which would be used as they are.
    pub has_data: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    /// Open whatever the folder holds (a new database if it holds none).
    Use,
    /// Copy the current data into an empty folder first.
    Move,
}

pub fn config_file() -> Option<PathBuf> {
    Some(
        dirs::config_dir()?
            .join("atlas-learn")
            .join("location.json"),
    )
}

pub fn default_folder() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join("atlas-learn"))
}

/// The database to open at start.
pub fn resolve(config: Option<&Path>) -> Result<Resolved> {
    if let Some(path) = std::env::var_os("ATLAS_LEARN_DB") {
        return Ok(Resolved {
            main: path.into(),
            custom: false,
            env: true,
            warning: None,
        });
    }
    let default = default_folder()
        .ok_or_else(|| Error::Rejected("no data folder on this system".into()))?
        .join(DB_NAME);
    let fallback = |warning: Option<Warning>| Resolved {
        main: default.clone(),
        custom: false,
        env: false,
        warning,
    };
    let warn = |reason, e: Error| {
        Some(Warning {
            reason,
            message: e.to_string(),
        })
    };
    let Some(config) = config else {
        return Ok(fallback(None));
    };
    let saved = match read(config) {
        Ok(None) => return Ok(fallback(None)),
        Ok(Some(saved)) => saved,
        Err(e) => return Ok(fallback(warn("unreadable", e))),
    };
    let folder =
        match validate_folder(Path::new(&saved.folder)).and_then(|f| check_target(&f).map(|_| f)) {
            Ok(folder) => folder,
            Err(e) => return Ok(fallback(warn("unusable", e))),
        };
    let main = folder.join(DB_NAME);
    if let Some(from) = saved.move_from {
        // The choice is used once, whatever happens, so a failure cannot repeat at every start.
        let moved = move_now(Path::new(&from), &main);
        let _ = save(config, &folder, None);
        if let Err(e) = moved {
            return Ok(fallback(warn("move_failed", e)));
        }
    } else if !main.exists() {
        return Ok(fallback(warn(
            "unusable",
            Error::Rejected("the folder has no Atlas Learn database".into()),
        )));
    }
    Ok(Resolved {
        main,
        custom: true,
        env: false,
        warning: None,
    })
}

/// The pending move, at start: into a folder that still holds no data.
fn move_now(from: &Path, main: &Path) -> Result<()> {
    let folder = main.parent().unwrap_or(main);
    if check_target(folder)?.has_data {
        return Err(Error::Rejected(
            "that folder already holds Atlas Learn data, so nothing was moved".into(),
        ));
    }
    copy_all(from, main)?;
    ensure_main(main)
}

/// A folder chosen for use needs its default database, so that a folder which is
/// empty only because a drive is not mounted is noticed at start.
fn ensure_main(main: &Path) -> Result<()> {
    if !main.exists() {
        crate::Db::open(main)?;
    }
    Ok(())
}

/// The saved choice, or `None` if none was made.
fn read(config: &Path) -> Result<Option<Saved>> {
    let bytes = match fs::read(config) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let saved: Saved = serde_json::from_slice(&bytes)?;
    if saved.version > VERSION {
        return Err(Error::Rejected(
            "it was saved by a newer version of the app".into(),
        ));
    }
    Ok(Some(saved))
}

/// Checks a folder and returns it in its canonical form.
pub fn validate_folder(path: &Path) -> Result<PathBuf> {
    let text = path
        .to_str()
        .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
    if text.is_empty() || text.chars().count() > MAX_PATH {
        return Err(Error::Rejected(format!(
            "the folder path must be 1 to {MAX_PATH} characters"
        )));
    }
    if text.chars().any(char::is_control) {
        return Err(Error::Rejected(
            "the folder path has control characters".into(),
        ));
    }
    if !path.is_absolute() {
        return Err(Error::Rejected("the folder path must be absolute".into()));
    }
    if path.components().any(|c| c == Component::ParentDir) {
        return Err(Error::Rejected(
            "the folder path must not contain \"..\"".into(),
        ));
    }
    refuse_network(path)?;
    let folder = fs::canonicalize(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => Error::Rejected("the folder does not exist".into()),
        _ => e.into(),
    })?;
    refuse_network(&folder)?;
    if !folder.is_dir() {
        return Err(Error::Rejected("that is not a folder".into()));
    }
    if let Some(program) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        && folder.starts_with(&program)
    {
        return Err(Error::Rejected(
            "the folder is inside the program's own folder".into(),
        ));
    }
    // Writable: a file that nothing else can already have, removed straight away.
    let probe = folder.join(format!(".atlas-write-test-{:016x}", rand::random::<u64>()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(|_| Error::Rejected("the folder is not writable".into()))?;
    let _ = fs::remove_file(&probe);
    Ok(folder)
}

/// SQLite's write-ahead log is not safe on network shares.
fn refuse_network(path: &Path) -> Result<()> {
    use std::path::Prefix;
    if let Some(Component::Prefix(prefix)) = path.components().next()
        && matches!(prefix.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..))
    {
        return Err(Error::Rejected(
            "the folder is on a network share, which is not safe for a database".into(),
        ));
    }
    Ok(())
}

/// Every database file a folder holds: the default profile's, then the others.
fn databases(main: &Path) -> Result<Vec<PathBuf>> {
    let store = Profiles::new(main.to_path_buf())?;
    let mut files = Vec::new();
    if main.exists() {
        files.push(main.to_path_buf());
    }
    for id in store.files()? {
        files.push(store.path(&id));
    }
    Ok(files)
}

/// What the folder holds. Refuses one whose databases cannot be opened here:
/// not a database, or written by a newer version.
pub fn check_target(folder: &Path) -> Result<Target> {
    let main = folder.join(DB_NAME);
    let store = Profiles::new(main.clone())?;
    let files = databases(&main)?;
    for file in &files {
        let conn = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| unreadable(file))?;
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| unreadable(file))?;
        if version > SCHEMA_VERSION {
            return Err(Error::Rejected(format!(
                "{} was written by a newer version of the app",
                name(file)
            )));
        }
    }
    Ok(Target {
        has_data: !files.is_empty() || store.registry_path().exists(),
    })
}

fn unreadable(file: &Path) -> Error {
    Error::Rejected(format!(
        "{} is not a readable Atlas Learn database",
        name(file)
    ))
}

fn name(file: &Path) -> String {
    file.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Saves the chosen folder; it takes effect when the app starts again.
/// With `Mode::Move`, the data of `current` is copied into the (empty) folder at that start,
/// so what is written until then is not left behind. Neither folder is deleted or overwritten.
pub fn choose(config: &Path, folder: &Path, current: &Path, mode: Mode) -> Result<()> {
    let folder = validate_folder(folder)?;
    let target = check_target(&folder)?;
    let same = current
        .parent()
        .and_then(|p| fs::canonicalize(p).ok())
        .is_some_and(|p| p == folder);
    if same {
        return Err(Error::Rejected("that folder is already in use".into()));
    }
    match mode {
        Mode::Move => {
            if target.has_data {
                return Err(Error::Rejected(
                    "that folder already holds Atlas Learn data, so nothing was moved".into(),
                ));
            }
            let from = current
                .to_str()
                .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
            save(config, &folder, Some(from.into()))
        }
        Mode::Use => {
            ensure_main(&folder.join(DB_NAME))?;
            save(config, &folder, None)
        }
    }
}

/// Goes back to the default folder. No data is touched.
pub fn use_default(config: &Path) -> Result<()> {
    match fs::remove_file(config) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn save(config: &Path, folder: &Path, move_from: Option<String>) -> Result<()> {
    let text = folder
        .to_str()
        .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
    let saved = Saved {
        version: VERSION,
        folder: text.into(),
        move_from,
    };
    if let Some(parent) = config.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = config.with_extension(format!("{:016x}.tmp", rand::random::<u64>()));
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(&serde_json::to_vec_pretty(&saved)?)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, config));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}

/// Copies every profile of `from` into the empty `to`. If anything fails, the
/// files made so far are removed and the source is untouched.
fn copy_all(from: &Path, to: &Path) -> Result<()> {
    let source = Profiles::new(from.to_path_buf())?;
    let target = Profiles::new(to.to_path_buf())?;
    let mut jobs: Vec<(PathBuf, PathBuf)> = Vec::new();
    if from.exists() {
        jobs.push((from.to_path_buf(), to.to_path_buf()));
    }
    for id in source.files()? {
        jobs.push((source.path(&id), target.path(&id)));
    }
    let mut made: Vec<PathBuf> = Vec::new();
    let result = (|| -> Result<()> {
        for (src, dst) in &jobs {
            // An empty file of our own first: `VACUUM INTO` accepts it, and a file that
            // appeared meanwhile is refused here and never removed by the cleanup.
            OpenOptions::new().write(true).create_new(true).open(dst)?;
            made.push(dst.clone());
            copy_database(src, dst)?;
        }
        match fs::read(source.registry_path()) {
            Ok(bytes) => {
                let dst = target.registry_path();
                made.push(dst.clone());
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(dst)?
                    .write_all(&bytes)?;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        Ok(())
    })();
    if result.is_err() {
        for file in made {
            let _ = fs::remove_file(file);
        }
    }
    result
}

/// A consistent copy, WAL content included. SQLite refuses an existing target.
fn copy_database(from: &Path, to: &Path) -> Result<()> {
    let conn = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let target = to
        .to_str()
        .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
    conn.execute("VACUUM INTO ?1", [target])?;
    Ok(())
}
