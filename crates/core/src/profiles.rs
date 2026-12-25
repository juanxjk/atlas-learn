//! Profiles: each one a folder (see [`crate::profile_folder`]), listed in the app's own
//! database (see [`crate::app_db`]).
//!
//! Profiles organise study data. They are not a security boundary.
//!
//! Everything is named after the file given to [`Profiles::new`], the old default
//! database: `<stem>.app.db` is the list, `<stem>.profiles/<id>/` holds a profile that
//! has no folder of its own, and the old `<name>.profiles.json` and `<name>.profile-<id>.db`
//! are read once, to migrate. No file name comes from text the user typed.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::app_db::{self, AppDb, Row};
use crate::db::{OLDEST_SCHEMA_VERSION, SCHEMA_VERSION};
use crate::profile_folder::{self, Manifest};
use crate::{Db, Error, Result, format};

pub const DEFAULT_ID: &str = "default";
pub const MAX_NAME: usize = 40;
const DEFAULT_NAME: &str = "Default";
/// The version of the old JSON registry.
const VERSION: u64 = 1;
const ID_LENGTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// The profile's own folder, or `None` for its place in the data root.
    #[serde(default)]
    pub folder: Option<String>,
    /// Where the profile's folder is, in full. Filled in when the list is read.
    #[serde(default)]
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Registry {
    version: u64,
    /// The profile that opens at start. The old registry called it the one used last.
    #[serde(alias = "current")]
    pub default: String,
    pub profiles: Vec<Profile>,
}

/// What to do with a profile's data when it gets a folder of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMode {
    /// Copy the profile there. The old database and manifest are set aside, not deleted.
    Move,
    /// The folder already holds the profile: use what it holds.
    Use,
}

#[derive(Clone)]
pub struct Profiles {
    /// The old default database, which names everything else.
    main: PathBuf,
    name: String,
    app_path: PathBuf,
    pub(crate) root: PathBuf,
}

/// What the interface needs to show the profiles.
#[derive(Debug, Serialize)]
pub struct ProfileList {
    /// The profile that is open. `None` when none could be opened, for example because every
    /// profile is on a drive that is not connected.
    pub active: Option<String>,
    /// The profile that opens at start.
    pub default: String,
    /// The folder where a new profile is kept when the user picks none. A folder for the profile is made inside.
    pub root: String,
    pub profiles: Vec<Profile>,
    /// Why the profile used last is not the one open, or what the first start could not move.
    pub warning: Option<String>,
}

/// What a profile holds, to tell profiles apart.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Figures {
    pub topics: i64,
    pub notes: i64,
    pub cards: i64,
    pub questions: i64,
    pub challenges: i64,
    pub code: i64,
    pub drawings: i64,
    /// When something was last answered or an exam finished.
    pub last_studied: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ProfileStats {
    pub id: String,
    /// `None` when the profile's file is missing or cannot be read.
    pub figures: Option<Figures>,
    /// The profile's database is there. A profile on a drive that is not connected is not.
    pub available: bool,
    /// Written by a newer version of the app, so it cannot be opened here.
    pub newer: bool,
}

/// The first start's notice and what could not be opened, as one text, or nothing.
/// The agents' switches a profile gets when it is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Agents {
    /// Reading on and writing off, as for any profile made now.
    ReadOnly,
    /// Neither, until the user allows it. Used by restoring a backup.
    Neither,
}

fn join(notice: Option<String>, problems: Vec<String>) -> Option<String> {
    let all: Vec<String> = notice.into_iter().chain(problems).collect();
    (!all.is_empty()).then(|| all.join("\n"))
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The one profile that is open. Data is only reached by naming it, so a call
/// made before a switch cannot act on another profile's data. It also owns the
/// profile's folder (a lock file), so no other copy of the app writes to it.
pub struct Session {
    store: Profiles,
    active: Option<String>,
    db: Option<Db>,
    /// Held for as long as the profile is open.
    _owner: Option<fs::File>,
    warning: Option<String>,
}

impl Session {
    /// Opens the profile used last, or else the default one, or else any that can be opened. If none
    /// can, the session starts with no profile open and says why, so the profiles can be managed.
    pub fn start(store: Profiles, now: i64) -> Result<Self> {
        let registry = store.load()?;
        let notice = store.take_notice()?;
        let mut order: Vec<&Profile> = Vec::new();
        for id in [registry.default.as_str(), DEFAULT_ID] {
            if let Some(p) = registry.profiles.iter().find(|p| p.id == id)
                && !order.iter().any(|o| o.id == p.id)
            {
                order.push(p);
            }
        }
        for p in &registry.profiles {
            if !order.iter().any(|o| o.id == p.id) {
                order.push(p);
            }
        }
        let mut problems: Vec<String> = Vec::new();
        for profile in &order {
            match store.open_owned(&profile.id, now) {
                Ok((db, owner)) => {
                    return Ok(Self {
                        store,
                        active: Some(profile.id.clone()),
                        db: Some(db),
                        _owner: Some(owner),
                        warning: join(notice, problems),
                    });
                }
                Err(error) => problems.push(format!(
                    "Could not open the profile \"{}\": {error}",
                    profile.name
                )),
            }
        }
        Ok(Self {
            store,
            active: None,
            db: None,
            _owner: None,
            warning: join(notice, problems),
        })
    }

    /// The open profile and its database's change counter (see [`Db::data_version`]), or nothing
    /// when no profile is open. A change in the number, for the same profile, means a program
    /// outside this one wrote to it.
    pub fn data_version(&self) -> Option<(String, i64)> {
        match (&self.active, &self.db) {
            (Some(id), Some(db)) => db.data_version().ok().map(|v| (id.clone(), v)),
            _ => None,
        }
    }

    /// The database, only if `profile` is the one open.
    pub fn db(&mut self, profile: &str) -> Result<&mut Db> {
        match (&self.active, &mut self.db) {
            (Some(active), Some(db)) if active == profile => Ok(db),
            (None, _) => Err(Error::Rejected(
                "no profile is open, so nothing was changed".into(),
            )),
            _ => Err(Error::Rejected(
                "another profile is open now, so nothing was changed".into(),
            )),
        }
    }

    pub fn list(&self) -> Result<ProfileList> {
        let registry = self.store.load()?;
        Ok(ProfileList {
            active: self.active.clone(),
            default: registry.default,
            root: self.store.root.to_string_lossy().into_owned(),
            profiles: registry.profiles,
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
                let path = profile_folder::db_path(&self.store.folder_of(&p));
                (p.id, path)
            })
            .collect())
    }

    pub fn create(&self, name: &str) -> Result<String> {
        Ok(self.store.create(name)?.id)
    }

    /// Makes a profile, fills it and only then lists it (see [`Profiles::create_filled`]).
    pub fn create_filled(
        &self,
        name: &str,
        fill: impl FnOnce(&mut Db) -> Result<()>,
    ) -> Result<String> {
        Ok(self.store.create_filled(name, fill)?.id)
    }

    /// A handle on the profile store that does not borrow the session, so slow work with it can run
    /// without holding the session's lock.
    pub fn store(&self) -> Profiles {
        self.store.clone()
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        self.store.rename(id, name)
    }

    /// What AI agents may do in a profile.
    pub fn agents_access(&self, id: &str) -> Result<app_db::Access> {
        self.store.agents_access(id)
    }

    /// Switches agent reading or writing for a profile; `None` leaves a switch as it is.
    pub fn set_agents_access(
        &self,
        id: &str,
        read: Option<bool>,
        write: Option<bool>,
    ) -> Result<app_db::Access> {
        self.store.set_agents_access(id, read, write)
    }

    /// Makes a profile in a folder the user chose.
    pub fn create_in(&self, name: &str, folder: &Path) -> Result<String> {
        Ok(self.store.create_in(name, folder)?.id)
    }

    /// Lists a folder that already holds a profile.
    pub fn add_folder(&self, folder: &Path) -> Result<String> {
        Ok(self.store.add_folder(folder)?.id)
    }

    /// The profile that opens at start.
    pub fn set_default(&self, id: &str) -> Result<()> {
        self.store.set_default(id)
    }

    /// Takes a profile off the list, never touching its files. The open profile stays.
    pub fn forget(&self, id: &str) -> Result<()> {
        if self.active.as_deref() == Some(id) {
            return Err(Error::Rejected(
                "this profile is open, so it cannot be removed from the list".into(),
            ));
        }
        self.store.forget(id)
    }

    /// Gives a profile a folder of its own (`Some`), or brings it back to its place in the data
    /// root (`None`). The open profile may be moved: the copy is taken from the live connection while
    /// nothing else can write, and the new connection takes over before the old one is dropped.
    /// Whatever goes wrong, the profile keeps working where it was. Nothing is deleted.
    pub fn set_folder(
        &mut self,
        id: &str,
        folder: Option<&Path>,
        mode: FolderMode,
        now: i64,
    ) -> Result<Option<String>> {
        let registry = self.store.load()?;
        let profile = find(&registry, id)?.clone();
        let current = self.store.folder_of(&profile);
        if profile_folder::holds_newer(&current) {
            return Err(profile_folder::newer());
        }
        let target = self.store.target_folder(&registry, &profile, folder)?;
        // Compared in canonical form: a data root may sit behind a symbolic link.
        if fs::canonicalize(&current).is_ok_and(|c| c == target) {
            return Err(Error::Rejected(
                "that profile already uses that folder".into(),
            ));
        }
        let active = self.active.as_deref() == Some(id);
        // No other copy of the app may be using it, and the moving one is the open one.
        let held = if active {
            None
        } else {
            if !current.is_dir() {
                return Err(Error::Rejected(
                    "the file of this profile is missing".into(),
                ));
            }
            Some(profile_folder::lock(&current)?.ok_or_else(|| {
                Error::Rejected("this profile is open in another copy of the app".into())
            })?)
        };
        let manifest = Manifest {
            version: profile_folder::VERSION,
            id: profile.id.clone(),
            name: profile.name.clone(),
        };
        let mut made: Vec<PathBuf> = Vec::new();
        let mut lock_new = false;
        let mut write_guard: Option<Connection> = None;
        let mut mark_warning: Option<String> = None;
        let stored = if mode == FolderMode::Move {
            if profile_folder::holds_profile(&target) {
                return Err(Error::Rejected(
                    "that folder already holds a profile".into(),
                ));
            }
            let from = profile_folder::db_path(&current);
            // Holds the write lock of the old database until it is marked as moved, so a program
            // that writes to it from outside (the MCP server) cannot commit between the copy and
            // the move. Readers, the copy included, are not held up.
            if from.is_file() {
                let held_open =
                    Connection::open_with_flags(&from, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(
                        |_| Error::Rejected("the file of this profile is missing".into()),
                    )?;
                held_open.busy_timeout(Duration::from_secs(5))?;
                held_open.execute_batch("BEGIN IMMEDIATE")?;
                write_guard = Some(held_open);
            }
            let separate;
            let source = if let (true, Some(db)) = (active, &self.db) {
                &db.conn
            } else {
                separate = Connection::open_with_flags(&from, OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .map_err(|_| Error::Rejected("the file of this profile is missing".into()))?;
                &separate
            };
            made = profile_folder::copy_into(source, Some(&current), &target, &manifest)?;
            Ok(())
        } else {
            profile_folder::check_foreign(&target).and_then(|found| {
                // A copy of a profile that is already listed would be two profiles over one set of data.
                if found.id != profile.id && registry.profiles.iter().any(|p| p.id == found.id) {
                    return Err(Error::Rejected(
                        "that folder holds a copy of a profile that is already listed".into(),
                    ));
                }
                Ok(())
            })
        };
        let outcome = stored.and_then(|()| {
            // The new place is opened and owned before anything is committed.
            let opened = if active {
                lock_new = !target.join(profile_folder::LOCK_FILE).exists();
                let owner = profile_folder::lock(&target)?.ok_or_else(|| {
                    Error::Rejected("this profile is open in another copy of the app".into())
                })?;
                let db = Db::open(&profile_folder::db_path(&target))?;
                Some((db, owner))
            } else {
                None
            };
            // A folder of its own is stored as chosen; the place in the data root as nothing.
            let own = folder.map(|_| target.to_string_lossy().into_owned());
            self.store
                .app()?
                .immediate(|tx| app_db::set_folder(tx, id, own.as_deref()))?;
            Ok(opened)
        });
        match outcome {
            Err(error) => {
                for file in made {
                    let _ = fs::remove_file(file);
                }
                if lock_new {
                    let _ = fs::remove_file(target.join(profile_folder::LOCK_FILE));
                }
                Err(error)
            }
            Ok(opened) => {
                if let Some((db, owner)) = opened {
                    // The old connection and lock are let go here.
                    self.db = Some(db);
                    self._owner = Some(owner);
                }
                if let Some(guard) = write_guard.take() {
                    // A writer waiting on the lock now finds the old file marked as moved.
                    let marked = guard.execute_batch(&format!(
                        "PRAGMA application_id = {}; COMMIT;",
                        crate::db::MOVED_MARK
                    ));
                    if let Err(e) = &marked {
                        mark_warning = Some(format!(
                            "the old copy could not be marked as moved ({e}), so a program still writing to it may keep doing so"
                        ));
                    }
                    drop(guard);
                }
                // So the old place no longer looks like the profile, and it can move back. If that cannot
                // be done (a file in use), the move still stands and the user is told.
                let aside = (mode == FolderMode::Move)
                    .then(|| profile_folder::set_aside(&current, now).err())
                    .flatten()
                    .map(|e| {
                        format!(
                            "the old copy could not be renamed ({e}), so it still looks like a profile"
                        )
                    });
                let warning = match (aside, mark_warning) {
                    (Some(a), Some(m)) => Some(format!("{a}; {m}")),
                    (a, m) => a.or(m),
                };
                drop(held);
                Ok(warning)
            }
        }
    }

    /// Opens another profile. On failure the current one stays open.
    pub fn switch(&mut self, id: &str, now: i64) -> Result<()> {
        if self.active.as_deref() != Some(id) {
            let (db, owner) = self.store.open_owned(id, now)?;
            self.db = Some(db);
            self._owner = Some(owner);
            self.active = Some(id.into());
        }
        self.warning = None;
        Ok(())
    }
}

/// A profile found for a program that runs beside the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedProfile {
    pub id: String,
    pub name: String,
    /// The profile's database file. It exists, but has not been opened or checked yet.
    pub db: PathBuf,
    /// What agents may do here, as the user set it in the app.
    pub access: app_db::Access,
}

impl Profiles {
    /// Finds the database of one profile for a program that runs beside the app, without
    /// writing anything: unlike [`Profiles::load`] it never creates or migrates the app
    /// database, and it never marks a profile as opened. `wanted` is a profile id; without it
    /// the default profile is used, falling back as [`Profiles::load`] does.
    ///
    /// Refused: no app database yet, one from another version, one the app has not finished
    /// setting up, an unknown id, an unsafe stored folder, or a folder whose manifest names
    /// another profile.
    pub fn resolve_shared(&self, wanted: Option<&str>) -> Result<SharedProfile> {
        let not_ready = || {
            Error::Rejected("open Atlas Learn once first, so it can set up your profiles".into())
        };
        if !self.app_path.is_file() {
            return Err(not_ready());
        }
        let conn = Connection::open_with_flags(
            &self.app_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_secs(5))?;
        // One snapshot for every read: a profile removed meanwhile drops its switches with its row,
        // and no stored switch reads as on.
        conn.execute_batch("BEGIN")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > app_db::VERSION {
            return Err(Error::Rejected(
                "the list of profiles was written by a newer version of the app".into(),
            ));
        }
        if version != app_db::VERSION {
            return Err(Error::Rejected(
                "the list of profiles was written by a different version of Atlas Learn".into(),
            ));
        }
        if app_db::meta(&conn, "migrated_legacy")?.is_none() {
            return Err(not_ready());
        }
        let rows = app_db::list(&conn)?;
        let row = match wanted {
            Some(id) => rows
                .iter()
                .find(|r| r.id == id)
                .ok_or_else(|| Error::Rejected("no profile has that id".into()))?,
            None => app_db::meta(&conn, "default")?
                .and_then(|id| rows.iter().find(|r| r.id == id))
                .or_else(|| rows.iter().find(|r| r.id == DEFAULT_ID))
                .or_else(|| rows.first())
                .ok_or_else(not_ready)?,
        };
        let profile = Profile {
            id: row.id.clone(),
            name: row.name.clone(),
            folder: row.folder.clone(),
            location: String::new(),
        };
        let folder = match &profile.folder {
            // A stored folder is checked again whenever it is used.
            Some(stored) => crate::folders::validate_folder(Path::new(stored))?,
            None => self.folder_of(&profile),
        };
        let manifest = profile_folder::read_manifest(&folder)?
            .ok_or_else(|| Error::Rejected("the profile's folder holds no profile".into()))?;
        if manifest.id != profile.id {
            return Err(Error::Rejected(
                "the profile's folder belongs to another profile".into(),
            ));
        }
        let db = profile_folder::db_path(&folder);
        // A link could point at another profile's database, so only a plain file is served.
        if !profile_folder::is_plain_file(&db) {
            return Err(Error::Rejected(
                "the file of this profile is missing".into(),
            ));
        }
        let access = app_db::agents_access(&conn, &profile.id)?;
        Ok(SharedProfile {
            id: profile.id,
            name: profile.name,
            db,
            access,
        })
    }

    /// `main` is the old default database, normally `db::default_path()`. It names the files
    /// beside it; nothing is read or written until the profiles are first used.
    pub fn new(main: PathBuf) -> Result<Self> {
        let name = main
            .file_name()
            .and_then(OsStr::to_str)
            .filter(|name| *name != ":memory:")
            .ok_or_else(|| Error::Rejected("the database path must name a file".into()))?
            .to_string();
        let stem = Path::new(&name)
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or(&name)
            .to_string();
        Ok(Self {
            app_path: main.with_file_name(format!("{stem}.app.db")),
            root: main.with_file_name(format!("{stem}.profiles")),
            main,
            name,
        })
    }

    /// The profiles, from the app database. The first time, the old layout is migrated.
    pub fn load(&self) -> Result<Registry> {
        let db = self.app()?;
        let rows = db.list()?;
        let default = db
            .meta("default")?
            .filter(|c| rows.iter().any(|r| &r.id == c))
            .or_else(|| {
                rows.iter()
                    .find(|r| r.id == DEFAULT_ID)
                    .map(|r| r.id.clone())
            })
            .or_else(|| rows.first().map(|r| r.id.clone()))
            .unwrap_or_else(|| DEFAULT_ID.into());
        Ok(Registry {
            version: VERSION,
            default,
            profiles: rows
                .into_iter()
                .map(|r| {
                    let mut profile = Profile {
                        id: r.id,
                        name: r.name,
                        folder: r.folder,
                        location: String::new(),
                    };
                    profile.location = self.folder_of(&profile).to_string_lossy().into_owned();
                    profile
                })
                .collect(),
        })
    }

    pub(crate) fn app(&self) -> Result<AppDb> {
        let mut db = AppDb::open(&self.app_path)?;
        self.migrate(&mut db)?;
        Ok(db)
    }

    /// The folder of a profile: its own, or its place in the data root.
    pub(crate) fn folder_of(&self, profile: &Profile) -> PathBuf {
        profile
            .folder
            .as_ref()
            .map_or_else(|| self.root.join(&profile.id), PathBuf::from)
    }

    /// Takes what the first start could not move, to tell the user once.
    fn take_notice(&self) -> Result<Option<String>> {
        self.app()?.immediate(|tx| {
            let notice = app_db::meta(tx, "migration_notice")?;
            if notice.is_some() {
                app_db::delete_meta(tx, "migration_notice")?;
            }
            Ok(notice)
        })
    }

    /// Imports the old layout, once: a single `<name>` database, `<name>.profile-<id>.db` files and
    /// `<name>.profiles.json`. Each profile is copied into its own folder and checked before it is
    /// listed. The old files are never changed.
    fn migrate(&self, db: &mut AppDb) -> Result<()> {
        if db.meta("migrated_legacy")?.is_some() {
            return Ok(());
        }
        db.immediate(|tx| {
            if app_db::meta(tx, "migrated_legacy")?.is_some() {
                return Ok(());
            }
            let legacy = self.legacy_load()?;
            let new_install = self.is_new_install(&legacy);
            // Looked for before anything is copied, which makes such folders.
            let found_again = self.was_migrated_before();
            let mut skipped: Vec<String> = Vec::new();
            for profile in &legacy.profiles {
                let source = self.legacy_path(&profile.id);
                // A folder of ours that already holds this profile means the list was lost, not the
                // data: it is adopted as it is, never overwritten with the older copy.
                // One that a newer version wrote is left as it is too, and refused when opened.
                let own = self.root.join(&profile.id);
                let adopt = self.adoptable(&own, &profile.id)
                    || profile_folder::holds_newer(&own)
                    || profile_folder::has_journal(&own);
                if !adopt
                    && source.is_file()
                    && let Err(error) = self.copy_legacy(&source, profile)
                {
                    skipped.push(format!("\"{}\" ({error})", profile.name));
                    continue;
                }
                let row = Row {
                    id: profile.id.clone(),
                    name: profile.name.clone(),
                    folder: None,
                    created_at: unix_now(),
                    last_opened_at: None,
                };
                // On a new install the default profile is as new as any the user makes.
                if found_again {
                    insert_found(tx, &row)?;
                } else if new_install {
                    app_db::insert_new(tx, &row)?;
                } else {
                    app_db::insert(tx, &row)?;
                }
            }
            self.recover_listed_folders(tx)?;
            app_db::set_meta(tx, "default", &legacy.default)?;
            if !skipped.is_empty() {
                app_db::set_meta(
                    tx,
                    "migration_notice",
                    &format!(
                        "These profiles could not be moved into their own folders and are not listed: {}. Their files are where they were.",
                        skipped.join(", ")
                    ),
                )?;
            }
            // The mark that the old layout was imported, which outlives the app database and the
            // data root: a copy of the old registry, or an empty file when there was none. Written
            // before the commit, so no import goes unmarked; one that fails after it is taken for
            // a lost list next time, the safe side.
            if !new_install {
                self.mark_imported();
            }
            app_db::set_meta(tx, "migrated_legacy", "1")?;
            Ok(())
        })
    }

    fn mark_imported(&self) {
        let json = self.legacy_registry_path();
        let kept = self.beside(".profiles.json.migrated");
        if !kept.exists() {
            let _ = if json.is_file() {
                fs::copy(&json, kept).map(drop)
            } else {
                fs::write(kept, "")
            };
        }
    }

    /// Nothing was here before: no old database or registry, not even a damaged one, and nothing
    /// where the default profile will be. `legacy` then lists only the default profile.
    fn is_new_install(&self, legacy: &Registry) -> bool {
        let absent = |path: PathBuf| matches!(fs::symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        legacy.profiles.len() == 1
            && absent(self.legacy_path(DEFAULT_ID))
            && absent(self.legacy_registry_path())
            && absent(self.root.join(DEFAULT_ID))
    }

    /// The app database is new, yet an earlier one was here: the data root has something under a
    /// profile's id, or the old registry was marked as imported. The agent switches were lost with
    /// it. Whatever is under the id counts, also a folder the profile was moved out of. An
    /// interrupted first migration looks the same, and, like a data root that cannot be read, errs
    /// to the safe side.
    fn was_migrated_before(&self) -> bool {
        if self.beside(".profiles.json.migrated").exists() {
            return true;
        }
        match fs::read_dir(&self.root) {
            Ok(mut entries) => entries
                .any(|entry| entry.map_or(true, |e| e.file_name().to_str().is_some_and(is_id))),
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        }
    }

    /// One old database into its folder in the data root.
    fn copy_legacy(&self, source: &Path, profile: &Profile) -> Result<()> {
        let folder = self.root.join(&profile.id);
        // Something already in the way (an interrupted earlier copy, or a profile that is not this
        // one) is set aside under an inert name, never deleted.
        if profile_folder::holds_profile(&folder) {
            profile_folder::set_aside(&folder, unix_now())?;
        }
        let conn = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let manifest = Manifest {
            version: profile_folder::VERSION,
            id: profile.id.clone(),
            name: profile.name.clone(),
        };
        profile_folder::copy_into(&conn, None, &folder, &manifest)?;
        Ok(())
    }

    /// The folder holds this very profile, whole enough to open.
    fn adoptable(&self, folder: &Path, id: &str) -> bool {
        matches!(profile_folder::read_manifest(folder), Ok(Some(m)) if m.id == id)
            && profile_folder::check_recovered(folder).is_ok()
    }

    /// Profile folders in the data root that the list does not know, for example profiles made after
    /// an earlier migration when the app database was lost, are listed again.
    fn recover_listed_folders(&self, tx: &rusqlite::Transaction) -> Result<()> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Ok(());
        };
        let mut folders: Vec<(String, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
            .filter(|(id, _)| is_id(id))
            .collect();
        folders.sort();
        for (id, folder) in folders {
            let rows = app_db::list(tx)?;
            // One of a newer version is listed too, so that it does not vanish: opening it says why.
            if rows.iter().any(|r| r.id == id)
                || !(self.adoptable(&folder, &id) || profile_folder::holds_newer(&folder))
            {
                continue;
            }
            let wanted = profile_folder::any_name(&folder)
                .and_then(|n| valid_name(&n).ok())
                .filter(|n| check_free(&rows, n, None).is_ok());
            let name = wanted.unwrap_or_else(|| {
                (1..)
                    .map(|n| format!("Recovered profile {n}"))
                    .find(|n| check_free(&rows, n, None).is_ok())
                    .expect("the range does not end")
            });
            insert_found(
                tx,
                &Row {
                    id,
                    name,
                    folder: None,
                    created_at: unix_now(),
                    last_opened_at: None,
                },
            )?;
        }
        Ok(())
    }

    /// Where the database is and whether this profile may be created there.
    pub(crate) fn locate(&self, id: &str) -> Result<(Profile, PathBuf)> {
        let registry = self.load()?;
        let profile = find(&registry, id)?.clone();
        let folder = self.folder_of(&profile);
        profile_folder::refuse_newer(&folder)?;
        Ok((profile, folder))
    }

    /// A folder may belong to one profile only, and may not lie inside another profile's folder (or
    /// contain it) or inside the data root's own place for profiles.
    fn check_unshared(
        &self,
        profiles: &[(String, PathBuf)],
        except: Option<&str>,
        target: &Path,
    ) -> Result<()> {
        let taken = || Error::Rejected("that folder is already used by another profile".into());
        let root = fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
        if target.starts_with(&root) || root.starts_with(target) {
            return Err(taken());
        }
        for (_, there) in profiles
            .iter()
            .filter(|(id, _)| Some(id.as_str()) != except)
        {
            let there = fs::canonicalize(there).unwrap_or_else(|_| there.clone());
            if target.starts_with(&there) || there.starts_with(target) {
                return Err(taken());
            }
        }
        Ok(())
    }

    /// Each row's id and folder, the data root's place for the ones with no folder of their own.
    pub(crate) fn folders_of(&self, rows: &[Row]) -> Vec<(String, PathBuf)> {
        rows.iter()
            .map(|r| {
                let folder = r
                    .folder
                    .as_ref()
                    .map_or_else(|| self.root.join(&r.id), PathBuf::from);
                (r.id.clone(), folder)
            })
            .collect()
    }

    /// Where a profile's folder would be: the chosen one, checked, or its own place in the data root.
    fn target_folder(
        &self,
        registry: &Registry,
        profile: &Profile,
        chosen: Option<&Path>,
    ) -> Result<PathBuf> {
        let Some(chosen) = chosen else {
            let own = self.root.join(&profile.id);
            fs::create_dir_all(&own)?;
            return fs::canonicalize(own).map_err(Error::from);
        };
        let target = crate::folders::validate_folder(chosen)?;
        let listed: Vec<(String, PathBuf)> = registry
            .profiles
            .iter()
            .map(|p| (p.id.clone(), self.folder_of(p)))
            .collect();
        self.check_unshared(&listed, Some(&profile.id), &target)?;
        Ok(target)
    }

    /// Opens a listed profile. Only the default one gets the example studies.
    pub fn open(&self, id: &str, now: i64) -> Result<Db> {
        let (profile, folder) = self.locate(id)?;
        self.open_in(&profile, &folder, now)
    }

    fn open_in(&self, profile: &Profile, folder: &Path, now: i64) -> Result<Db> {
        let file = profile_folder::db_path(folder);
        if !file.is_file() {
            // Only the default profile, in its own place, is ever made from nothing. Opening a
            // missing file elsewhere would create an empty one and hide the loss.
            if !(profile.id == DEFAULT_ID && profile.folder.is_none()) {
                return Err(Error::Rejected(
                    "the file of this profile is missing".into(),
                ));
            }
            if profile_folder::read_manifest(folder)?.is_none() {
                profile_folder::create_layout(
                    folder,
                    &Manifest {
                        version: profile_folder::VERSION,
                        id: profile.id.clone(),
                        name: profile.name.clone(),
                    },
                )?;
            }
        }
        let mut db = Db::open(&file)?;
        if profile.id == DEFAULT_ID {
            db.seed_if_empty(now)?;
        }
        self.app()?
            .immediate(|tx| app_db::mark_opened(tx, &profile.id, now))?;
        Ok(db)
    }

    /// Opens a profile and takes ownership of its folder, so no other copy of the app writes to it.
    fn open_owned(&self, id: &str, now: i64) -> Result<(Db, fs::File)> {
        let (profile, folder) = self.locate(id)?;
        let in_place = profile.id == DEFAULT_ID && profile.folder.is_none();
        if !folder.is_dir() && !in_place {
            return Err(Error::Rejected(
                "the file of this profile is missing".into(),
            ));
        }
        let owner = profile_folder::lock(&folder)?.ok_or_else(|| {
            Error::Rejected("this profile is open in another copy of the app".into())
        })?;
        // Again under the lock: a newer version may have written it since it was found.
        profile_folder::refuse_newer(&folder)?;
        let db = self.open_in(&profile, &folder, now)?;
        Ok((db, owner))
    }

    /// Adds an empty profile and returns it. It does not become current.
    pub fn create(&self, name: &str) -> Result<Profile> {
        let name = valid_name(name)?;
        let mut app = self.app()?;
        let id = loop {
            let id = format!("{:016x}", rand::random::<u64>());
            if !self.root.join(&id).exists() {
                break id;
            }
        };
        let folder = self.root.join(&id);
        let stored = app.immediate(|tx| {
            check_free(&app_db::list(tx)?, &name, None)?;
            profile_folder::create_layout(
                &folder,
                &Manifest {
                    version: profile_folder::VERSION,
                    id: id.clone(),
                    name: name.clone(),
                },
            )?;
            Db::open(&profile_folder::db_path(&folder))?;
            app_db::insert_new(
                tx,
                &Row {
                    id: id.clone(),
                    name: name.clone(),
                    folder: None,
                    created_at: unix_now(),
                    last_opened_at: None,
                },
            )
        });
        if let Err(error) = stored {
            // The folder was made just now, under an id nobody had, and holds nothing.
            let _ = fs::remove_dir_all(&folder);
            return Err(error);
        }
        Ok(Profile {
            location: folder.to_string_lossy().into_owned(),
            id,
            name,
            folder: None,
        })
    }

    /// Makes a profile in the app's own place, fills it, and only then lists it, so a profile that is
    /// listed is always complete. `fill` gets the new database while nothing else can see it. If it
    /// fails, the folder made here, which was never listed, is removed. A listed profile is never
    /// deleted. A taken name gets ` (2)`, ` (3)`... in the same transaction that lists the profile, so
    /// two imports of one name never clash. It does not become current.
    pub fn create_filled(
        &self,
        name: &str,
        fill: impl FnOnce(&mut Db) -> Result<()>,
    ) -> Result<Profile> {
        let base = valid_name(name)?;
        // Opening the app database the first time lists folders in the data root that nobody knew;
        // that has to be over before this one exists, or it would be adopted half filled.
        drop(self.app()?);
        let id = loop {
            let id = format!("{:016x}", rand::random::<u64>());
            if !self.root.join(&id).exists() {
                break id;
            }
        };
        let folder = self.root.join(&id);
        // Filled under a name that is not an id, so a crash half way leaves nothing that a later
        // scan for unlisted profiles would take for one; it is renamed just before it is listed.
        let staging = self.root.join(format!(".importing-{id}"));
        let made = self.fill_then_list(&base, &id, &staging, &folder, fill);
        match made {
            Ok(name) => Ok(Profile {
                location: folder.to_string_lossy().into_owned(),
                id,
                name,
                folder: None,
            }),
            Err(error) => {
                // Both were made just now, under an id nobody had, and were never listed.
                let _ = fs::remove_dir_all(&staging);
                let _ = fs::remove_dir_all(&folder);
                Err(error)
            }
        }
    }

    fn fill_then_list(
        &self,
        base: &str,
        id: &str,
        staging: &Path,
        folder: &Path,
        fill: impl FnOnce(&mut Db) -> Result<()>,
    ) -> Result<String> {
        profile_folder::create_layout(
            staging,
            &Manifest {
                version: profile_folder::VERSION,
                id: id.to_string(),
                name: base.to_string(),
            },
        )?;
        {
            // Closed before the profile is listed, so nothing holds its files open.
            let mut db = Db::open(&profile_folder::db_path(staging))?;
            fill(&mut db)?;
        }
        self.list_staged(base, id, staging, folder, Agents::ReadOnly, || Ok(()))
    }

    /// Lists a folder that is ready: inside one transaction on the app database it takes a free
    /// name, runs `ready` (which lets go of anything held in the folder and checks it), renames
    /// `staging` to `folder` and adds the row with the agents' switches asked for. Nothing may
    /// hold a file of `staging` open after `ready`.
    pub(crate) fn list_staged(
        &self,
        base: &str,
        id: &str,
        staging: &Path,
        folder: &Path,
        agents: Agents,
        ready: impl FnOnce() -> Result<()>,
    ) -> Result<String> {
        let mut app = self.app()?;
        app.immediate(|tx| {
            ready()?;
            let rows = app_db::list(tx)?;
            let name = free_name(&rows, base)?;
            if name != base {
                profile_folder::write_manifest(
                    staging,
                    &Manifest {
                        version: profile_folder::VERSION,
                        id: id.to_string(),
                        name: name.clone(),
                    },
                )?;
            }
            fs::rename(staging, folder)?;
            app_db::insert_new(
                tx,
                &Row {
                    id: id.to_string(),
                    name: name.clone(),
                    folder: None,
                    created_at: unix_now(),
                    last_opened_at: None,
                },
            )?;
            if agents == Agents::Neither {
                app_db::set_agents_access(tx, id, Some(false), Some(false))?;
            }
            Ok(name)
        })
    }

    /// Adds an empty profile that lives in a folder the user chose. The folder must not hold a
    /// profile already; anything else in it is left alone.
    pub fn create_in(&self, name: &str, folder: &Path) -> Result<Profile> {
        let name = valid_name(name)?;
        let target = crate::folders::validate_folder(folder)?;
        let mut app = self.app()?;
        let id = self.fresh_id(&app.list()?);
        let own = target.to_string_lossy().into_owned();
        let files_existed = target.join(profile_folder::FILES_DIR).exists();
        // Set once this call starts writing into the folder, so a refusal before that, or another copy of
        // the app that got there first, never has its files removed by our cleanup.
        let started = std::cell::Cell::new(false);
        let stored = app.immediate(|tx| {
            let rows = app_db::list(tx)?;
            check_free(&rows, &name, None)?;
            self.check_unshared(&self.folders_of(&rows), None, &target)?;
            if profile_folder::holds_profile(&target) {
                return Err(Error::Rejected(
                    "that folder already holds a profile".into(),
                ));
            }
            started.set(true);
            profile_folder::create_layout(
                &target,
                &Manifest {
                    version: profile_folder::VERSION,
                    id: id.clone(),
                    name: name.clone(),
                },
            )?;
            Db::open(&profile_folder::db_path(&target))?;
            app_db::insert_new(
                tx,
                &Row {
                    id: id.clone(),
                    name: name.clone(),
                    folder: Some(own.clone()),
                    created_at: unix_now(),
                    last_opened_at: None,
                },
            )
        });
        if let Err(error) = stored {
            if started.get() {
                // Only what was made just now, in a folder that held no profile. Anything else stays.
                for file in [
                    profile_folder::DB_FILE,
                    "profile.db-wal",
                    "profile.db-shm",
                    profile_folder::MANIFEST_FILE,
                ] {
                    let _ = fs::remove_file(target.join(file));
                }
                if !files_existed {
                    let _ = fs::remove_dir(target.join(profile_folder::FILES_DIR));
                }
            }
            return Err(error);
        }
        Ok(Profile {
            id,
            name,
            folder: Some(own.clone()),
            location: own,
        })
    }

    /// Adds a folder that already holds a profile, which is checked first. Its name comes from its
    /// manifest. An id that is not usable or is taken by another listed profile (a copy made by
    /// hand) gets a new one, written into the manifest after the profile is listed, so the two never
    /// share an identity. A profile that was kept in the app's own place and then removed from the
    /// list is listed there again.
    pub fn add_folder(&self, folder: &Path) -> Result<Profile> {
        let target = crate::folders::validate_folder(folder)?;
        let found = profile_folder::check_foreign(&target)?;
        let mut app = self.app()?;
        let own = target.to_string_lossy().into_owned();
        let root = fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
        let own_place = target.parent() == Some(root.as_path())
            && target.file_name().and_then(|n| n.to_str()) == Some(found.id.as_str())
            && is_id(&found.id);
        let (added, rewrite) = app.immediate(|tx| {
            let rows = app_db::list(tx)?;
            let mut manifest = found.clone();
            let mut rewrite = false;
            if own_place && !rows.iter().any(|r| r.id == found.id) {
                // Its own place in the data root, kept as it was: the folder is not a choice.
            } else {
                self.check_unshared(&self.folders_of(&rows), None, &target)?;
                if !is_id(&manifest.id) || rows.iter().any(|r| r.id == manifest.id) {
                    manifest.id = self.fresh_id(&rows);
                    rewrite = true;
                }
            }
            let name = valid_name(&manifest.name)
                .ok()
                .filter(|n| check_free(&rows, n, None).is_ok())
                .unwrap_or_else(|| {
                    (1..)
                        .map(|n| format!("Recovered profile {n}"))
                        .find(|n| check_free(&rows, n, None).is_ok())
                        .expect("the range does not end")
                });
            let kept = own_place && !rewrite;
            let folder = (!kept).then(|| own.clone());
            app_db::insert_new(
                tx,
                &Row {
                    id: manifest.id.clone(),
                    name: name.clone(),
                    folder: folder.clone(),
                    created_at: unix_now(),
                    last_opened_at: None,
                },
            )?;
            Ok((
                Profile {
                    id: manifest.id.clone(),
                    name,
                    folder,
                    location: own.clone(),
                },
                rewrite.then_some(manifest),
            ))
        })?;
        // Only now that the profile is listed, and only for the new id.
        if let Some(manifest) = rewrite {
            let _ = profile_folder::write_manifest(&target, &manifest);
        }
        Ok(added)
    }

    /// An id nobody has, as a profile id and as a folder name in the data root.
    fn fresh_id(&self, rows: &[Row]) -> String {
        loop {
            let id = format!("{:016x}", rand::random::<u64>());
            if !rows.iter().any(|r| r.id == id) && !self.root.join(&id).exists() {
                return id;
            }
        }
    }

    pub fn agents_access(&self, id: &str) -> Result<app_db::Access> {
        self.app()?.agents_access(id)
    }

    pub fn set_agents_access(
        &self,
        id: &str,
        read: Option<bool>,
        write: Option<bool>,
    ) -> Result<app_db::Access> {
        self.app()?
            .immediate(|tx| app_db::set_agents_access(tx, id, read, write))
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        let name = valid_name(name)?;
        let mut app = self.app()?;
        let folder = app.immediate(|tx| {
            let rows = app_db::list(tx)?;
            let row = rows
                .iter()
                .find(|r| r.id == id)
                .ok_or_else(|| Error::Rejected("this profile does not exist".into()))?;
            check_free(&rows, &name, Some(id))?;
            app_db::rename(tx, id, &name)?;
            Ok(row
                .folder
                .clone()
                .map_or_else(|| self.root.join(id), PathBuf::from))
        })?;
        // The manifest repeats the name, for a folder that is moved or exported. Best effort.
        if let Ok(Some(mut manifest)) = profile_folder::read_manifest(&folder) {
            manifest.name = name;
            let _ = profile_folder::write_manifest(&folder, &manifest);
        }
        Ok(())
    }

    /// The profile that opens at start.
    pub fn set_default(&self, id: &str) -> Result<()> {
        self.app()?.immediate(|tx| {
            if !app_db::list(tx)?.iter().any(|r| r.id == id) {
                return Err(Error::Rejected("this profile does not exist".into()));
            }
            app_db::set_meta(tx, "default", id)
        })
    }

    /// Takes a profile off the list. Its files are never touched. The last profile stays, and if the
    /// removed one was the default, the default profile (or the first) becomes it.
    pub fn forget(&self, id: &str) -> Result<()> {
        self.app()?.immediate(|tx| {
            let rows = app_db::list(tx)?;
            if !rows.iter().any(|r| r.id == id) {
                return Err(Error::Rejected("this profile does not exist".into()));
            }
            if rows.len() <= 1 {
                return Err(Error::Rejected(
                    "the last profile cannot be removed from the list".into(),
                ));
            }
            // A restore that could not remove its mark: unlisted and marked, a sweep would
            // delete the folder.
            self.unmark_restored(id)?;
            app_db::delete(tx, id)?;
            if app_db::meta(tx, "default")?.as_deref() == Some(id) {
                let next = rows
                    .iter()
                    .find(|r| r.id != id && r.id == DEFAULT_ID)
                    .or_else(|| rows.iter().find(|r| r.id != id))
                    .map(|r| r.id.clone())
                    .unwrap_or_else(|| DEFAULT_ID.into());
                app_db::set_meta(tx, "default", &next)?;
            }
            Ok(())
        })
    }

    /// Where a profile's old database was, before it was migrated.
    fn legacy_path(&self, id: &str) -> PathBuf {
        if id == DEFAULT_ID {
            self.main.clone()
        } else {
            self.beside(&format!(".profile-{id}.db"))
        }
    }

    fn legacy_registry_path(&self) -> PathBuf {
        self.beside(".profiles.json")
    }

    fn beside(&self, suffix: &str) -> PathBuf {
        self.main.with_file_name(format!("{}{suffix}", self.name))
    }

    /// The old registry as it should be, even if its file is missing or damaged. Reading never writes.
    fn legacy_load(&self) -> Result<Registry> {
        let stored = self.read()?.unwrap_or_else(|| Registry {
            version: VERSION,
            default: DEFAULT_ID.into(),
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
                    folder: None,
                    location: String::new(),
                },
            );
        }
        // A database the registry does not list is still someone's data.
        for id in self.files()? {
            if ids.insert(id.clone()) {
                entries.push(Profile {
                    id,
                    name: String::new(),
                    folder: None,
                    location: String::new(),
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

        let current = if ids.contains(&stored.default) {
            stored.default
        } else {
            DEFAULT_ID.into()
        };
        Ok(Registry {
            version: VERSION,
            default: current,
            profiles: entries,
        })
    }

    /// `None` when there is no registry or it cannot be understood.
    fn read(&self) -> Result<Option<Registry>> {
        let bytes = match fs::read(self.legacy_registry_path()) {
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

    /// Ids of the profile databases present, in a stable order.
    fn files(&self) -> Result<Vec<String>> {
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
}

/// Figures for each of [`Session::files`]. Reading them changes no data.
pub fn stats(files: Vec<(String, PathBuf)>) -> Vec<ProfileStats> {
    files
        .into_iter()
        .map(|(id, path)| ProfileStats {
            figures: figures(&path).ok().flatten(),
            available: path.is_file(),
            newer: path.parent().is_some_and(profile_folder::holds_newer),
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
    count(&mut conn)
}

/// The figures of an open database, which is only read.
pub(crate) fn count(conn: &mut Connection) -> Result<Option<Figures>> {
    // One transaction, so the figures agree with each other.
    let tx = conn.transaction()?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    // An older schema is read as it is: opening the profile is what migrates it.
    if !(OLDEST_SCHEMA_VERSION..=SCHEMA_VERSION).contains(&version) {
        return Ok(None);
    }
    // A file that was not opened since the trash existed has no such column, and no trash.
    let live = |table: &str| -> Result<&'static str> {
        let has: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1) WHERE name = 'trash_id' COLLATE NOCASE)",
            [table],
            |r| r.get(0),
        )?;
        Ok(if has { " WHERE trash_id IS NULL" } else { "" })
    };
    let topics = format!("SELECT count(*) FROM topics{}", live("topics")?);
    let items = format!(
        "SELECT kind, count(*) FROM items{} GROUP BY kind",
        live("items")?
    );
    let mut figures = Figures {
        topics: tx.query_row(&topics, [], |r| r.get(0))?,
        ..Figures::default()
    };
    let mut kinds = tx.prepare(&items)?;
    for row in kinds.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
        let (kind, count) = row?;
        match kind.as_str() {
            "note" => figures.notes = count,
            "card" => figures.cards = count,
            "multiple_choice" => figures.questions = count,
            "challenge" => figures.challenges = count,
            "code" => figures.code = count,
            "drawing" => figures.drawings = count,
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
    // A damaged or made-up time would break the screen that shows it.
    figures.last_studied = answered.max(examined).and_then(shown_time);
    Ok(Some(figures))
}

/// A Unix time the interface can show, or `None`.
pub(crate) fn shown_time(at: i64) -> Option<i64> {
    (0..=8_000_000_000).contains(&at).then_some(at)
}

fn is_generated(id: &str) -> bool {
    id.len() == ID_LENGTH && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Ids become file names, so even those from the registry are checked.
fn is_id(id: &str) -> bool {
    id == DEFAULT_ID || is_generated(id)
}

/// Lists a profile found again after the list of profiles was lost. What the user had switched off
/// went with it, so AI agents can neither read nor write until allowed again.
fn insert_found(conn: &Connection, row: &Row) -> Result<()> {
    app_db::insert(conn, row)?;
    app_db::set_agents_access(conn, &row.id, Some(false), Some(false))?;
    Ok(())
}

/// The rules for topic names, on one line and shorter.
pub fn valid_name(name: &str) -> Result<String> {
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

/// The name itself if it is free, else the first of `name (2)`, `name (3)`... that is, cutting the
/// name so the whole stays within `MAX_NAME` characters.
fn free_name(rows: &[Row], name: &str) -> Result<String> {
    if check_free(rows, name, None).is_ok() {
        return Ok(name.to_string());
    }
    for n in 2..1000 {
        let suffix = format!(" ({n})");
        let room = MAX_NAME - suffix.chars().count();
        let cut: String = name.chars().take(room).collect();
        let candidate = format!("{}{suffix}", cut.trim_end());
        if check_free(rows, &candidate, None).is_ok() {
            return Ok(candidate);
        }
    }
    Err(Error::Rejected(
        "there are too many profiles with this name".into(),
    ))
}

/// Profile names are unique, ignoring case.
fn check_free(rows: &[Row], name: &str, except: Option<&str>) -> Result<()> {
    let fold = name.to_lowercase();
    if rows
        .iter()
        .any(|p| Some(p.id.as_str()) != except && p.name.to_lowercase() == fold)
    {
        return Err(Error::Rejected(format!(
            "a profile named \"{name}\" already exists"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod older_schema {
    use super::*;

    #[test]
    fn a_profile_still_at_schema_1_is_read_as_it_is_and_not_migrated() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("atlas-older-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE topics (id INTEGER PRIMARY KEY, parent_id INTEGER, name TEXT, name_fold TEXT);
             CREATE TABLE items (id INTEGER PRIMARY KEY, topic_id INTEGER, kind TEXT, key TEXT,
               content TEXT, revision INTEGER);
             CREATE TABLE review_log (id INTEGER PRIMARY KEY, at INTEGER);
             CREATE TABLE exams (id INTEGER PRIMARY KEY, finished_at INTEGER);
             INSERT INTO topics (id, name, name_fold) VALUES (1, 'Rust', 'rust');
             INSERT INTO items (topic_id, kind, content, revision) VALUES (1, 'note', '{}', 1);
             PRAGMA user_version = 1;",
        )
        .unwrap();
        drop(conn);

        let found = figures(&path).unwrap().expect("schema 1 is listed");
        assert_eq!((found.topics, found.notes), (1, 1));
        // Reading never migrates: still version 1, and no snapshot was made.
        let conn = Connection::open(&path).unwrap();
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, 1);
        assert!(!dir.join("backups").exists());
        // Windows cannot remove an open file.
        drop(conn);
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod resolve_profile {
    use super::*;

    fn store(label: &str) -> (Profiles, PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("atlas-resolve-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        (Profiles::new(dir.join("dev.db")).unwrap(), dir)
    }

    #[test]
    fn a_missing_or_unprepared_app_database_is_refused_and_not_created() {
        let (store, dir) = store("missing");
        assert!(store.resolve_shared(None).is_err());
        assert!(!store.app_path.exists());
        // An app database the app has not finished setting up.
        drop(AppDb::open(&store.app_path).unwrap());
        let error = store.resolve_shared(None).unwrap_err().to_string();
        assert!(
            error.contains("Open Atlas Learn once") || error.contains("open Atlas Learn once"),
            "{error}"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn it_finds_the_default_and_other_profiles_without_writing() {
        let (store, dir) = store("find");
        let session = Session::start(Profiles::new(dir.join("dev.db")).unwrap(), 100).unwrap();
        let other = session.create("Other").unwrap();
        drop(session);
        let before = fs::read(&store.app_path).unwrap();

        let default = store.resolve_shared(None).unwrap();
        assert_eq!(default.id, DEFAULT_ID);
        assert!(default.db.is_file());
        let found = store.resolve_shared(Some(&other)).unwrap();
        assert_eq!(found.name, "Other");
        assert!(store.resolve_shared(Some("0000000000000000")).is_err());
        assert_eq!(fs::read(&store.app_path).unwrap(), before);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_database_is_not_served() {
        let (store, dir) = store("link");
        let session = Session::start(Profiles::new(dir.join("dev.db")).unwrap(), 100).unwrap();
        let other = session.create("Other").unwrap();
        drop(session);
        let db = profile_folder::db_path(&store.root.join(&other));
        let real = dir.join("elsewhere.db");
        fs::rename(&db, &real).unwrap();
        std::os::unix::fs::symlink(&real, &db).unwrap();
        assert!(store.resolve_shared(Some(&other)).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_unsafe_stored_folder_or_a_foreign_manifest_is_refused() {
        let (store, dir) = store("unsafe");
        let session = Session::start(Profiles::new(dir.join("dev.db")).unwrap(), 100).unwrap();
        let other = session.create("Other").unwrap();
        drop(session);
        let conn = Connection::open(&store.app_path).unwrap();
        conn.execute(
            "UPDATE profile SET folder = 'relative/path' WHERE id = ?1",
            [&other],
        )
        .unwrap();
        drop(conn);
        assert!(store.resolve_shared(Some(&other)).is_err());

        let conn = Connection::open(&store.app_path).unwrap();
        conn.execute("UPDATE profile SET folder = NULL WHERE id = ?1", [&other])
            .unwrap();
        drop(conn);
        let folder = store.root.join(&other);
        fs::write(
            folder.join(profile_folder::MANIFEST_FILE),
            r#"{"version":1,"id":"default","name":"x"}"#,
        )
        .unwrap();
        let error = store.resolve_shared(Some(&other)).unwrap_err().to_string();
        assert!(error.contains("another profile"), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }
}
