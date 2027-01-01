//! SQLite storage: topics, items, revisions and import.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::format::{self, Item};
use crate::highlights;
use crate::import_check::{self, Action, Clash, Level, Lost, Trace};
use crate::location::Channel;
use crate::{Error, Result};

/// The first schema that is released. 1 to 3 were written only by development builds, and nothing
/// migrates them.
pub(crate) const SCHEMA_VERSION: i64 = 4;
/// Written to `PRAGMA application_id` in the old database of a profile that has been moved, while
/// the write lock is held, so a program still connected to it (the MCP server) sees the change
/// and stops writing there. The app ignores it, so the kept old copy still opens.
pub(crate) const MOVED_MARK: i64 = 0x4d4f_5645;
/// The oldest schema this build reads, and the oldest it will list or add as a profile. A database
/// below it is a development build's. A later schema migrates from here.
pub(crate) const OLDEST_SCHEMA_VERSION: i64 = SCHEMA_VERSION;

/// Whether the database was written by a development build, before the first release.
pub(crate) fn is_development(version: i64) -> bool {
    (1..OLDEST_SCHEMA_VERSION).contains(&version)
}

/// The refusal of anything a development build made. Nothing of it is changed or deleted.
pub(crate) fn development_build() -> Error {
    Error::Rejected(
        "this profile was made by a development version from before the first release, so it cannot be opened; its files were left as they are".into(),
    )
}

/// Refuses a database this build cannot use. Called before anything writes to it, the change of
/// journal mode included, and leaves its log beside it on close.
fn refuse_version(conn: &Connection, version: i64) -> Result<()> {
    if version == 0 || version == SCHEMA_VERSION {
        return Ok(());
    }
    leave_untouched(conn)?;
    Err(if version > SCHEMA_VERSION {
        Error::Rejected("this profile was written by a newer version of the app".into())
    } else if is_development(version) {
        development_build()
    } else {
        Error::Rejected(format!(
            "the database has schema version {version}, which this app cannot open"
        ))
    })
}

/// A database file with nothing in it. SQLite deletes the logs beside such a file as soon as it
/// reads it, even to refuse it, so it is asked about before any connection is made.
pub(crate) fn is_emptied(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == 0)
}

/// Whether there is something in the file SQLite keeps beside a database under this suffix.
fn holds_log(path: &Path, suffix: &str) -> bool {
    let mut log = path.as_os_str().to_owned();
    log.push(suffix);
    std::fs::metadata(log).is_ok_and(|m| m.len() > 0)
}

/// The version of a database whose last change was cut off and whose header already says it is
/// not one this build reads (below `oldest` but set, or above `current`), asked without opening
/// it: opening would roll the change back, which writes the file. Only with a journal, since
/// otherwise the header can be older than what a write-ahead log holds.
pub(crate) fn refuse_cut_off(path: &Path, oldest: i64, current: i64) -> Option<i64> {
    if !holds_log(path, "-journal") {
        return None;
    }
    let version = crate::profile_folder::header_version(path)?;
    (version > current || (1..oldest).contains(&version)).then_some(version)
}

pub(crate) const SCHEMA: &str = "
CREATE TABLE topics (
  id INTEGER PRIMARY KEY,
  parent_id INTEGER REFERENCES topics(id),
  name TEXT NOT NULL,
  name_fold TEXT NOT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  trash_id INTEGER
);
CREATE UNIQUE INDEX topics_sibling ON topics (ifnull(parent_id, 0), name_fold) WHERE trash_id IS NULL;
CREATE TABLE import_batches (
  id INTEGER PRIMARY KEY,
  source TEXT NOT NULL,
  format_version INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE items (
  id INTEGER PRIMARY KEY,
  topic_id INTEGER NOT NULL REFERENCES topics(id),
  kind TEXT NOT NULL,
  key TEXT,
  content TEXT NOT NULL,
  revision INTEGER NOT NULL,
  trash_id INTEGER
);
CREATE UNIQUE INDEX items_key ON items (topic_id, key) WHERE key IS NOT NULL AND trash_id IS NULL;
CREATE TABLE item_revisions (
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  content TEXT NOT NULL,
  batch_id INTEGER NOT NULL REFERENCES import_batches(id),
  PRIMARY KEY (item_id, revision)
);
CREATE TABLE schedule (
  item_id INTEGER PRIMARY KEY REFERENCES items(id),
  stability REAL NOT NULL,
  difficulty REAL NOT NULL,
  stability_fast REAL NOT NULL,
  last_review INTEGER NOT NULL,
  due INTEGER NOT NULL,
  introduced_at INTEGER
);
CREATE TABLE review_log (
  id INTEGER PRIMARY KEY,
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  at INTEGER NOT NULL,
  rating INTEGER NOT NULL,
  response_ms INTEGER,
  chosen_option INTEGER,
  source TEXT NOT NULL
);
CREATE INDEX review_log_item ON review_log (item_id);
CREATE INDEX items_topic ON items (topic_id);
CREATE INDEX items_trash ON items (trash_id) WHERE trash_id IS NOT NULL;
CREATE INDEX topics_parent ON topics (parent_id);
CREATE TABLE exams (
  id INTEGER PRIMARY KEY,
  started_at INTEGER NOT NULL,
  finished_at INTEGER,
  correct INTEGER,
  requested INTEGER,
  include_learned INTEGER,
  total INTEGER
);
CREATE TABLE exam_questions (
  exam_id INTEGER NOT NULL REFERENCES exams(id),
  position INTEGER NOT NULL,
  item_id INTEGER NOT NULL REFERENCES items(id),
  revision INTEGER NOT NULL,
  option_order TEXT NOT NULL,
  chosen INTEGER,
  PRIMARY KEY (exam_id, position)
);
CREATE INDEX exam_questions_item ON exam_questions (item_id);
CREATE TABLE exam_topics (
  exam_id INTEGER NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
  topic_id INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
  PRIMARY KEY (exam_id, topic_id)
);
CREATE INDEX exam_topics_topic ON exam_topics (topic_id);
CREATE TABLE learned (
  item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
  at INTEGER NOT NULL
);
CREATE TABLE highlight_notes (
  item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  hid TEXT NOT NULL CHECK (length(hid) BETWEEN 4 AND 16),
  note TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT '' CHECK (status IN ('', 'study', 'known')),
  card_key TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (item_id, hid)
);
CREATE TABLE video_transcripts (
  item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
  video_id TEXT NOT NULL CHECK (length(video_id) = 11),
  title TEXT NOT NULL DEFAULT '',
  lang TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL CHECK (source IN ('fetched', 'pasted')),
  transcript TEXT NOT NULL DEFAULT '[]',
  PRIMARY KEY (item_id, video_id)
);
CREATE TABLE item_ids (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  last INTEGER NOT NULL
);
CREATE TABLE trash (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at INTEGER NOT NULL,
  topic_id INTEGER,
  purged INTEGER NOT NULL DEFAULT 0
);
";

/// Snapshots kept per database, the new one included; older ones are removed after it is made.
const KEEP_SNAPSHOTS: usize = 3;

/// For a database that is about to be refused: closing the connection then leaves its
/// log beside it instead of moving it into the file.
pub(crate) fn leave_untouched(conn: &Connection) -> Result<()> {
    conn.set_db_config(
        rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
        true,
    )?;
    Ok(())
}

/// The time in the name of a snapshot of the database called `stem`, or `None` for any other file.
/// Names are `<stem>-v<schema version>-<time, 20 digits>.db`.
fn snapshot_time(name: &str, stem: &str) -> Option<u128> {
    let rest = name
        .strip_prefix(stem)?
        .strip_prefix("-v")?
        .strip_suffix(".db")?;
    let (version, time) = rest.split_once('-')?;
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(version) || time.len() != 20 || !digits(time) {
        return None;
    }
    time.parse().ok()
}

/// Copies the open database to `backups/` beside its file, so a migration can be undone by hand.
///
/// The copy is a consistent `VACUUM INTO` of what the connection sees (so it must be made outside
/// a transaction). An existing file is never overwritten, and a copy that fails is removed, so
/// every file kept is whole. Afterwards only the newest [`KEEP_SNAPSHOTS`] of this database are
/// kept, and the one just made always is. Fails, and so must stop the migration, if the copy
/// cannot be made.
///
/// Only tests call it until the first migration after a release, which must.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn snapshot(conn: &Connection, path: &Path, version: i64, now: i64) -> Result<PathBuf> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| Error::Rejected("the database file has no usable name".into()))?;
    let dir = path.parent().unwrap_or(Path::new(".")).join("backups");
    std::fs::create_dir_all(&dir)?;
    // A link here could send a copy of the user's data somewhere else, and pruning into it.
    if !std::fs::symlink_metadata(&dir)?.file_type().is_dir() {
        return Err(Error::Rejected("the backups folder is not a folder".into()));
    }
    // Zero-padded, so names sort by time.
    let name = format!("{stem}-v{version}-{now:020}.db");
    let target = dir.join(&name);
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(Error::Rejected("this backup already exists".into()));
    }
    let target_text = target
        .to_str()
        .ok_or_else(|| Error::Rejected("the backup path is not valid text".into()))?;
    if let Err(e) = conn.execute("VACUUM INTO ?1", params![target_text]) {
        // SQLite leaves what it wrote (a full disk, for one). It did not exist before this call.
        let _ = std::fs::remove_file(&target);
        return Err(e.into());
    }

    // Best effort: failing to tidy old copies must not stop a migration that has its snapshot.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut others: Vec<(u128, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| {
                let file = e.file_name().into_string().ok()?;
                if file == name {
                    return None;
                }
                Some((snapshot_time(&file, stem)?, e.path()))
            })
            .collect();
        others.sort();
        let extra = others.len().saturating_sub(KEEP_SNAPSHOTS - 1);
        for (_, old) in others.into_iter().take(extra) {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(target)
}

#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct ImportOptions {
    pub create_topics: bool,
    pub update_existing: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Added items whose content already existed in the topic.
    pub duplicates: usize,
    /// The topic the items went into.
    pub topic_id: i64,
}

/// Where the database lives. Every program must use this, so they agree: `channel` says which
/// kind of build is asking (see `location`). `ATLAS_LEARN_DB` overrides it.
/// This is the default profile; the others are kept beside it (see `profiles`).
pub fn default_path(channel: Channel) -> Option<PathBuf> {
    match std::env::var_os("ATLAS_LEARN_DB") {
        Some(path) => Some(path.into()),
        None => Some(channel.data_folder()?.join("atlas.db")),
    }
}

pub struct Db {
    pub(crate) conn: Connection,
    /// Opened by a program beside the app: it refuses a profile marked as moved. The app itself
    /// may open a marked file, for instance a kept copy that the user added back by hand.
    pub(crate) shared: bool,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_file(path, true)
    }

    /// Opens a database that was set up before: an empty one is not set up again, which would
    /// pass a lost profile off as a new one.
    pub(crate) fn open_existing(path: &Path) -> Result<Self> {
        Self::open_file(path, false)
    }

    fn open_file(path: &Path, may_create: bool) -> Result<Self> {
        if let Some(version) = refuse_cut_off(path, OLDEST_SCHEMA_VERSION, SCHEMA_VERSION) {
            return Err(if version > SCHEMA_VERSION {
                crate::profile_folder::newer()
            } else {
                development_build()
            });
        }
        // An interrupted first start leaves an empty file with no write-ahead log.
        if is_emptied(path) && (!may_create || holds_log(path, "-wal")) {
            return Err(crate::schema_check::unexpected());
        }
        Self::init(Connection::open(path)?, may_create)
    }

    /// Opens a database that already exists, for a program that runs beside the app (the MCP
    /// server). It never creates the file and never seeds: a schema other than
    /// this build's is refused, with what to do about it. The file may have come from elsewhere, so
    /// its layout is checked on every open (see `schema_check`) and its schema is not trusted to
    /// run functions.
    pub fn open_shared(path: &Path) -> Result<Self> {
        use rusqlite::OpenFlags;
        if let Some(version) = refuse_cut_off(path, OLDEST_SCHEMA_VERSION, SCHEMA_VERSION) {
            return Err(if version > SCHEMA_VERSION {
                crate::profile_folder::newer()
            } else {
                development_build()
            });
        }
        let not_set_up = || {
            Error::Rejected("this profile is not set up yet; open it once in Atlas Learn".into())
        };
        if is_emptied(path) {
            // The app refuses such a file too, so opening it there is no way out.
            return Err(Error::Rejected(
                "this profile's database file is empty; in Atlas Learn, restore a backup of this profile".into(),
            ));
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "trusted_schema", false)?;
        conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let mark: i64 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if version <= SCHEMA_VERSION && mark == MOVED_MARK {
            leave_untouched(&conn)?;
            return Err(Error::Rejected(
                "this profile was moved to another folder; start this program again".into(),
            ));
        }
        if version > SCHEMA_VERSION {
            leave_untouched(&conn)?;
            return Err(Error::Rejected(format!(
                "this profile was written by a newer version of the app (schema version {version}); update this program to match the app"
            )));
        }
        refuse_version(&conn, version)?;
        if version != SCHEMA_VERSION {
            leave_untouched(&conn)?;
            return Err(not_set_up());
        }
        // Before any statement touches a table: a rule of the file's own would run with a write.
        if let Err(error) = crate::schema_check::check(&conn) {
            leave_untouched(&conn)?;
            return Err(error);
        }
        crate::trash::create_views(&conn)?;
        Ok(Self { conn, shared: true })
    }

    /// Reads the whole file to look for damage. It costs as much as the database is large, so a
    /// program that opens a profile many times asks once, when it starts.
    pub fn check_integrity(&self) -> Result<()> {
        let check: String = self
            .conn
            .pragma_query_value(None, "quick_check", |r| r.get(0))?;
        if check == "ok" {
            Ok(())
        } else {
            Err(Error::Rejected("the profile database is damaged".into()))
        }
    }

    /// A number that changes whenever another connection has committed a change to the database,
    /// and never for this connection's own changes. A caller that compares it with the last value
    /// it saw learns that something outside wrote, with no need to read any data.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "data_version", |r| r.get(0))?)
    }

    /// The schema version of the database, for a caller that must check it again inside a write.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, true)
    }

    fn init(conn: Connection, may_create: bool) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        // A profile folder can come from elsewhere. Its schema is never trusted to run functions, and
        // defensive mode blocks the ways a crafted file could damage itself or the process.
        conn.pragma_update(None, "trusted_schema", false)?;
        conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        // Before anything that writes, the change of journal mode included.
        let found: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        refuse_version(&conn, found)?;
        // Version 0 is a new file, or one whose setting up was cut off, and holds nothing. Asked
        // in one statement, so another program setting it up meanwhile is not read halfway.
        let (version, objects): (i64, i64) = conn.query_row(
            "SELECT user_version, (SELECT count(*) FROM sqlite_schema) FROM pragma_user_version",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if version == 0 && (objects > 0 || !may_create) {
            leave_untouched(&conn)?;
            return Err(crate::schema_check::unexpected());
        }
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version == 0 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
            ))?;
        } else {
            // Another program may have written it since it was found.
            refuse_version(&conn, version)?;
        }
        crate::trash::create_views(&conn)?;
        Ok(Self {
            conn,
            shared: false,
        })
    }

    /// Whether nothing was ever put in this database, so the examples may be. A library the user
    /// emptied is not: it has trashed topics, a removed id or an import behind it.
    pub fn is_empty(&self) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT NOT EXISTS (SELECT 1 FROM topics)
                AND NOT EXISTS (SELECT 1 FROM import_batches)
                AND ifnull((SELECT last FROM item_ids WHERE id = 1), 0) <= 0",
            [],
            |r| r.get(0),
        )?)
    }

    /// Validates and stores one payload. Nothing is stored if any part fails.
    pub fn import(
        &mut self,
        json: &str,
        source: &str,
        options: ImportOptions,
        now: i64,
    ) -> Result<ImportReport> {
        let payload = format::parse(json)?;
        self.import_payload(&payload, source, options, now)
    }

    /// Stores a payload that [`format::parse`] has already accepted. Nothing is stored if any part
    /// fails.
    pub fn import_payload(
        &mut self,
        payload: &format::Payload,
        source: &str,
        options: ImportOptions,
        now: i64,
    ) -> Result<ImportReport> {
        let shared = self.shared;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let applied = apply(&tx, shared, payload, source, options, now, None)?;
        if !applied.blocked.is_empty() {
            return Err(Error::ExistingKeys(applied.blocked));
        }
        tx.commit()?;
        Ok(applied.report)
    }
}

/// What [`apply`] wrote in its transaction. It must be rolled back when `blocked` has keys.
pub(crate) struct Applied {
    pub report: ImportReport,
    /// Keys with different content that `update_existing` did not allow to replace.
    pub blocked: Vec<String>,
}

/// The import itself, inside a transaction the caller commits or rolls back. With a `trace`, what
/// happens is noted there, and keys of another type are noted and skipped instead of refused at the
/// first one.
pub(crate) fn apply(
    tx: &Transaction,
    shared: bool,
    payload: &format::Payload,
    source: &str,
    options: ImportOptions,
    now: i64,
    mut trace: Option<&mut Trace>,
) -> Result<Applied> {
    // `edit` marks what the user wrote in the app, which code items run without being asked about.
    // No import may claim it, or imported code would pass for the user's own.
    if source == crate::notes::APP_EDIT {
        return Err(Error::Rejected(
            "an import cannot use the source of the user's own edits".into(),
        ));
    }
    // Another program may have updated the database or moved the profile since it was opened.
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let mark: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
    if version != SCHEMA_VERSION || (shared && mark == MOVED_MARK) {
        return Err(Error::Rejected(
            "the profile changed while it was open, so nothing was imported; try again".into(),
        ));
    }

    let mut parent: Option<i64> = None;
    let mut created = false;
    for name in &payload.topic {
        let fold = name.to_lowercase();
        let found: Option<(i64, String)> = tx
            .query_row(
                "SELECT id, name FROM live_topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0) AND name_fold = ?2",
                params![parent, fold],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some(trace) = trace.as_deref_mut() {
            trace.levels.push(match &found {
                Some((_, stored)) => Level {
                    name: import_check::cut(stored),
                    new: false,
                },
                None => Level {
                    name: import_check::cut(name),
                    new: true,
                },
            });
            trace
                .ids
                .push(found.as_ref().filter(|_| !created).map(|(id, _)| *id));
        }
        parent = Some(match found {
            Some((id, _)) => id,
            None if options.create_topics => {
                created = true;
                tx.execute(
                    "INSERT INTO topics (parent_id, name, name_fold, position)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        parent,
                        name,
                        fold,
                        crate::topics::next_position(tx, parent)?
                    ],
                )?;
                tx.last_insert_rowid()
            }
            None => {
                return Err(Error::MissingTopic {
                    path: payload.topic.join(" > "),
                    similar: similar_paths(tx, &payload.topic)?,
                });
            }
        });
    }
    let topic_id = parent.expect("validation guarantees a topic");

    tx.execute(
        "INSERT INTO import_batches (source, format_version, created_at) VALUES (?1, ?2, ?3)",
        params![source, payload.version, now],
    )?;
    let batch = tx.last_insert_rowid();

    let mut report = ImportReport {
        topic_id,
        ..Default::default()
    };
    let mut blocked = Vec::new();
    let mut contents = Contents::default();
    for item in &payload.items {
        let content = stored_content(item)?;
        let existing: Option<(i64, String, i64, String)> = match item.key() {
            Some(key) => tx
                .query_row(
                    "SELECT id, content, revision, kind FROM live_items WHERE topic_id = ?1 AND key = ?2",
                    params![topic_id, key],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?,
            None => None,
        };
        match existing {
            // A note the person highlighted is the same note: it stays as it is, highlights and all.
            Some((_, old, _, _)) if same_content(&old, &content)? => {
                report.unchanged += 1;
                if let Some(trace) = trace.as_deref_mut() {
                    trace.actions.push(Action::Keep);
                }
            }
            Some((id, _, _, kind)) if kind != item.kind() => match trace.as_deref_mut() {
                Some(trace) => {
                    trace.actions.push(Action::Clash { id });
                    trace.clash_count += 1;
                    if trace.clashes.len() < import_check::MAX_LISTED {
                        trace.clashes.push(Clash {
                            key: import_check::cut(item.key().unwrap_or_default()),
                            from: kind,
                            to: item.kind(),
                        });
                    }
                }
                None => {
                    return Err(Error::Rejected(format!(
                        "key \"{}\" belongs to a {kind} and cannot become a {}",
                        item.key().unwrap_or_default(),
                        item.kind()
                    )));
                }
            },
            Some(_) if !options.update_existing => {
                blocked.push(item.key().unwrap_or_default().to_string())
            }
            Some((id, old, revision, _)) => {
                let before = match trace.as_deref_mut() {
                    Some(trace) => {
                        trace.replacing(tx, id, revision, item, &old)?;
                        import_check::highlight_rows(tx, id)?
                    }
                    None => Lost::default(),
                };
                contents.replace(item.kind(), &old, &content)?;
                tx.execute(
                    "UPDATE items SET content = ?1, revision = ?2 WHERE id = ?3",
                    params![content, revision + 1, id],
                )?;
                add_revision(tx, id, revision + 1, &content, batch)?;
                crate::highlight_notes::prune(tx, id, &content)?;
                if let Some(trace) = trace.as_deref_mut() {
                    let after = import_check::highlight_rows(tx, id)?;
                    trace.lost.notes += before.notes - after.notes;
                    trace.lost.statuses += before.statuses - after.statuses;
                    trace.lost.cards += before.cards - after.cards;
                }
                report.updated += 1;
            }
            None => {
                // Drawings are compared in SQLite, so their scenes are never read into Rust.
                let repeated = if matches!(item, Item::Drawing { .. }) {
                    is_duplicate_drawing(tx, topic_id, item, &content)?
                } else {
                    contents.add(tx, topic_id, item.kind(), &content)?
                };
                if repeated {
                    report.duplicates += 1;
                }
                let id = crate::trash::next_item_id(tx)?;
                tx.execute(
                    "INSERT INTO items (id, topic_id, kind, key, content, revision)
                     VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                    params![id, topic_id, item.kind(), item.key(), content],
                )?;
                add_revision(tx, id, 1, &content, batch)?;
                report.added += 1;
                if let Some(trace) = trace.as_deref_mut() {
                    trace.actions.push(Action::Add);
                }
            }
        }
    }
    Ok(Applied { report, blocked })
}

/// The item kinds an AI agent may import. Anything else, including kinds added later, is refused.
/// A challenge is allowed because its starter code is code from someone else to the interface (its
/// batch is not `seed`), which asks the user to read it before it runs. Its tests are data.
pub const AGENT_KINDS: [&str; 4] = ["note", "card", "multiple_choice", "challenge"];

/// Refuses a payload with an item an agent may not import.
pub fn check_agent_kinds(payload: &format::Payload) -> Result<()> {
    let refused: Vec<String> = payload
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| !AGENT_KINDS.contains(&item.kind()))
        .map(|(i, item)| {
            format!(
                "items[{i}]: a {} cannot be imported by an agent; add it in the app",
                item.kind()
            )
        })
        .collect();
    if refused.is_empty() {
        Ok(())
    } else {
        Err(Error::Invalid(refused))
    }
}

/// What importing a payload would do, found without writing anything.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Preview {
    pub topic_exists: bool,
    pub would_add: usize,
    pub would_update: usize,
    pub would_leave_unchanged: usize,
    /// Why the import would fail, apart from the format.
    pub problems: Vec<String>,
}

impl Db {
    /// Reports what [`Db::import_payload`] would do with these options. It reads from one
    /// snapshot and never takes the write lock, so it cannot hold up the app.
    pub fn preview_import(
        &self,
        payload: &format::Payload,
        options: ImportOptions,
    ) -> Result<Preview> {
        let tx = self.conn.unchecked_transaction()?;
        let mut preview = Preview::default();
        let mut parent: Option<i64> = None;
        let mut found_all = true;
        for name in &payload.topic {
            let found: Option<i64> = tx
                .query_row(
                    "SELECT id FROM live_topics WHERE ifnull(parent_id, 0) = ifnull(?1, 0) AND name_fold = ?2",
                    params![parent, name.to_lowercase()],
                    |r| r.get(0),
                )
                .optional()?;
            match found {
                Some(id) => parent = Some(id),
                None => {
                    found_all = false;
                    break;
                }
            }
        }
        preview.topic_exists = found_all;
        if !found_all && !options.create_topics {
            preview.problems.push(format!(
                "the topic {} does not exist; create it in the app or set create_topics",
                payload.topic.join(" > ")
            ));
        }
        for (i, item) in payload.items.iter().enumerate() {
            let content = stored_content(item)?;
            let existing: Option<(String, String)> = match (item.key(), parent, found_all) {
                (Some(key), Some(topic_id), true) => tx
                    .query_row(
                        "SELECT content, kind FROM live_items WHERE topic_id = ?1 AND key = ?2",
                        params![topic_id, key],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?,
                _ => None,
            };
            match existing {
                Some((old, _)) if same_content(&old, &content)? => {
                    preview.would_leave_unchanged += 1
                }
                Some((_, kind)) if kind != item.kind() => preview.problems.push(format!(
                    "items[{i}]: key \"{}\" belongs to a {kind} and cannot become a {}",
                    item.key().unwrap_or_default(),
                    item.kind()
                )),
                Some(_) if !options.update_existing => preview.problems.push(format!(
                    "items[{i}]: key \"{}\" already exists with different content; set update_existing to replace it",
                    item.key().unwrap_or_default()
                )),
                Some(_) => preview.would_update += 1,
                None => preview.would_add += 1,
            }
        }
        tx.commit()?;
        Ok(preview)
    }
}

/// Whether stored content and new content are the same item. A note counts as the same when the
/// incoming one has no highlights of its own and its fields match the stored one once the stored
/// body goes through [`highlights::plain_text`]: importing the plain text of a note again keeps the
/// highlights the person made. An incoming note that carries highlights is a change (an agent can
/// fix or remove a highlight it wrote). Any other kind must match exactly.
pub(crate) fn same_content(old: &str, new: &str) -> Result<bool> {
    if old == new {
        return Ok(true);
    }
    let (Some(old), Some(new_plain)) = (without_highlights(old)?, without_highlights(new)?) else {
        return Ok(false);
    };
    // The incoming note has highlights of its own: it is not the plain text of the stored one.
    let incoming: serde_json::Value = serde_json::from_str(new)?;
    if incoming != new_plain {
        return Ok(false);
    }
    Ok(old == new_plain)
}

/// The JSON an item is stored as. A note's body keeps each highlight id on its first marker only
/// ([`highlights::dedupe_ids`]), so two highlights never share a note, a status or a card. Done
/// before any comparison with what is stored, so importing the same note again stays unchanged.
pub(crate) fn stored_content(item: &Item) -> Result<String> {
    if let Item::Note { body, .. } = item
        && let std::borrow::Cow::Owned(fixed) = highlights::dedupe_ids(body)
    {
        let mut item = item.clone();
        if let Item::Note { body, .. } = &mut item {
            *body = fixed;
        }
        return Ok(serde_json::to_string(&item)?);
    }
    Ok(serde_json::to_string(item)?)
}

/// Whether stored content is a note. Items are stored as serialized by [`Item`], tag first.
pub(crate) fn is_stored_note(content: &str) -> bool {
    content.starts_with(r#"{"type":"note","#)
}

/// A stored note with the highlights taken out of its body, or `None` for any other kind.
/// Items are stored as serialized by [`Item`], with the tag first, so other kinds (a large
/// drawing, say) are told apart without being parsed.
fn without_highlights(content: &str) -> Result<Option<serde_json::Value>> {
    if !is_stored_note(content) {
        return Ok(None);
    }
    let mut value: serde_json::Value = serde_json::from_str(content)?;
    plain_note(&mut value);
    Ok(Some(value))
}

/// Takes the highlights out of the body of a note, given as JSON. Anything else is left alone.
fn plain_note(value: &mut serde_json::Value) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    if object.get("type").and_then(|t| t.as_str()) != Some("note") {
        return;
    }
    if let Some(serde_json::Value::String(body)) = object.get_mut("body") {
        *body = highlights::plain_text(body);
    }
}

pub(crate) fn add_revision(
    conn: &Connection,
    id: i64,
    revision: i64,
    content: &str,
    batch: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO item_revisions (item_id, revision, content, batch_id) VALUES (?1, ?2, ?3, ?4)",
        params![id, revision, content, batch],
    )?;
    Ok(())
}

/// Same content apart from the key, for a drawing.
fn is_duplicate_drawing(
    conn: &Connection,
    topic_id: i64,
    item: &Item,
    content: &str,
) -> Result<bool> {
    // Drawings can be large, so SQLite compares them without bringing any scene into Rust. A
    // stored item is serialized as `{"type":…,"key":"…",…}`, so `"key":` plus the quoted key
    // plus a comma (7 bytes and the quoted key) is all that sets two same-content drawings apart
    // in length. Rows of another length are skipped before any JSON is parsed. `octet_length`
    // (SQLite 3.43+) reads a text's size from the row header, where `length(CAST(… AS BLOB))`
    // would read every scene in full.
    let key_bytes = |key: &str| -> Result<i64> { Ok(serde_json::to_string(key)?.len() as i64 + 7) };
    let bare = content.len() as i64 - item.key().map(key_bytes).transpose()?.unwrap_or(0);
    let found = conn
        .query_row(
            "SELECT 1 FROM live_items WHERE topic_id = ?1 AND kind = 'drawing'
               AND octet_length(content)
                   - CASE WHEN key IS NULL THEN 0
                          ELSE octet_length(json_quote(key)) + 7 END = ?2
               AND json_remove(content, '$.key') = json_remove(?3, '$.key')
             LIMIT 1",
            params![topic_id, bare, content],
            |_| Ok(()),
        )
        .optional()?;
    Ok(found.is_some())
}

/// What a topic holds, keys apart, to count repeats during one import. Each kind
/// is read once, when first needed, so an import does not reread it for every item.
#[derive(Default)]
struct Contents {
    hasher: RandomState,
    /// Per kind, how many items have each fingerprint.
    kinds: HashMap<&'static str, HashMap<u64, usize>>,
}

impl Contents {
    // Sorted keys keep this right even if serde_json's `preserve_order` is ever turned on (today `Value` is already
    // sorted, so the tests for it also pass without `canonical`).
    fn fingerprint(hasher: &RandomState, json: &str) -> Result<u64> {
        let mut value: serde_json::Value = serde_json::from_str(json)?;
        if let Some(object) = value.as_object_mut() {
            object.remove("key");
        }
        // A note with highlights repeats the same note without them.
        plain_note(&mut value);
        let mut text = String::with_capacity(json.len());
        canonical(&value, &mut text)?;
        Ok(hasher.hash_one(text))
    }

    /// Records an item about to be stored. Says whether the topic already had it.
    fn add(
        &mut self,
        conn: &Connection,
        topic_id: i64,
        kind: &'static str,
        content: &str,
    ) -> Result<bool> {
        let counts = match self.kinds.entry(kind) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(empty) => {
                let mut counts = HashMap::new();
                let mut stmt = conn
                    .prepare("SELECT content FROM live_items WHERE topic_id = ?1 AND kind = ?2")?;
                for row in stmt.query_map(params![topic_id, kind], |r| r.get::<_, String>(0))? {
                    *counts
                        .entry(Self::fingerprint(&self.hasher, &row?)?)
                        .or_default() += 1;
                }
                empty.insert(counts)
            }
        };
        let count: &mut usize = counts
            .entry(Self::fingerprint(&self.hasher, content)?)
            .or_default();
        *count += 1;
        Ok(*count > 1)
    }

    /// Follows an update. A kind not read yet will be read as updated.
    fn replace(&mut self, kind: &str, old: &str, new: &str) -> Result<()> {
        if let Some(counts) = self.kinds.get_mut(kind) {
            if let Some(count) = counts.get_mut(&Self::fingerprint(&self.hasher, old)?) {
                *count = count.saturating_sub(1);
            }
            *counts
                .entry(Self::fingerprint(&self.hasher, new)?)
                .or_default() += 1;
        }
        Ok(())
    }
}

/// Writes a value as JSON with the keys of every object sorted, so the same content gives the same
/// text whatever order its fields were stored in (serde_json keeps that order with `preserve_order`).
fn canonical(value: &serde_json::Value, out: &mut String) -> Result<()> {
    use serde_json::Value;
    match value {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(item, out)?;
            }
            out.push(']');
        }
        Value::Object(fields) => {
            let mut sorted: Vec<_> = fields.iter().collect();
            sorted.sort_unstable_by(|a, b| a.0.cmp(b.0));
            out.push('{');
            for (i, (name, item)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(name)?);
                out.push(':');
                canonical(item, out)?;
            }
            out.push('}');
        }
        scalar => out.push_str(&serde_json::to_string(scalar)?),
    }
    Ok(())
}

/// Existing paths whose last name resembles the requested one.
fn similar_paths(conn: &Connection, wanted: &[String]) -> Result<Vec<String>> {
    let last = wanted.last().map(|s| s.to_lowercase()).unwrap_or_default();
    let mut stmt = conn.prepare(
        "WITH RECURSIVE tree(id, path, fold) AS (
           SELECT id, name, name_fold FROM live_topics WHERE parent_id IS NULL
           UNION ALL
           SELECT t.id, tree.path || ' > ' || t.name, t.name_fold FROM live_topics t JOIN tree ON t.parent_id = tree.id
         )
         SELECT path, fold FROM tree ORDER BY path",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (path, fold) = row?;
        if fold.contains(&last) || last.contains(&fold) {
            out.push(path);
        }
    }
    out.truncate(5);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Older SQLite can return stale memory when a database and its `-wal` disagree on the page
    /// size (CVE-2026-119375), and the app opens both from elsewhere. A build that links the
    /// system's SQLite instead of the bundled one must not be older either.
    #[test]
    fn sqlite_has_the_wal_page_size_fix() {
        assert!(
            rusqlite::version_number() >= 3_054_000,
            "{}",
            rusqlite::version()
        );
    }

    #[test]
    fn the_bundled_sqlite_counts_text_bytes_with_octet_length() {
        let db = Db::in_memory().unwrap();
        let bytes: i64 = db
            .conn
            .query_row("SELECT octet_length('é\"')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(bytes, 3);
    }

    #[test]
    fn canonical_json_sorts_keys_at_every_depth() {
        let a = r#"{"b":1,"a":{"y":[{"q":true,"p":null}],"x":"\u00e9"}}"#;
        let b = r#"{"a":{"x":"é","y":[{"p":null,"q":true}]},"b":1}"#;
        let text = |json: &str| {
            let mut out = String::new();
            canonical(&serde_json::from_str(json).unwrap(), &mut out).unwrap();
            out
        };
        assert_eq!(text(a), text(b));
        assert_eq!(
            text(a),
            r#"{"a":{"x":"é","y":[{"p":null,"q":true}]},"b":1}"#
        );
        assert_ne!(text("[1,2]"), text("[2,1]"));
    }

    #[test]
    fn a_stored_row_with_its_fields_in_another_order_is_a_duplicate() {
        let mut db = Db::in_memory().unwrap();
        let import = |db: &mut Db, key: &str| {
            let json = format!(
                r#"{{"version":1,"topic":["T"],"items":[{{"type":"multiple_choice","key":"{key}",
                "prompt":"P?","options":[{{"text":"a","correct":true}},
                {{"text":"b","correct":false,"explanation":"no"}}]}}]}}"#
            );
            let options = ImportOptions {
                create_topics: true,
                update_existing: false,
            };
            db.import(&json, "t", options, 0).unwrap()
        };
        assert_eq!(import(&mut db, "one").duplicates, 0);
        // The same content as a row written with its fields, and an option's, in another order.
        let reordered = r#"{"options":[{"correct":true,"text":"a"},
            {"explanation":"no","correct":false,"text":"b"}],"prompt":"P?","tags":[],"key":"one","type":"multiple_choice"}"#;
        let stored: String = db
            .conn
            .query_row("SELECT content FROM items", [], |r| r.get(0))
            .unwrap();
        assert_ne!(stored, reordered.replace(char::is_whitespace, ""));
        db.conn
            .execute("UPDATE items SET content = ?1", params![reordered])
            .unwrap();
        assert_eq!(import(&mut db, "two").duplicates, 1);
    }
}

#[cfg(test)]
mod hardening {
    use super::*;

    #[test]
    fn a_profile_connection_never_trusts_its_schema_and_is_defensive() {
        let db = Db::in_memory().unwrap();
        let trusted: i64 = db
            .conn
            .pragma_query_value(None, "trusted_schema", |r| r.get(0))
            .unwrap();
        assert_eq!(trusted, 0);
        let defensive = db
            .conn
            .db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE)
            .unwrap();
        assert!(defensive);
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;

    /// A folder under the system's temporary one, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(label: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "atlas-snapshot-{label}-{}-{nanos}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<String> = std::fs::read_dir(dir.join("backups"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn a_snapshot_opens_with_the_same_data_and_version() {
        let scratch = Scratch::new("opens");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        db.conn
            .execute(
                "INSERT INTO topics (name, name_fold) VALUES ('Rust', 'rust')",
                [],
            )
            .unwrap();

        let copy = snapshot(&db.conn, &path, SCHEMA_VERSION, 1_000).unwrap();

        let opened = Connection::open(&copy).unwrap();
        let topics: i64 = opened
            .query_row("SELECT count(*) FROM topics", [], |r| r.get(0))
            .unwrap();
        let version: i64 = opened
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!((topics, version), (1, SCHEMA_VERSION));
    }

    #[test]
    fn only_the_three_newest_snapshots_are_kept() {
        let scratch = Scratch::new("keeps");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        for now in [100, 200, 300, 400, 500] {
            snapshot(&db.conn, &path, 1, now).unwrap();
        }
        let kept = names(&scratch.0);
        assert_eq!(kept.len(), KEEP_SNAPSHOTS);
        assert!(kept[0].ends_with("00000000000000000300.db"));
        assert!(kept[2].ends_with("00000000000000000500.db"));
    }

    #[test]
    fn another_database_in_the_folder_keeps_its_own_snapshots() {
        let scratch = Scratch::new("others");
        let first = scratch.0.join("one.db");
        let second = scratch.0.join("two.db");
        let one = Db::open(&first).unwrap();
        let two = Db::open(&second).unwrap();
        for now in [1, 2, 3, 4] {
            snapshot(&one.conn, &first, 1, now).unwrap();
        }
        snapshot(&two.conn, &second, 1, 5).unwrap();
        let all = names(&scratch.0);
        assert_eq!(all.iter().filter(|n| n.starts_with("one-")).count(), 3);
        assert_eq!(all.iter().filter(|n| n.starts_with("two-")).count(), 1);
    }

    #[test]
    fn a_snapshot_never_overwrites_an_existing_file() {
        let scratch = Scratch::new("overwrite");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        snapshot(&db.conn, &path, 1, 7).unwrap();
        assert!(snapshot(&db.conn, &path, 1, 7).is_err());
    }

    #[test]
    fn a_snapshot_that_cannot_be_made_is_an_error() {
        let scratch = Scratch::new("fails");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        // A file where the backups folder should be.
        std::fs::write(scratch.0.join("backups"), b"x").unwrap();
        assert!(snapshot(&db.conn, &path, 1, 1).is_err());
    }

    #[test]
    fn the_new_snapshot_is_kept_even_when_the_clock_went_back() {
        let scratch = Scratch::new("clock");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        for now in [500, 600, 700] {
            snapshot(&db.conn, &path, 1, now).unwrap();
        }
        let copy = snapshot(&db.conn, &path, 1, 10).unwrap();
        assert!(copy.exists());
        let kept = names(&scratch.0);
        assert_eq!(kept.len(), KEEP_SNAPSHOTS);
        assert!(kept.iter().any(|n| n.ends_with("00000000000000000010.db")));
        assert!(kept.iter().any(|n| n.ends_with("00000000000000000700.db")));
    }

    #[test]
    fn files_that_are_not_snapshots_of_this_database_are_left_alone() {
        let scratch = Scratch::new("strict");
        let path = scratch.0.join("a.db");
        let db = Db::open(&path).unwrap();
        let backups = scratch.0.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        let stray = [
            "a-vault.db",
            "a-vacation.db",
            "a-v1-1.db",
            "a-v1-00000000000000000001.db.bak",
            "a-v-00000000000000000001.db",
            "ab-v1-00000000000000000001.db",
            "notes.txt",
        ];
        for name in stray {
            std::fs::write(backups.join(name), b"x").unwrap();
        }
        for now in [1, 2, 3, 4, 5] {
            snapshot(&db.conn, &path, 1, now).unwrap();
        }
        let all = names(&scratch.0);
        for name in stray {
            assert!(all.iter().any(|n| n == name), "{name} was removed");
        }
        let mine = all.iter().filter(|n| snapshot_time(n, "a").is_some());
        assert_eq!(mine.count(), KEEP_SNAPSHOTS);
    }

    #[test]
    fn snapshots_of_older_and_newer_schemas_are_pruned_by_time() {
        let scratch = Scratch::new("versions");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        snapshot(&db.conn, &path, 1, 100).unwrap();
        snapshot(&db.conn, &path, 2, 200).unwrap();
        snapshot(&db.conn, &path, 1, 300).unwrap();
        snapshot(&db.conn, &path, 2, 400).unwrap();
        let kept = names(&scratch.0);
        assert_eq!(kept.len(), KEEP_SNAPSHOTS);
        assert!(kept.iter().all(|n| !n.ends_with("00000000000000000100.db")));
    }

    #[test]
    fn a_copy_that_fails_leaves_no_file_behind() {
        let scratch = Scratch::new("partial");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        // VACUUM INTO cannot run inside a transaction, so it fails after the path checks pass.
        db.conn.execute_batch("BEGIN").unwrap();
        assert!(snapshot(&db.conn, &path, 1, 1).is_err());
        db.conn.execute_batch("ROLLBACK").unwrap();
        assert!(names(&scratch.0).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_backups_folder_that_is_a_link_is_refused() {
        let scratch = Scratch::new("link");
        let path = scratch.0.join("profile.db");
        let db = Db::open(&path).unwrap();
        let elsewhere = scratch.0.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, scratch.0.join("backups")).unwrap();
        assert!(snapshot(&db.conn, &path, 1, 1).is_err());
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    fn scratch(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("atlas-version-{label}-{:x}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("profile.db")
    }

    fn version(db: &Db) -> i64 {
        db.schema_version().unwrap()
    }

    #[test]
    fn a_new_database_gets_the_current_schema_and_no_snapshot() {
        let path = scratch("fresh");
        let db = Db::open(&path).unwrap();
        assert_eq!(version(&db), SCHEMA_VERSION);
        assert!(!path.parent().unwrap().join("backups").exists());
        drop(db);
        assert_eq!(version(&Db::open_shared(&path).unwrap()), SCHEMA_VERSION);
        // Windows cannot remove an open file.
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_shared_open_never_creates_or_sets_up_a_file() {
        let path = scratch("shared");
        assert!(Db::open_shared(&path).is_err());
        assert!(!path.exists());
        std::fs::write(&path, b"").unwrap();
        let error = Db::open_shared(&path).err().unwrap().to_string();
        assert!(error.contains("restore a backup"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), b"");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_shared_open_refuses_a_layout_the_app_does_not_write() {
        for extra in [
            "CREATE TRIGGER t AFTER INSERT ON items BEGIN DELETE FROM topics; END",
            "CREATE TABLE extra (x)",
        ] {
            let path = scratch("foreign-layout");
            drop(Db::open(&path).unwrap());
            Connection::open(&path)
                .unwrap()
                .execute_batch(extra)
                .unwrap();
            let error = Db::open_shared(&path).err().unwrap().to_string();
            assert!(error.contains("not laid out"), "{extra}: {error}");
            std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_shared_open_takes_what_the_app_wrote_and_is_still_writing() {
        let path = scratch("app-layout");
        let mut db = Db::open(&path).unwrap();
        assert!(db.seed_if_empty(1).unwrap());
        // The first row in the Trash makes SQLite fill a table of its own.
        let topic = db.topics(1).unwrap()[0].id;
        db.trash_topic(topic, 2).unwrap();
        db.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        db.conn.execute("DELETE FROM learned", []).unwrap();
        assert!(Db::open_shared(&path).is_ok());
        db.conn.execute_batch("COMMIT").unwrap();
        // A copy as a backup, a restore and a move make it.
        let copy = path.with_file_name("copy.db");
        db.conn
            .execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
            .unwrap();
        assert!(Db::open_shared(&copy).is_ok());
        drop(db);
        assert!(Db::open_shared(&path).is_ok());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn preview_matches_a_real_import_and_writes_nothing() {
        let mut db = Db::in_memory().unwrap();
        let first = r#"{"version":1,"topic":["T"],"items":[
            {"type":"card","key":"a","front":"f","back":"b"},
            {"type":"card","key":"b","front":"f2","back":"b"}]}"#;
        let create = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        let payload = format::parse(first).unwrap();
        let before = db.preview_import(&payload, create).unwrap();
        assert!(!before.topic_exists && before.problems.is_empty());
        assert_eq!(before.would_add, 2);
        let none = db
            .preview_import(&payload, ImportOptions::default())
            .unwrap();
        assert!(none.problems[0].contains("does not exist"));
        assert_eq!(
            db.topic_paths(16).unwrap().topics.len(),
            0,
            "nothing was written"
        );
        db.import(first, "t", create, 1).unwrap();

        let second = format::parse(
            r#"{"version":1,"topic":["t"],"items":[
            {"type":"card","key":"a","front":"f","back":"b"},
            {"type":"card","key":"b","front":"changed","back":"b"},
            {"type":"card","key":"c","front":"new","back":"b"}]}"#,
        )
        .unwrap();
        let blocked = db
            .preview_import(&second, ImportOptions::default())
            .unwrap();
        assert!(blocked.topic_exists);
        assert_eq!((blocked.would_leave_unchanged, blocked.would_add), (1, 1));
        assert_eq!(blocked.problems.len(), 1, "{:?}", blocked.problems);
        assert!(
            db.import_payload(&second, "t", ImportOptions::default(), 2)
                .is_err()
        );
        let updating = ImportOptions {
            create_topics: false,
            update_existing: true,
        };
        let preview = db.preview_import(&second, updating).unwrap();
        assert_eq!((preview.would_update, preview.problems.len()), (1, 0));
        let kind = format::parse(r#"{"version":1,"topic":["T"],"items":[{"type":"note","key":"a","title":"x","body":"y"}]}"#).unwrap();
        let preview = db.preview_import(&kind, updating).unwrap();
        assert_eq!(preview.problems.len(), 1, "a kind change is never allowed");
    }

    #[test]
    fn an_agent_may_not_import_code_or_drawings() {
        let note = format::parse(
            r#"{"version":1,"topic":["T"],"items":[{"type":"note","title":"t","body":"b"}]}"#,
        )
        .unwrap();
        assert!(check_agent_kinds(&note).is_ok());
        let mixed = format::parse(
            r#"{"version":1,"topic":["T"],"items":[
              {"type":"challenge","key":"sum","title":"Sum","difficulty":"easy","prompt":"Add.",
               "function":"sum_list","starter":{"lua":"function sum_list(n)\nend\n"},
               "tests":[{"args":[[1,2]],"expected":3}]},
              {"type":"code","title":"c","files":[{"name":"a.lua","content":"print(1)"}]},
              {"type":"drawing","title":"d","scene":"{\"elements\":[]}"}]}"#,
        )
        .unwrap();
        let error = check_agent_kinds(&mixed).unwrap_err();
        assert!(
            matches!(&error, Error::Invalid(l) if l.len() == 2
                && l[0].starts_with("items[1]") && l[1].starts_with("items[2]")),
            "{error:?}"
        );
    }

    #[test]
    fn an_import_refuses_a_profile_that_changed_after_it_was_opened() {
        let path = scratch("changed");
        drop(Db::open(&path).unwrap());
        let mut shared = Db::open_shared(&path).unwrap();
        let payload = format::parse(
            r#"{"version":1,"topic":["T"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
        )
        .unwrap();
        let create = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        let other = Connection::open(&path).unwrap();
        other
            .pragma_update(None, "application_id", MOVED_MARK)
            .unwrap();
        let error = shared
            .import_payload(&payload, "t", create, 1)
            .unwrap_err()
            .to_string();
        assert!(error.contains("changed while it was open"), "{error}");
        other.pragma_update(None, "application_id", 0).unwrap();
        other
            .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        assert!(shared.import_payload(&payload, "t", create, 1).is_err());
        other
            .pragma_update(None, "user_version", SCHEMA_VERSION)
            .unwrap();
        assert!(shared.import_payload(&payload, "t", create, 1).is_ok());
        assert!(shared.check_integrity().is_ok());
    }

    #[test]
    fn data_version_changes_for_outside_writes_only() {
        let path = scratch("data-version");
        let mut ours = Db::open(&path).unwrap();
        let mut other = Db::open_shared(&path).unwrap();
        let seen = ours.data_version().unwrap();
        let create = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        ours.import(
            r#"{"version":1,"topic":["A"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
            "t",
            create,
            1,
        )
        .unwrap();
        assert_eq!(
            ours.data_version().unwrap(),
            seen,
            "its own write is not news"
        );
        other
            .import(
                r#"{"version":1,"topic":["B"],"items":[{"type":"card","front":"f","back":"b"}]}"#,
                "t",
                create,
                1,
            )
            .unwrap();
        assert_ne!(ours.data_version().unwrap(), seen);
    }
}

/// Highlights inside a note's body do not make it another note.
#[cfg(test)]
mod highlight_tests {
    use super::*;

    fn note_json(key: Option<&str>, body: &str) -> String {
        let key = key.map_or(String::new(), |k| format!(r#""key":"{k}","#));
        format!(
            r#"{{"version":1,"topic":["T"],"items":[{{"type":"note",{key}"title":"Tea","body":{}}}]}}"#,
            serde_json::to_string(body).unwrap()
        )
    }

    fn options(update_existing: bool) -> ImportOptions {
        ImportOptions {
            create_topics: true,
            update_existing,
        }
    }

    /// Highlights the first note as the reader would, and returns its id.
    fn highlight(db: &mut Db, body: &str) -> i64 {
        let (id, revision): (i64, i64) = db
            .conn
            .query_row(
                "SELECT id, revision FROM items WHERE kind = 'note' ORDER BY id LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        db.update_note(id, revision, "Tea", body, Vec::new(), 2)
            .unwrap();
        id
    }

    fn body_of(db: &Db, id: i64) -> String {
        let content: String = db
            .conn
            .query_row("SELECT content FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        serde_json::from_str::<serde_json::Value>(&content).unwrap()["body"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn a_stored_item_starts_with_its_type() {
        let item: Item = serde_json::from_str(
            r#"{"body":"b","title":"t","type":"note","tags":["x"],"key":"k"}"#,
        )
        .unwrap();
        assert!(
            serde_json::to_string(&item)
                .unwrap()
                .starts_with(r#"{"type":"note","#)
        );
    }

    #[test]
    fn an_imported_or_created_note_keeps_each_id_once_and_imports_again_unchanged() {
        let mut db = Db::in_memory().unwrap();
        let body = "==cup=={id=aaaa} and ==cup=={green id=aaaa} ==tea=={id=aaaa}";
        let deduped = "==cup=={id=aaaa} and ==cup=={green} ==tea==";
        let report = db
            .import(&note_json(Some("tea"), body), "t", options(false), 1)
            .unwrap();
        assert_eq!(report.added, 1);
        let id: i64 = db
            .conn
            .query_row("SELECT id FROM items WHERE key = 'tea'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(body_of(&db, id), deduped);
        // The same payload again is the same note, in the preview and in the import.
        let payload = format::parse(&note_json(Some("tea"), body)).unwrap();
        let preview = db.preview_import(&payload, options(false)).unwrap();
        assert_eq!(preview.would_leave_unchanged, 1);
        let again = db
            .import(&note_json(Some("tea"), body), "t", options(false), 2)
            .unwrap();
        assert_eq!((again.unchanged, again.updated), (1, 0));
        // An update with a repeat is stored without it too.
        db.import(
            &note_json(Some("tea"), "==x=={id=bbbb} ==y=={id=bbbb}"),
            "t",
            options(true),
            3,
        )
        .unwrap();
        assert_eq!(body_of(&db, id), "==x=={id=bbbb} ==y==");
        // A note made in the app as well.
        let topic: i64 = db
            .conn
            .query_row("SELECT id FROM topics", [], |r| r.get(0))
            .unwrap();
        let made = db.create_note(topic, "N", body, Vec::new(), 4).unwrap();
        assert_eq!(body_of(&db, made), deduped);
    }

    #[test]
    fn saving_the_same_text_with_a_repeat_again_makes_no_revision() {
        let mut db = Db::in_memory().unwrap();
        db.import(&note_json(Some("tea"), "x"), "t", options(false), 1)
            .unwrap();
        let body = "==a=={id=aaaa} ==a=={id=aaaa}";
        let id = highlight(&mut db, body);
        let revision: i64 = db
            .conn
            .query_row("SELECT revision FROM items WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            db.update_note(id, revision, "Tea", body, Vec::new(), 3)
                .unwrap(),
            revision
        );
        assert_eq!(body_of(&db, id), "==a=={id=aaaa} ==a==");
    }

    #[test]
    fn importing_many_hostile_notes_with_repeated_ids_is_bounded() {
        // Every id is repeated, so each body is parsed inside the write transaction.
        let mut body = "- ".repeat(100) + "a\n";
        while body.len() < 19_900 {
            body.push_str("x\n");
        }
        body.push_str("\n==a=={id=aaaa} ==b=={id=aaaa}");
        let items: Vec<_> = (0..20)
            .map(|i| serde_json::json!({"type": "note", "key": format!("n{i}"), "title": format!("{i}"), "body": body}))
            .collect();
        let payload = serde_json::json!({"version": 1, "topic": ["T"], "items": items}).to_string();
        let mut db = Db::in_memory().unwrap();
        let start = std::time::Instant::now();
        let report = db.import(&payload, "t", options(false), 1).unwrap();
        assert_eq!(report.added, 20);
        assert!(start.elapsed().as_secs_f64() < 20.0, "slow import");
    }

    #[test]
    fn importing_a_note_again_keeps_its_highlights() {
        let mut db = Db::in_memory().unwrap();
        db.import(
            &note_json(Some("tea"), "A cup of tea."),
            "t",
            options(false),
            1,
        )
        .unwrap();
        let marked = "A ==cup=={blue id=m7g2abcd} of tea.";
        let id = highlight(&mut db, marked);
        // The agent sends the note it wrote, without the highlights.
        let again = note_json(Some("tea"), "A cup of tea.");
        let preview = db
            .preview_import(&format::parse(&again).unwrap(), options(false))
            .unwrap();
        assert_eq!(
            (preview.would_leave_unchanged, preview.problems.len()),
            (1, 0)
        );
        for update in [false, true] {
            let report = db.import(&again, "t", options(update), 3).unwrap();
            assert_eq!((report.unchanged, report.updated), (1, 0));
            assert_eq!(body_of(&db, id), marked);
        }
        // A note that arrives with highlights of its own is a change: an agent can fix or remove a
        // highlight it wrote (and it needs update_existing like any other change).
        let theirs = note_json(Some("tea"), "A cup ==of tea==.");
        assert!(matches!(
            db.import(&theirs, "t", options(false), 4),
            Err(Error::ExistingKeys(_))
        ));
        let report = db.import(&theirs, "t", options(true), 4).unwrap();
        assert_eq!((report.updated, report.unchanged), (1, 0));
        assert_eq!(body_of(&db, id), "A cup ==of tea==.");
    }

    #[test]
    fn importing_a_changed_note_replaces_it_as_before() {
        let mut db = Db::in_memory().unwrap();
        db.import(
            &note_json(Some("tea"), "A cup of tea."),
            "t",
            options(false),
            1,
        )
        .unwrap();
        let id = highlight(&mut db, "A ==cup== of tea.");
        let changed = note_json(Some("tea"), "A cup of coffee.");
        assert!(matches!(
            db.import(&changed, "t", options(false), 3),
            Err(Error::ExistingKeys(_))
        ));
        let report = db.import(&changed, "t", options(true), 3).unwrap();
        assert_eq!(report.updated, 1);
        assert_eq!(body_of(&db, id), "A cup of coffee.");
    }

    #[test]
    fn a_highlighted_note_is_counted_as_a_repeat() {
        let mut db = Db::in_memory().unwrap();
        db.import(&note_json(None, "A cup of tea."), "t", options(false), 1)
            .unwrap();
        highlight(&mut db, "A ==cup=={pink} of tea.");
        let report = db
            .import(&note_json(None, "A cup of tea."), "t", options(false), 3)
            .unwrap();
        assert_eq!((report.added, report.duplicates), (1, 1));
        let report = db
            .import(&note_json(None, "A mug of tea."), "t", options(false), 4)
            .unwrap();
        assert_eq!((report.added, report.duplicates), (1, 0));
    }

    #[test]
    fn only_notes_ignore_highlight_marks() {
        let card = |front: &str| {
            format!(
                r#"{{"type":"card","front":{},"back":"b"}}"#,
                serde_json::to_string(front).unwrap()
            )
        };
        assert!(!same_content(&card("a ==b=="), &card("a b")).unwrap());
        let note = |body: &str| {
            format!(
                r#"{{"type":"note","tags":[],"title":"t","body":{}}}"#,
                serde_json::to_string(body).unwrap()
            )
        };
        assert!(same_content(&note("a ==b=={blue}"), &note("a b")).unwrap());
        assert!(!same_content(&note("a ==b=="), &note("a c")).unwrap());
        // Equals signs that are not a highlight are text.
        assert!(!same_content(&note("x == y"), &note("x  y")).unwrap());
    }
}
