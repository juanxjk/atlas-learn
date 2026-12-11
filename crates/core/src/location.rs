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
    pub warning: Option<String>,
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
    let fallback = |warning: Option<String>| Resolved {
        main: default.clone(),
        custom: false,
        env: false,
        warning,
    };
    let Some(config) = config else {
        return Ok(fallback(None));
    };
    match read(config) {
        Ok(None) => Ok(fallback(None)),
        Ok(Some(folder)) => {
            match validate_folder(&folder).and_then(|f| check_target(&f).map(|_| f)) {
                Ok(folder) => Ok(Resolved {
                    main: folder.join(DB_NAME),
                    custom: true,
                    env: false,
                    warning: None,
                }),
                Err(e) => Ok(fallback(Some(format!(
                    "The chosen data folder could not be used ({e}). The default folder is open instead."
                )))),
            }
        }
        Err(e) => Ok(fallback(Some(format!(
            "The saved data folder could not be read ({e}). The default folder is open instead."
        )))),
    }
}

/// The saved folder, or `None` if none was chosen.
fn read(config: &Path) -> Result<Option<PathBuf>> {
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
    Ok(Some(saved.folder.into()))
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
    let folder = fs::canonicalize(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => Error::Rejected("the folder does not exist".into()),
        _ => e.into(),
    })?;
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

/// Saves the chosen folder. With `Mode::Move`, the data of `current` is copied
/// into the (empty) folder first. Neither folder is changed otherwise.
/// The new folder takes effect when the app starts again.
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
    if mode == Mode::Move {
        if target.has_data {
            return Err(Error::Rejected(
                "that folder already holds Atlas Learn data, so nothing was moved".into(),
            ));
        }
        copy_all(current, &folder.join(DB_NAME))?;
    }
    save(config, &folder)
}

/// Goes back to the default folder. No data is touched.
pub fn use_default(config: &Path) -> Result<()> {
    match fs::remove_file(config) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn save(config: &Path, folder: &Path) -> Result<()> {
    let text = folder
        .to_str()
        .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
    let saved = Saved {
        version: VERSION,
        folder: text.into(),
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
