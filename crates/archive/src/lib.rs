//! Zip files: the checks every zip passes before it is read. Every zip here is untrusted.
//!
//! No network code. `atlas-core` and the MCP server do not depend on this crate.

use std::io::{Read, Seek, SeekFrom};

use zip::CompressionMethod;
use zip::read::ZipFile;

/// Why an entry, or the zip, is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    NotZip,
    TooManyEntries,
    Unsafe,
    Encrypted,
    Unsupported,
    TooBig,
}

/// Refuses a zip that says it has more than `max` entries, from the end-of-central-directory
/// record alone, before the zip library builds its table of all of them.
pub fn refuse_too_many_entries(zip: &mut (impl Read + Seek), max: usize) -> Result<(), Refused> {
    const SIGNATURE: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
    const RECORD: usize = 22;
    let unreadable = |_| Refused::NotZip;
    let length = zip.seek(SeekFrom::End(0)).map_err(unreadable)?;
    let size = length.min((RECORD + usize::from(u16::MAX)) as u64);
    zip.seek(SeekFrom::Start(length - size))
        .map_err(unreadable)?;
    let mut tail = vec![0; size as usize];
    zip.read_exact(&mut tail).map_err(unreadable)?;
    zip.seek(SeekFrom::Start(0)).map_err(unreadable)?;
    for at in (0..tail.len().saturating_sub(RECORD - 1)).rev() {
        let record = &tail[at..];
        if record[..4] != SIGNATURE {
            continue;
        }
        let comment = usize::from(u16::from_le_bytes([record[20], record[21]]));
        if RECORD + comment != record.len() {
            continue;
        }
        let total = u16::from_le_bytes([record[10], record[11]]);
        // 0xFFFF may mean the real count is in a ZIP64 record; either way it is far over the limit.
        if total == u16::MAX || usize::from(total) > max {
            return Err(Refused::TooManyEntries);
        }
        return Ok(());
    }
    Ok(())
}

/// The checks of an entry that will be read, before it is opened: a safe name, not a link or
/// another special file, not encrypted and a supported compression. `path` is its name below the
/// root folder, at most `max_name` bytes. Returns the name as the zip has it.
pub fn check_entry<R: Read + ?Sized>(
    file: &ZipFile<'_, R>,
    path: &str,
    max_name: usize,
) -> Result<String, (Refused, String)> {
    let Ok(raw) = file.name().map(|name| name.into_owned()) else {
        return Err((Refused::Unsafe, "(unreadable name)".into()));
    };
    let unsafe_name = path.len() > max_name
        || raw.contains('\\')
        || raw.starts_with('/')
        || raw
            .trim_end_matches('/')
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
        || raw
            .chars()
            .any(|c| c.is_control() || atlas_core::format::invisible(c))
        || file.enclosed_name().is_none()
        || file
            .unix_mode()
            .is_some_and(|mode| mode & 0o170_000 == 0o120_000);
    if unsafe_name {
        return Err((Refused::Unsafe, raw));
    }
    if file.encrypted() {
        return Err((Refused::Encrypted, raw));
    }
    if !matches!(
        file.compression(),
        CompressionMethod::Stored | CompressionMethod::Deflated
    ) {
        return Err((Refused::Unsupported, raw));
    }
    Ok(raw)
}

/// The bytes of an open entry, counted as they come out. More than `limit` is `TooBig`.
pub fn read_capped(entry: impl Read, limit: usize) -> Result<Vec<u8>, Refused> {
    let mut bytes = Vec::new();
    entry
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Refused::NotZip)?;
    if bytes.len() > limit {
        return Err(Refused::TooBig);
    }
    Ok(bytes)
}

/// A name for a message: cut short, with controls and invisible characters made visible.
pub fn shown(name: &str) -> String {
    name.chars()
        .take(80)
        .map(|c| {
            if c.is_control() || atlas_core::format::invisible(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}
