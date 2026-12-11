//! Where the data folder lives.
//!
//! The default is the system data folder. Like an Obsidian vault, any other folder
//! can be opened as a data folder: the app keeps a list of the ones it has seen and
//! which of them is current, in a small file in the system config folder, never in
//! a database (it says where the databases are). Taking a folder off the list never
//! touches its files. `ATLAS_LEARN_DB` overrides everything, for development. A saved folder that cannot be used is reported and the default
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
const VERSION: u64 = 2;
const MAX_PATH: usize = 1024;

/// The saved choices (version 2). Version 1 held a single `folder`.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Config {
    version: u64,
    /// The id of the vault that opens next; none means the default folder.
    #[serde(default)]
    current: Option<String>,
    #[serde(default)]
    vaults: Vec<Vault>,
    /// The database to copy into the current vault at the next start (the "move my data" choice).
    /// Doing it at start means nothing written before the restart is left behind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    move_from: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Vault {
    id: String,
    path: String,
    #[serde(default)]
    last_opened: u64,
}

/// A known folder, for the list in Settings.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listed {
    pub id: String,
    pub path: String,
    /// The last part of the path.
    pub name: String,
    /// It opens at the next start.
    pub current: bool,
    /// The folder exists now.
    pub available: bool,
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
    let _lock = match lock(config) {
        Ok(lock) => lock,
        Err(e) => return Ok(fallback(warn("unreadable", e))),
    };
    let mut saved = match load(config) {
        Ok(saved) => saved,
        Err(e) => return Ok(fallback(warn("unreadable", e))),
    };
    let Some(id) = saved.current.clone() else {
        return Ok(fallback(None));
    };
    let path = saved
        .vaults
        .iter()
        .find(|v| v.id == id)
        .map(|v| v.path.clone());
    let folder = match path
        .ok_or_else(|| Error::Rejected("that folder is not in the list".into()))
        .and_then(|p| validate_folder(Path::new(&p)))
        .and_then(|f| check_target(&f).map(|_| f))
    {
        Ok(folder) => folder,
        Err(e) => return Ok(fallback(warn("unusable", e))),
    };
    let main = folder.join(DB_NAME);
    let moving = saved.move_from.take();
    let outcome = match &moving {
        Some(from) => {
            // The choice is used once. It is cleared before copying, so a copy that is cut short
            // is not tried again, and a failure to clear it stops the move.
            store(config, &saved)
                .and_then(|()| move_now(Path::new(from), &main))
                .map_err(|e| ("move_failed", e))
        }
        None if !main.exists() => Err((
            "unusable",
            Error::Rejected("the folder has no Atlas Learn database".into()),
        )),
        None => Ok(()),
    };
    match outcome {
        Ok(()) => {
            if let Some(v) = saved.vaults.iter_mut().find(|v| v.id == id) {
                v.last_opened = unix_now();
            }
            let _ = store(config, &saved);
            Ok(Resolved {
                main,
                custom: true,
                env: false,
                warning: None,
            })
        }
        // The data the user was working on stays open, so nothing seems to vanish.
        Err(("move_failed", e)) => {
            let source = PathBuf::from(moving.unwrap_or_default());
            if source.is_file() {
                saved.current = source
                    .parent()
                    .and_then(|p| fs::canonicalize(p).ok())
                    .and_then(|p| {
                        saved
                            .vaults
                            .iter()
                            .find(|v| fs::canonicalize(&v.path).is_ok_and(|q| q == p))
                    })
                    .map(|v| v.id.clone());
                let _ = store(config, &saved);
                let custom = saved.current.is_some();
                return Ok(Resolved {
                    main: source,
                    custom,
                    env: false,
                    warning: warn("move_failed", e),
                });
            }
            saved.current = None;
            let _ = store(config, &saved);
            Ok(fallback(warn("move_failed", e)))
        }
        // The folder may be back later (a drive that is not mounted), so the choice is kept.
        Err((reason, e)) => Ok(fallback(warn(reason, e))),
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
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

/// The saved choices. A missing file is an empty list; a version 1 file is converted.
fn load(config: &Path) -> Result<Config> {
    let bytes = match fs::read(config) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Config::default()),
        Err(e) => return Err(e.into()),
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    match value["version"].as_u64() {
        Some(v) if v > VERSION => Err(Error::Rejected(
            "it was saved by a newer version of the app".into(),
        )),
        Some(1) => {
            let folder = value["folder"].as_str().unwrap_or_default().to_string();
            let id = stable_id(&folder);
            Ok(Config {
                version: VERSION,
                current: Some(id.clone()),
                vaults: vec![Vault {
                    id,
                    path: folder,
                    last_opened: 0,
                }],
                move_from: value["move_from"].as_str().map(String::from),
            })
        }
        _ => Ok(serde_json::from_value(value)?),
    }
}

/// Held while the list is read, changed and written, so two running copies of the app, or two
/// commands, take turns. Released when the returned file is dropped.
fn lock(config: &Path) -> Result<fs::File> {
    if let Some(parent) = config.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config.with_extension("lock"))?;
    file.lock()?;
    Ok(file)
}

/// The same text always gives the same id, so a version 1 file converts the same way every time.
fn stable_id(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn new_id() -> String {
    format!("{:016x}", rand::random::<u64>())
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

/// The id of `folder` in the list, adding it when it is new. Paths are compared in canonical form.
fn enlist(saved: &mut Config, folder: &Path) -> Result<String> {
    let text = folder
        .to_str()
        .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
    let known = saved
        .vaults
        .iter()
        .find(|v| v.path == text || fs::canonicalize(&v.path).is_ok_and(|p| p == folder));
    if let Some(vault) = known {
        return Ok(vault.id.clone());
    }
    let id = new_id();
    saved.vaults.push(Vault {
        id: id.clone(),
        path: text.into(),
        last_opened: 0,
    });
    Ok(id)
}

/// Saves the chosen folder in the list and makes it current; it opens when the app starts again.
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
    let _lock = lock(config)?;
    let mut saved = load(config)?;
    let move_from = match mode {
        Mode::Move => {
            if target.has_data {
                return Err(Error::Rejected(
                    "that folder already holds Atlas Learn data, so nothing was moved".into(),
                ));
            }
            let from = current
                .to_str()
                .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
            Some(String::from(from))
        }
        Mode::Use => {
            ensure_main(&folder.join(DB_NAME))?;
            None
        }
    };
    saved.current = Some(enlist(&mut saved, &folder)?);
    saved.move_from = move_from;
    store(config, &saved)
}

/// The folders the app knows, most recently opened first.
pub fn list(config: &Path) -> Result<Vec<Listed>> {
    let saved = load(config)?;
    let mut vaults = saved.vaults.clone();
    vaults.sort_by_key(|v| std::cmp::Reverse(v.last_opened));
    Ok(vaults
        .into_iter()
        .map(|v| Listed {
            current: saved.current.as_deref() == Some(v.id.as_str()),
            available: Path::new(&v.path).is_dir(),
            name: Path::new(&v.path)
                .file_name()
                .map_or_else(|| v.path.clone(), |n| n.to_string_lossy().into_owned()),
            id: v.id,
            path: v.path,
        })
        .collect())
}

/// Makes a listed folder current, after checking it again. It opens at the next start.
pub fn open_vault(config: &Path, id: &str) -> Result<()> {
    let _lock = lock(config)?;
    let mut saved = load(config)?;
    let path = saved
        .vaults
        .iter()
        .find(|v| v.id == id)
        .map(|v| v.path.clone())
        .ok_or_else(|| Error::Rejected("that folder is not in the list".into()))?;
    let folder = validate_folder(Path::new(&path))?;
    check_target(&folder)?;
    // Only choosing a folder makes a database, so one that is only empty because a drive is
    // not mounted is not mistaken for data.
    if !folder.join(DB_NAME).exists() {
        return Err(Error::Rejected(
            "the folder has no Atlas Learn database".into(),
        ));
    }
    saved.current = Some(id.into());
    saved.move_from = None;
    store(config, &saved)
}

/// Takes a folder off the list. Its files are not touched, and the current one stays.
pub fn forget(config: &Path, id: &str) -> Result<()> {
    let _lock = lock(config)?;
    let mut saved = load(config)?;
    if saved.current.as_deref() == Some(id) {
        return Err(Error::Rejected(
            "the folder that opens next cannot be removed from the list".into(),
        ));
    }
    let before = saved.vaults.len();
    saved.vaults.retain(|v| v.id != id);
    if saved.vaults.len() == before {
        return Err(Error::Rejected("that folder is not in the list".into()));
    }
    store(config, &saved)
}

/// Goes back to the default folder. No data is touched and the list is kept.
pub fn use_default(config: &Path) -> Result<()> {
    let _lock = lock(config)?;
    let mut saved = load(config)?;
    saved.current = None;
    saved.move_from = None;
    store(config, &saved)
}

fn store(config: &Path, saved: &Config) -> Result<()> {
    let saved = Config {
        version: VERSION,
        ..saved.clone()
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
            copy_database(src, dst)?;
            made.push(dst.clone());
        }
        match fs::read(source.registry_path()) {
            Ok(bytes) => {
                let dst = target.registry_path();
                write_then_place(&dst, |_, file| Ok(file.write_all(&bytes)?))?;
                made.push(dst);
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

/// Fills a file of our own under a temporary name (which is not a database name, so a copy cut
/// short is never taken for data), makes it durable, then gives it its real name. A file that
/// is already there is never replaced.
fn write_then_place(
    dst: &Path,
    fill: impl FnOnce(&Path, &mut fs::File) -> Result<()>,
) -> Result<()> {
    let temporary = dst.with_file_name(format!(".atlas-copy-{:016x}.tmp", rand::random::<u64>()));
    let placed = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        fill(&temporary, &mut file)?;
        file.sync_all()?;
        if dst.exists() {
            return Err(Error::Rejected(
                "that folder already holds Atlas Learn data, so nothing was moved".into(),
            ));
        }
        Ok(fs::rename(&temporary, dst)?)
    })();
    if placed.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    placed
}

/// A consistent copy, WAL content included. `VACUUM INTO` accepts the empty file made for it.
fn copy_database(from: &Path, to: &Path) -> Result<()> {
    write_then_place(to, |temporary, _| {
        let conn = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let target = temporary
            .to_str()
            .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
        conn.execute("VACUUM INTO ?1", [target])?;
        Ok(())
    })
}
