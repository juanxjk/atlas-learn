//! Profiles: one database file each, listed in a small registry beside them.
//!
//! Profiles organise study data. They are not a security boundary.
//!
//! Everything is named after the main database file, which is the default
//! profile: `<main>.profiles.json` and `<main>.profile-<id>.db`. No file name
//! comes from text the user typed.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::SCHEMA_VERSION;
use crate::{Db, Error, Result, format};

pub const DEFAULT_ID: &str = "default";
pub const MAX_NAME: usize = 40;
const DEFAULT_NAME: &str = "Default";
const VERSION: u64 = 1;
const ID_LENGTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Registry {
    version: u64,
    /// The profile used last.
    pub current: String,
    pub profiles: Vec<Profile>,
}

pub struct Profiles {
    main: PathBuf,
    name: String,
}

/// What the interface needs to show the profiles.
#[derive(Debug, Serialize)]
pub struct ProfileList {
    /// The profile that is open.
    pub active: String,
    pub profiles: Vec<Profile>,
    /// Why the profile used last is not the one open.
    pub warning: Option<String>,
}

/// What a profile holds, to tell profiles apart.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Figures {
    pub topics: i64,
    pub notes: i64,
    pub cards: i64,
    pub questions: i64,
    /// When something was last answered or an exam finished.
    pub last_studied: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProfileStats {
    pub id: String,
    /// `None` when the profile's file is missing or cannot be read.
    pub figures: Option<Figures>,
}

/// The one profile that is open. Data is only reached by naming it, so a call
/// made before a switch cannot act on another profile's data.
pub struct Session {
    store: Profiles,
    active: String,
    db: Db,
    warning: Option<String>,
}

impl Session {
    /// Opens the profile used last, or the default one if that fails.
    pub fn start(store: Profiles, now: i64) -> Result<Self> {
        let registry = store.load()?;
        let mut active = registry.current.clone();
        let mut warning = None;
        let db = match store.open(&active, now) {
            Ok(db) => db,
            Err(error) if active != DEFAULT_ID => {
                let name = &find(&registry, &active)?.name;
                warning = Some(format!("Could not open the profile \"{name}\": {error}"));
                active = DEFAULT_ID.into();
                store.open(&active, now)?
            }
            Err(error) => return Err(error),
        };
        Ok(Self {
            store,
            active,
            db,
            warning,
        })
    }

    /// The database, only if `profile` is the one open.
    pub fn db(&mut self, profile: &str) -> Result<&mut Db> {
        if profile != self.active {
            return Err(Error::Rejected(
                "another profile is open now, so nothing was changed".into(),
            ));
        }
        Ok(&mut self.db)
    }

    pub fn list(&self) -> Result<ProfileList> {
        Ok(ProfileList {
            active: self.active.clone(),
            profiles: self.store.load()?.profiles,
            warning: self.warning.clone(),
        })
    }

    /// The id and database file of every listed profile, to give to [`stats`].
    /// Counting can be slow, so it is done after the session is let go.
    pub fn files(&self) -> Result<Vec<(String, PathBuf)>> {
        let profiles = self.store.load()?.profiles;
        Ok(profiles
            .into_iter()
            .map(|p| {
                let path = self.store.path(&p.id);
                (p.id, path)
            })
            .collect())
    }

    pub fn create(&self, name: &str) -> Result<String> {
        Ok(self.store.create(name)?.id)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        self.store.rename(id, name)
    }

    /// Opens another profile. On failure the current one stays open.
    pub fn switch(&mut self, id: &str, now: i64) -> Result<()> {
        if id != self.active {
            let db = self.store.open(id, now)?;
            self.store.set_current(id)?;
            self.db = db;
            self.active = id.into();
        }
        self.warning = None;
        Ok(())
    }
}

impl Profiles {
    /// `main` is the database of the default profile, normally `db::default_path()`.
    pub fn new(main: PathBuf) -> Result<Self> {
        let name = main
            .file_name()
            .and_then(OsStr::to_str)
            .filter(|name| *name != ":memory:")
            .ok_or_else(|| Error::Rejected("the database path must name a file".into()))?
            .to_string();
        Ok(Self { main, name })
    }

    /// The registry as it should be, even if its file is missing or damaged.
    /// Reading never writes.
    pub fn load(&self) -> Result<Registry> {
        let stored = self.read()?.unwrap_or_else(|| Registry {
            version: VERSION,
            current: DEFAULT_ID.into(),
            profiles: Vec::new(),
        });

        let mut ids = HashSet::new();
        let mut entries: Vec<Profile> = stored
            .profiles
            .into_iter()
            .filter(|p| is_id(&p.id) && ids.insert(p.id.clone()))
            .collect();
        if ids.insert(DEFAULT_ID.into()) {
            entries.insert(
                0,
                Profile {
                    id: DEFAULT_ID.into(),
                    name: DEFAULT_NAME.into(),
                },
            );
        }
        // A database the registry does not list is still someone's data.
        for id in self.files()? {
            if ids.insert(id.clone()) {
                entries.push(Profile {
                    id,
                    name: String::new(),
                });
            }
        }

        let mut taken = HashSet::new();
        for entry in &mut entries {
            entry.name = match valid_name(&entry.name) {
                Ok(name) if taken.insert(name.to_lowercase()) => name,
                _ => String::new(),
            };
        }
        let mut number = 0;
        for entry in entries.iter_mut().filter(|p| p.name.is_empty()) {
            entry.name = loop {
                number += 1;
                let name = format!("Recovered profile {number}");
                if taken.insert(name.to_lowercase()) {
                    break name;
                }
            };
        }

        let current = if ids.contains(&stored.current) {
            stored.current
        } else {
            DEFAULT_ID.into()
        };
        Ok(Registry {
            version: VERSION,
            current,
            profiles: entries,
        })
    }

    /// Opens a listed profile. Only the default one gets the example studies.
    pub fn open(&self, id: &str, now: i64) -> Result<Db> {
        find(&self.load()?, id)?;
        let path = self.path(id);
        if id == DEFAULT_ID {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            let mut db = Db::open(&path)?;
            db.seed_if_empty(now)?;
            return Ok(db);
        }
        // Opening a missing file would create an empty one and hide the loss.
        if !path.is_file() {
            return Err(Error::Rejected(
                "the file of this profile is missing".into(),
            ));
        }
        Db::open(&path)
    }

    /// Adds an empty profile and returns it. It does not become current.
    pub fn create(&self, name: &str) -> Result<Profile> {
        let name = valid_name(name)?;
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        check_free(&registry, &name, None)?;
        let (id, path) = self.reserve()?;
        let profile = Profile { id, name };
        registry.profiles.push(profile.clone());
        let stored = Db::open(&path)
            .map(drop)
            .and_then(|()| self.save(&registry));
        if let Err(error) = stored {
            // The file was made just now and holds nothing.
            let _ = fs::remove_file(&path);
            return Err(error);
        }
        Ok(profile)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        let name = valid_name(name)?;
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        find(&registry, id)?;
        check_free(&registry, &name, Some(id))?;
        for profile in registry.profiles.iter_mut().filter(|p| p.id == id) {
            profile.name.clone_from(&name);
        }
        self.save(&registry)
    }

    pub fn set_current(&self, id: &str) -> Result<()> {
        let _lock = self.lock()?;
        let mut registry = self.load()?;
        find(&registry, id)?;
        registry.current = id.into();
        self.save(&registry)
    }

    /// Where a profile's database is. `id` must be listed or freshly made.
    pub(crate) fn path(&self, id: &str) -> PathBuf {
        if id == DEFAULT_ID {
            self.main.clone()
        } else {
            self.beside(&format!(".profile-{id}.db"))
        }
    }

    pub(crate) fn registry_path(&self) -> PathBuf {
        self.beside(".profiles.json")
    }

    fn beside(&self, suffix: &str) -> PathBuf {
        self.main.with_file_name(format!("{}{suffix}", self.name))
    }

    /// Held while the registry is read, changed and written, so two running copies
    /// of the app take turns. Released when the returned file is dropped.
    fn lock(&self) -> Result<fs::File> {
        if let Some(folder) = self.main.parent() {
            fs::create_dir_all(folder)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.beside(".profiles.lock"))?;
        file.lock()?;
        Ok(file)
    }

    /// `None` when there is no registry or it cannot be understood.
    fn read(&self) -> Result<Option<Registry>> {
        let bytes = match fs::read(self.registry_path()) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return Ok(None);
        };
        if value["version"].as_u64().is_some_and(|v| v > VERSION) {
            return Err(Error::Rejected(
                "the list of profiles was written by a newer version of the app".into(),
            ));
        }
        Ok(serde_json::from_value(value).ok())
    }

    /// Replaces the registry in one step, keeping a damaged one aside.
    fn save(&self, registry: &Registry) -> Result<()> {
        let path = self.registry_path();
        if path.exists() && self.read()?.is_none() {
            let aside = (1..)
                .map(|n| self.beside(&format!(".profiles.damaged-{n}.json")))
                .find(|p| !p.exists())
                .expect("the range does not end");
            fs::rename(&path, aside)?;
        }
        // A name of its own, so no other writer can truncate or move it.
        let temporary = self.beside(&format!(".profiles.{:016x}.tmp", rand::random::<u64>()));
        let written = write_new(&temporary, &serde_json::to_vec_pretty(registry)?)
            .and_then(|()| fs::rename(&temporary, path));
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        Ok(written?)
    }

    /// Ids of the profile databases present, in a stable order.
    pub(crate) fn files(&self) -> Result<Vec<String>> {
        let folder = match self.main.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => Path::new("."),
        };
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let prefix = format!("{}.profile-", self.name);
        let mut ids = Vec::new();
        for entry in entries {
            let file = entry?.file_name();
            let id = file
                .to_str()
                .and_then(|f| f.strip_prefix(&prefix))
                .and_then(|f| f.strip_suffix(".db"));
            if let Some(id) = id.filter(|id| is_generated(id)) {
                ids.push(id.to_string());
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// Makes an empty file under a new random id.
    fn reserve(&self) -> Result<(String, PathBuf)> {
        if let Some(folder) = self.main.parent() {
            fs::create_dir_all(folder)?;
        }
        loop {
            let id = format!("{:016x}", rand::random::<u64>());
            let path = self.path(&id);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok((id, path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

/// Figures for each of [`Session::files`]. Reading them changes no data.
pub fn stats(files: Vec<(String, PathBuf)>) -> Vec<ProfileStats> {
    files
        .into_iter()
        .map(|(id, path)| ProfileStats {
            figures: figures(&path).ok().flatten(),
            id,
        })
        .collect()
}

/// Read-only, so a profile that is not open is never created, migrated or changed.
/// `None` for a schema this version does not know.
fn figures(path: &Path) -> Result<Option<Figures>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut conn = Connection::open_with_flags(path, flags)?;
    // The window is waiting, so give up soon rather than late.
    conn.busy_timeout(Duration::from_millis(500))?;
    // One transaction, so the figures agree with each other.
    let tx = conn.transaction()?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version != SCHEMA_VERSION {
        return Ok(None);
    }
    let mut figures = Figures {
        topics: tx.query_row("SELECT count(*) FROM topics", [], |r| r.get(0))?,
        ..Figures::default()
    };
    let mut kinds = tx.prepare("SELECT kind, count(*) FROM items GROUP BY kind")?;
    for row in kinds.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
        let (kind, count) = row?;
        match kind.as_str() {
            "note" => figures.notes = count,
            "card" => figures.cards = count,
            "multiple_choice" => figures.questions = count,
            _ => {}
        }
    }
    // The log only grows, so its last row is the latest answer.
    let answered: Option<i64> = tx
        .query_row(
            "SELECT at FROM review_log ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let examined: Option<i64> =
        tx.query_row("SELECT max(finished_at) FROM exams", [], |r| r.get(0))?;
    figures.last_studied = answered.max(examined);
    Ok(Some(figures))
}

fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn is_generated(id: &str) -> bool {
    id.len() == ID_LENGTH && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Ids become file names, so even those from the registry are checked.
fn is_id(id: &str) -> bool {
    id == DEFAULT_ID || is_generated(id)
}

/// The rules for topic names, on one line and shorter.
fn valid_name(name: &str) -> Result<String> {
    let name = format::topic_name(name)?;
    if name.chars().any(char::is_control) {
        return Err(Error::Invalid(vec![
            "name: must be a single line of text".into(),
        ]));
    }
    if name.chars().count() > MAX_NAME {
        return Err(Error::Invalid(vec![format!(
            "name: must have {MAX_NAME} characters at most"
        )]));
    }
    Ok(name)
}

fn find<'a>(registry: &'a Registry, id: &str) -> Result<&'a Profile> {
    registry
        .profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| Error::Rejected("this profile does not exist".into()))
}

/// Profile names are unique, ignoring case.
fn check_free(registry: &Registry, name: &str, except: Option<&str>) -> Result<()> {
    let fold = name.to_lowercase();
    if registry
        .profiles
        .iter()
        .any(|p| Some(p.id.as_str()) != except && p.name.to_lowercase() == fold)
    {
        return Err(Error::Rejected(format!(
            "a profile named \"{name}\" already exists"
        )));
    }
    Ok(())
}
