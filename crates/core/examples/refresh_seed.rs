//! Development tool, run with `pnpm seed:refresh` in `apps/desktop`: gives the default profile,
//! the only one with the example studies, a new database seeded from `seeds/`. It acts on the
//! database the app would use (`ATLAS_LEARN_DB`, or this checkout's `.dev-data/`). The old file is renamed,
//! not deleted.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use atlas_core::db::default_path;
use atlas_core::location::Channel;
use atlas_core::profile_folder;
use atlas_core::profiles::{self, Profiles};
use atlas_core::{Db, Error, Result};
use rusqlite::{Connection, ErrorCode, OpenFlags};

const DEFAULT_ID: &str = "default";

struct Refreshed {
    db: PathBuf,
    /// Where the old database went, when there was one.
    old: Option<PathBuf>,
}

/// Writes a seeded database under `staging`, complete and closed.
fn seed(staging: &Path, now: i64) -> Result<()> {
    Db::open(staging)?.seed_if_empty(now)?;
    Ok(())
}

/// Folds the write-ahead log into the database, so that one rename moves all of it. SQLite
/// refuses while another program, such as the MCP server, has the database open.
fn fold_log(db: &Path) -> Result<()> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(Duration::from_secs(2))?;
    let in_use = || Error::Rejected("another program is using the profile; stop it first".into());
    let mode: String = conn
        .query_row("PRAGMA journal_mode = DELETE", [], |r| r.get(0))
        .map_err(|error| match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => in_use(),
            _ => error.into(),
        })?;
    if mode != "delete" {
        return Err(in_use());
    }
    Ok(())
}

fn refresh(main: PathBuf, now: i64, fill: fn(&Path, i64) -> Result<()>) -> Result<Refreshed> {
    let store = Profiles::new(main)?;
    let profile = store
        .load()?
        .profiles
        .into_iter()
        .find(|p| p.id == DEFAULT_ID)
        .ok_or_else(|| Error::Rejected("the default profile is not in the list".into()))?;
    if profile.folder.is_some() {
        return Err(Error::Rejected(format!(
            "the default profile is in a folder of your own ({}); it is left alone",
            profile.location
        )));
    }
    let folder = PathBuf::from(&profile.location);
    // Held to the end, so the app cannot open the profile half way.
    let _lock = profile_folder::lock(&folder)?.ok_or_else(|| {
        Error::Rejected("the default profile is open in the app; close the app first".into())
    })?;

    let db = profile_folder::db_path(&folder);
    if !db.exists() {
        // Nothing to keep: the app's own first opening makes and seeds it.
        drop(store.open(DEFAULT_ID, now)?);
        return Ok(Refreshed { db, old: None });
    }

    // The new database is made first, so a seed that does not load changes nothing.
    let staging = folder.join("profile.refresh-new.db");
    let clear = || {
        for name in ["", "-wal", "-shm", "-journal"] {
            let _ = fs::remove_file(folder.join(format!("profile.refresh-new.db{name}")));
        }
    };
    clear();
    let aside = (0_u32..)
        .map(|n| folder.join(format!("profile.before-refresh-{now}-{n}.db")))
        .find(|p| !p.exists())
        .expect("the range does not end");
    let swapped = fill(&staging, now).and_then(|()| {
        fold_log(&staging)?;
        fold_log(&db)?;
        fs::rename(&db, &aside)?;
        if let Err(error) = fs::rename(&staging, &db) {
            fs::rename(&aside, &db).map_err(|_| {
                Error::Rejected(format!("the old database is now {}", aside.display()))
            })?;
            return Err(error.into());
        }
        Ok(())
    });
    if let Err(error) = swapped {
        clear();
        return Err(error);
    }
    drop(store.open(DEFAULT_ID, now).map_err(|error| {
        Error::Rejected(format!(
            "{error}; the old database is kept as {}",
            aside.display()
        ))
    })?);
    Ok(Refreshed {
        db,
        old: Some(aside),
    })
}

fn main() -> ExitCode {
    let Some(path) = default_path(Channel::Development) else {
        eprintln!("No data folder on this system; set ATLAS_LEARN_DB.");
        return ExitCode::FAILURE;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    match refresh(path, now, seed) {
        Ok(done) => {
            println!("Seeded {}", done.db.display());
            for stats in profiles::stats(vec![(DEFAULT_ID.into(), done.db)]) {
                println!("{}", serde_json::json!(stats));
            }
            if let Some(old) = done.old {
                println!("The old database is kept as {}", old.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Not refreshed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atlas_core::ImportOptions;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atlas-refresh-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn topics(db: &Path) -> serde_json::Value {
        let stats = profiles::stats(vec![(DEFAULT_ID.into(), db.into())]);
        serde_json::json!(stats)[0].clone()
    }

    #[test]
    fn replaces_changes_with_the_seeds_and_keeps_the_old_database() {
        let dir = scratch("replace");
        let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
        assert!(first.old.is_none());
        let seeded = topics(&first.db);

        let extra = r#"{"version":1,"topic":["Extra"],"items":[{"type":"note","title":"Mine","body":"x"}]}"#;
        let options = ImportOptions {
            create_topics: true,
            update_existing: false,
        };
        Db::open(&first.db)
            .unwrap()
            .import(extra, "app", options, 101)
            .unwrap();
        assert_ne!(topics(&first.db), seeded);

        let again = refresh(dir.join("dev.db"), 100, seed).unwrap();
        assert_eq!(topics(&again.db), seeded);
        assert_ne!(topics(&again.old.unwrap()), seeded);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leaves_an_open_profile_alone() {
        let dir = scratch("open");
        let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
        let folder = first.db.parent().unwrap();
        let held = profile_folder::lock(folder).unwrap().unwrap();
        let before = fs::read_dir(folder).unwrap().count();
        assert!(refresh(dir.join("dev.db"), 101, seed).is_err());
        assert_eq!(fs::read_dir(folder).unwrap().count(), before);
        drop(held);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_seed_that_fails_changes_nothing() {
        let dir = scratch("bad-seed");
        let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
        let folder = first.db.parent().unwrap();
        let before = fs::read(&first.db).unwrap();
        let files = fs::read_dir(folder).unwrap().count();
        let broken = |staging: &Path, now| {
            seed(staging, now)?;
            Err(Error::Rejected("bad seed".into()))
        };
        assert!(refresh(dir.join("dev.db"), 101, broken).is_err());
        assert_eq!(fs::read(&first.db).unwrap(), before);
        assert_eq!(fs::read_dir(folder).unwrap().count(), files);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refuses_while_another_program_has_the_database_open() {
        let dir = scratch("shared");
        let first = refresh(dir.join("dev.db"), 100, seed).unwrap();
        let other = Db::open_shared(&first.db).unwrap();
        let refused = refresh(dir.join("dev.db"), 101, seed).err().unwrap();
        assert!(refused.to_string().contains("another program"), "{refused}");
        drop(other);
        assert!(refresh(dir.join("dev.db"), 102, seed).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }
}
