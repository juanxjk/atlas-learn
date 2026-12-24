//! Zip files: the checks every zip passes before it is read. Every zip here is untrusted.
//!
//! No network code. `atlas-core` and the MCP server do not depend on this crate.

mod pack;
mod unpack;

pub use pack::pack;
pub use unpack::unpack;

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

fn word(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[..8].try_into().expect("eight bytes"))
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
    let size = length.min((END_SIZE + usize::from(u16::MAX)) as u64);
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
    let Some(end) = end else {
        zip.seek(SeekFrom::Start(0)).map_err(|_| Refused::NotZip)?;
        return Ok(());
    };
    let classic = u16::from_le_bytes([tail[end + 10], tail[end + 11]]);
    let end = length - size + end as u64;
    let mut locator = [0; LOCATOR_SIZE as usize];
    if end >= LOCATOR_SIZE {
        read_at(zip, end - LOCATOR_SIZE, &mut locator)?;
    }
    if locator[..4] == LOCATOR {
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
        {
            return Err(Refused::NotZip);
        }
        if word(&record[24..]).max(word(&record[32..])) > max as u64 {
            return Err(Refused::TooManyEntries);
        }
        if classic != u16::MAX && usize::from(classic) > max {
            return Err(Refused::TooManyEntries);
        }
    } else if classic == u16::MAX || usize::from(classic) > max {
        return Err(Refused::TooManyEntries);
    }
    zip.seek(SeekFrom::Start(0)).map_err(|_| Refused::NotZip)?;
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
mod tests {
    use std::io::{Cursor, Write};

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn zip_of(entries: usize) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for n in 0..entries {
            writer
                .start_file(format!("f{n}"), SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"x").unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    /// The same zip with a zip64 end record that says `total` entries, and a classic one that
    /// says what it said.
    fn with_zip64(zip: &[u8], total: u64) -> Vec<u8> {
        let end = zip.len() - END_SIZE;
        let mut out = zip[..end].to_vec();
        let mut record = [0; END64_SIZE as usize];
        record[..4].copy_from_slice(&END64);
        record[4..12].copy_from_slice(&(END64_SIZE - 12).to_le_bytes());
        record[24..32].copy_from_slice(&total.to_le_bytes());
        record[32..40].copy_from_slice(&total.to_le_bytes());
        out.extend(record);
        let mut locator = [0; LOCATOR_SIZE as usize];
        locator[..4].copy_from_slice(&LOCATOR);
        locator[8..16].copy_from_slice(&(end as u64).to_le_bytes());
        out.extend(locator);
        out.extend(&zip[end..]);
        out
    }

    fn count(zip: &[u8], max: usize) -> Result<(), Refused> {
        refuse_too_many_entries(&mut Cursor::new(zip), max)
    }

    /// Case 64.
    #[test]
    fn the_entry_limit_counts_the_classic_and_the_zip64_records() {
        let zip = zip_of(3);
        assert_eq!(count(&zip, 3), Ok(()));
        assert_eq!(count(&zip, 2), Err(Refused::TooManyEntries));
        assert_eq!(count(&with_zip64(&zip_of(1), 1), 1), Ok(()));
        assert_eq!(
            count(&with_zip64(&zip_of(1), 5_000_000), 10),
            Err(Refused::TooManyEntries)
        );
        // A locator that points somewhere else is not followed.
        let mut moved = with_zip64(&zip_of(1), 1);
        let at = moved.len() - END_SIZE - LOCATOR_SIZE as usize + 8;
        moved[at] ^= 1;
        assert_eq!(count(&moved, 10), Err(Refused::NotZip));
    }
}
