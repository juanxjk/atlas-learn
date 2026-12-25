//! Folder checks and the safe copy, shared by everything that moves data between folders.
//!
//! Nothing here deletes or overwrites a user's file.

use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::{Error, Result};

const MAX_PATH: usize = 1024;
/// Characters of a slug in a file name.
const MAX_SLUG: usize = 40;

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

/// `a-z`, `0-9` and single `-` only, at most `MAX_SLUG` characters; `fallback` when nothing is left,
/// which may be empty.
pub fn slug(text: &str, fallback: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= MAX_SLUG {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

/// SQLite's write-ahead log is not safe on network shares.
pub fn refuse_network(path: &Path) -> Result<()> {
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

/// Fills a file of our own under a temporary name (which is not a database name, so a copy cut
/// short is never taken for data), makes it durable, then gives it its real name. A file that
/// is already there is never replaced.
pub fn write_then_place(
    dst: &Path,
    fill: impl FnOnce(&Path, &mut fs::File) -> Result<()>,
) -> Result<()> {
    let temporary = dst.with_file_name(format!(".atlas-copy-{:016x}.tmp", rand::random::<u64>()));
    write_then_place_as(&temporary, dst, fill)
}

/// [`write_then_place`] with a temporary name the caller chose, in the folder of `dst`. A file
/// that already has that name is refused and left as it is.
pub fn write_then_place_as(
    temporary: &Path,
    dst: &Path,
    fill: impl FnOnce(&Path, &mut fs::File) -> Result<()>,
) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)?;
    let placed = (|| -> Result<()> {
        fill(temporary, &mut file)?;
        file.sync_all()?;
        place_new(temporary, dst)
    })();
    drop(file);
    if placed.is_err() {
        remove_patiently(temporary);
    }
    placed
}

/// Removes a file or folder this program made. A scanner or a sync tool may hold it for a moment
/// (Windows), so it tries for about two seconds. Says whether it is known to be gone: a drive that
/// went away, or a folder that can no longer be read, does not count.
pub fn remove_patiently(made: &Path) -> bool {
    for attempt in 0..10 {
        let removed = match fs::symlink_metadata(made) {
            Ok(found) if found.is_dir() => fs::remove_dir_all(made),
            Ok(_) => fs::remove_file(made),
            Err(e) => Err(e),
        };
        match removed {
            Ok(()) => return true,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return made
                    .parent()
                    .is_some_and(|p| fs::metadata(p).is_ok_and(|m| m.is_dir()));
            }
            Err(_) if attempt < 9 => std::thread::sleep(std::time::Duration::from_millis(200)),
            Err(_) => {}
        }
    }
    false
}

/// Gives `temporary` the name `dst` only if nothing has that name. A hard link fails if the name is
/// taken, in one step, so a copy of the app or a sync tool cannot be overwritten in between. Where
/// hard links are not available (some removable drives), the best check left is made first.
fn place_new(temporary: &Path, dst: &Path) -> Result<()> {
    let taken = || {
        Error::Rejected("that folder already holds Atlas Learn data, so nothing was moved".into())
    };
    match fs::hard_link(temporary, dst) {
        Ok(()) => {
            let _ = fs::remove_file(temporary);
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(taken()),
        Err(_) if dst.exists() => Err(taken()),
        Err(_) => Ok(fs::rename(temporary, dst)?),
    }
}

/// A consistent copy, WAL content included. `VACUUM INTO` accepts the empty file made for it.
pub fn copy_database_into(from: &Path, to: &Path) -> Result<()> {
    write_then_place(to, |temporary, _| {
        let conn = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let target = temporary
            .to_str()
            .ok_or_else(|| Error::Rejected("the folder path is not valid text".into()))?;
        conn.execute("VACUUM INTO ?1", [target])?;
        Ok(())
    })
}

/// The folder an earlier, unreleased build of the app had been set to use (its `location.json`), once.
/// The file is renamed afterwards, so the notice is not repeated. `None` when there is none.
pub fn take_old_vault_folder() -> Option<String> {
    // Development runs on its own files and leaves the real configuration alone.
    if std::env::var_os("ATLAS_LEARN_DB").is_some() {
        return None;
    }
    let file = dirs::config_dir()?
        .join("atlas-learn")
        .join("location.json");
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
    let folder = value["folder"].as_str().map(String::from).or_else(|| {
        let current = value["current"].as_str()?;
        value["vaults"]
            .as_array()?
            .iter()
            .find(|v| v["id"].as_str() == Some(current))
            .and_then(|v| v["path"].as_str().map(String::from))
    });
    let _ = fs::rename(&file, file.with_extension("json.seen"));
    folder
}

/// Writes `bytes` to `dst` through a temporary name and replaces what was there, in one step.
pub fn replace_file(dst: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let temporary = dst.with_file_name(format!(".atlas-copy-{:016x}.tmp", rand::random::<u64>()));
    let written = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, dst)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}
