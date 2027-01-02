//! Zip files: the checks every zip passes before it is read. Every zip here is untrusted.
//!
//! No network code. `atlas-core` and the MCP server do not depend on this crate.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

mod pack;
mod unpack;

pub use pack::{pack, pack_until};
pub use unpack::{unpack, unpack_until};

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

const END: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const END_SIZE: usize = 22;
const LOCATOR: [u8; 4] = [0x50, 0x4b, 0x06, 0x07];
const LOCATOR_SIZE: u64 = 20;
const END64: [u8; 4] = [0x50, 0x4b, 0x06, 0x06];
/// A zip64 end record with no extra data, which is what writers make.
const END64_SIZE: u64 = 56;
const HEADER: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
const HEADER_SIZE: usize = 46;

fn word(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"))
}

fn half(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().expect("four bytes"))
}

fn read_at(zip: &mut (impl Read + Seek), at: u64, into: &mut [u8]) -> Result<(), Refused> {
    zip.seek(SeekFrom::Start(at))
        .and_then(|_| zip.read_exact(into))
        .map_err(|_| Refused::NotZip)
}

/// Refuses a zip that says it has more than `max` entries, from the end records alone, before the
/// zip library builds its table of all of them. Both the classic record and the zip64 one count:
/// the classic one can say 1 while the zip64 one, which the library follows, says millions.
pub fn refuse_too_many_entries(zip: &mut (impl Read + Seek), max: usize) -> Result<(), Refused> {
    let length = zip.seek(SeekFrom::End(0)).map_err(|_| Refused::NotZip)?;
    // A little more than the longest comment: the library looks slightly further back.
    let size = length.min((END_SIZE + usize::from(u16::MAX) + 64) as u64);
    let mut tail = vec![0; size as usize];
    read_at(zip, length - size, &mut tail)?;
    let end = (0..tail.len().saturating_sub(END_SIZE - 1))
        .rev()
        .find(|&at| {
            let record = &tail[at..];
            record[..4] == END
                && END_SIZE + usize::from(u16::from_le_bytes([record[20], record[21]]))
                    == record.len()
        });
    // The library also takes a zip with bytes after its end record, or falls back to an earlier
    // one, and would then read a list nobody counted here.
    let end = end.ok_or(Refused::NotZip)?;
    let classic = u16::from_le_bytes([tail[end + 10], tail[end + 11]]);
    let classic_size = half(&tail[end + 12..]);
    let classic_start = half(&tail[end + 16..]);
    let record = &tail[end..];
    let end = length - size + end as u64;
    let mut locator = [0; LOCATOR_SIZE as usize];
    if end >= LOCATOR_SIZE {
        read_at(zip, end - LOCATOR_SIZE, &mut locator)?;
    }
    let (total, list_size, list_start, list_end) = if locator[..4] == LOCATOR {
        // The record must be where the locator says and right before it: anywhere else, the
        // library could find another one than the one counted here.
        let at = end
            .checked_sub(LOCATOR_SIZE + END64_SIZE)
            .ok_or(Refused::NotZip)?;
        let mut record = [0; END64_SIZE as usize];
        read_at(zip, at, &mut record)?;
        if record[..4] != END64
            || word(&record[4..]) != END64_SIZE - 12
            || word(&locator[8..]) != at
            || locator[4..8] != [0; 4]
            || half(&locator[16..]) > 1
            || record[16..24] != [0; 8]
            || record[24..32] != record[32..40]
        {
            return Err(Refused::NotZip);
        }
        let total = word(&record[32..]);
        if word(&record[24..]).max(total) > max as u64
            || (classic != u16::MAX && usize::from(classic) > max)
        {
            return Err(Refused::TooManyEntries);
        }
        // The library reads the classic fields instead when none says to look further.
        let (size, start) = (word(&record[40..]), word(&record[48..]));
        let agrees = |value: u64, full: u64, real: u64| value == full || value == real;
        if !agrees(classic.into(), u16::MAX.into(), total)
            || !agrees(classic_size.into(), u32::MAX.into(), size)
            || !agrees(classic_start.into(), u32::MAX.into(), start)
        {
            return Err(Refused::NotZip);
        }
        // With no classic field saturated the library ignores the zip64 record, finds that
        // the list does not end where this record starts, and on a header it cannot read
        // falls back to an earlier record. So there must be none.
        let saturated =
            classic == u16::MAX || classic_size == u32::MAX || classic_start == u32::MAX;
        let chosen = tail.len() - record.len();
        if !saturated && tail[..chosen].windows(END.len()).any(|w| w == END) {
            return Err(Refused::NotZip);
        }
        (total, size, start, at)
    } else {
        if classic == u16::MAX || usize::from(classic) > max {
            return Err(Refused::TooManyEntries);
        }
        (
            u64::from(classic),
            u64::from(classic_size),
            u64::from(classic_start),
            end,
        )
    };
    // After the counts, so that too many is said first. The library takes the last signature whose
    // comment fits, so none may follow this record. It also passes over a record that speaks of
    // several disks, for an earlier one.
    if record[END.len()..].windows(END.len()).any(|w| w == END)
        || record[4..8] != [0; 4]
        || record[8..10] != record[10..12]
    {
        return Err(Refused::NotZip);
    }
    if list_start.checked_add(list_size) != Some(list_end) {
        return Err(Refused::NotZip);
    }
    walk_list(zip, list_start, list_end, total)?;
    zip.seek(SeekFrom::Start(0)).map_err(|_| Refused::NotZip)?;
    Ok(())
}

/// Checks that the central directory holds exactly `total` headers. A record whose list cannot be
/// read makes the library look for an earlier one.
fn walk_list(
    zip: &mut (impl Read + Seek),
    mut at: u64,
    end: u64,
    total: u64,
) -> Result<(), Refused> {
    for _ in 0..total {
        let mut header = [0; HEADER_SIZE];
        read_at(zip, at, &mut header)?;
        if header[..4] != HEADER {
            return Err(Refused::NotZip);
        }
        let extra: u64 = [28, 30, 32]
            .iter()
            .map(|&field| u64::from(u16::from_le_bytes([header[field], header[field + 1]])))
            .sum();
        at += HEADER_SIZE as u64 + extra;
    }
    if at != end {
        return Err(Refused::NotZip);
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

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
