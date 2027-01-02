//! Unpacking a backup zip into a staging folder that `atlas-core` then checks.
//!
//! Never `extract()`: each entry that is wanted is checked, then streamed into a new file.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use atlas_core::backup::{BACKUP_FILE, Limits, portable_name};
use atlas_core::restore::check_stop;
use atlas_core::{Error, Result};
use unicode_normalization::UnicodeNormalization;
use zip::ZipArchive;

use crate::{Refused, check_entry, refuse_too_many_entries, shown};

const MAX_NAME_BYTES: usize = 300;
const MAX_DEPTH: usize = 8;
const MAX_SMALL: u64 = 64 * 1024;
const TOP: [&str; 4] = [BACKUP_FILE, "profile.json", "profile.db", "profile.db-wal"];
const JOURNAL: &str = "profile.db-journal";

fn rejected(message: &str) -> Error {
    Error::Rejected(message.into())
}

fn unreadable() -> Error {
    rejected("that file is not a readable zip")
}

fn too_big() -> Error {
    rejected("this backup is too large to restore")
}

fn refused(why: Refused, name: &str) -> Error {
    match why {
        Refused::NotZip => unreadable(),
        Refused::TooManyEntries | Refused::TooBig => too_big(),
        Refused::Unsafe => {
            Error::Rejected(format!("that zip has an unsafe entry: {}", shown(name)))
        }
        Refused::Encrypted => rejected("that zip has an encrypted entry"),
        Refused::Unsupported => rejected("that zip uses a compression that is not supported"),
    }
}

/// What a system's own zip program adds, which is nothing of the backup.
fn extra(name: &str) -> bool {
    name.starts_with("__MACOSX/") || name.rsplit('/').next() == Some(".DS_Store")
}

struct Entry {
    index: usize,
    name: String,
    folder: bool,
    size: u64,
}

/// Copies an entry, telling a zip that cannot be read from a file that cannot be written.
fn stream(entry: &mut impl Read, file: &mut File, stop: &AtomicBool) -> Result<u64> {
    let mut buffer = vec![0; 64 * 1024];
    let mut copied = 0;
    loop {
        check_stop(stop)?;
        match entry.read(&mut buffer) {
            Ok(0) => return Ok(copied),
            Ok(n) => {
                file.write_all(&buffer[..n])?;
                copied += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(unreadable()),
        }
    }
}

/// Refuses a zip whose `backup.json`, at the top or one folder down, is of a later version. One
/// that cannot be read is left to the checks that follow.
fn refuse_newer(archive: &mut ZipArchive<File>) -> Result<()> {
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(|_| unreadable())?;
        let named = file.name().is_ok_and(|name| {
            name == BACKUP_FILE
                || name
                    .split_once('/')
                    .is_some_and(|(_, rest)| rest == BACKUP_FILE)
        });
        drop(file);
        if !named {
            continue;
        }
        let Ok(file) = archive.by_index(index) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file.take(MAX_SMALL).read_to_end(&mut bytes).is_err() {
            continue;
        }
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let newer = serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|v| {
            v["kind"] == "atlas-learn-backup"
                && v["version"]
                    .as_u64()
                    .is_some_and(|v| v > atlas_core::backup::VERSION)
        });
        if newer {
            return Err(rejected(
                "this backup was made by a newer version of the app; update the app",
            ));
        }
    }
    Ok(())
}

/// Puts the backup in `zip` into `into`, an empty folder: `backup.json`, `profile.json`, the
/// database, its log and `files/`. Everything else in the zip is left alone.
pub fn unpack(zip: &Path, into: &Path, limits: Limits) -> Result<()> {
    unpack_until(zip, into, limits, &AtomicBool::new(false))
}

/// [`unpack`], giving up once `stop` is set.
pub fn unpack_until(zip: &Path, into: &Path, limits: Limits, stop: &AtomicBool) -> Result<()> {
    if !fs::metadata(zip)?.is_file() {
        return Err(unreadable());
    }
    let mut file = File::open(zip)?;
    // Folders, `backups/` and what a file manager adds are entries too.
    let most = limits.entries.saturating_mul(2).saturating_add(100);
    refuse_too_many_entries(&mut file, most).map_err(|why| refused(why, ""))?;
    let mut archive = ZipArchive::new(file).map_err(|_| unreadable())?;
    if archive.len() > most {
        return Err(too_big());
    }
    // Duplicate names, headers that disagree and entries that overlap.
    archive
        .validate_header_consistency()
        .map_err(|_| unreadable())?;

    // First, so that a newer backup is called newer and not judged by the rules of this one.
    refuse_newer(&mut archive)?;

    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(|_| unreadable())?;
        let Ok(name) = file.name().map(|n| n.into_owned()) else {
            return Err(refused(Refused::Unsafe, "(unreadable name)"));
        };
        if extra(&name) {
            continue;
        }
        check_entry(&file, &name, MAX_NAME_BYTES).map_err(|(why, name)| refused(why, &name))?;
        let folder = file.is_dir();
        if file
            .unix_mode()
            .is_some_and(|mode| !matches!(mode & 0o170_000, 0 | 0o100_000 | 0o040_000))
        {
            return Err(refused(Refused::Unsafe, &name));
        }
        // Two names that one system would take for the same file.
        let fold: String = name
            .trim_end_matches('/')
            .nfc()
            .collect::<String>()
            .to_lowercase();
        if !seen.insert(fold) {
            return Err(rejected("that zip has two entries with the same name"));
        }
        entries.push(Entry {
            index,
            folder,
            size: file.size(),
            name,
        });
    }

    let at_top = entries
        .iter()
        .any(|e| [BACKUP_FILE, "profile.json", "profile.db"].contains(&e.name.as_str()));
    let root = if at_top {
        String::new()
    } else {
        let mut roots = entries
            .iter()
            .map(|e| e.name.split('/').next().unwrap_or(""));
        let first = roots.next().ok_or_else(unreadable)?;
        if roots.any(|r| r != first) {
            return Err(rejected("that zip has more than one folder"));
        }
        format!("{first}/")
    };

    let mut wanted = Vec::new();
    let mut total = 0_u64;
    let mut files = 0_usize;
    for entry in &entries {
        let Some(path) = entry.name.strip_prefix(&root) else {
            continue;
        };
        if entry.folder {
            continue;
        }
        if path == JOURNAL {
            if entry.size > 0 {
                return Err(rejected(
                    "this copy has an unfinished change; if you still have the original, open it in Atlas Learn, close it and copy it again; if this is your only copy, Help, \"Profiles and your data\", says how to recover it",
                ));
            }
            continue;
        }
        if let Some(below) = path.strip_prefix("files/") {
            let parts: Vec<&str> = below.split('/').collect();
            if parts.len() > MAX_DEPTH + 1 || !parts.iter().all(|p| portable_name(p)) {
                return Err(refused(Refused::Unsafe, path));
            }
            files += 1;
        } else if !TOP.contains(&path) {
            continue;
        }
        // The two small files are capped by themselves and do not count, as when writing: or a
        // backup made at the size limit could not be restored.
        if [BACKUP_FILE, "profile.json"].contains(&path) {
            if entry.size > MAX_SMALL {
                return Err(rejected("that folder is not a backup"));
            }
        } else {
            total = total.saturating_add(entry.size);
        }
        // The sizes the zip declares refuse early; what comes out is counted below.
        if total > limits.bytes || files > limits.files {
            return Err(too_big());
        }
        wanted.push((entry.index, path.to_string(), entry.size));
    }

    for (index, path, size) in wanted {
        let target = into.join(&path);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder)?;
        }
        let entry = archive.by_index(index).map_err(|_| unreadable())?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)?;
        let copied = stream(&mut entry.take(size.saturating_add(1)), &mut file, stop)?;
        if copied != size {
            return Err(unreadable());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/unpack.rs"]
mod tests;
