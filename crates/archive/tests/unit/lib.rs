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
    record[40..48].copy_from_slice(&u64::from(half(&zip[end + 12..])).to_le_bytes());
    record[48..56].copy_from_slice(&u64::from(half(&zip[end + 16..])).to_le_bytes());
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

/// Both end records are counted, and a locator that points elsewhere is not followed.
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

/// Nothing after the end record, and no second record that hides the list the library reads.
#[test]
fn a_zip_whose_count_could_be_bypassed_is_refused() {
    let mut trailing = zip_of(5);
    trailing.push(0);
    assert_eq!(count(&trailing, 10), Err(Refused::NotZip));
    // A later record that says one entry, with an empty or a made-up list.
    for (size, offset_back) in [(0_u32, 0_u32), (46, 46)] {
        let mut decoy = zip_of(5);
        decoy.extend(vec![0; offset_back as usize]);
        let at = decoy.len() as u32 - offset_back;
        let mut record = [0; END_SIZE];
        record[..4].copy_from_slice(&END);
        record[8] = 1;
        record[10] = 1;
        record[12..16].copy_from_slice(&size.to_le_bytes());
        record[16..20].copy_from_slice(&at.to_le_bytes());
        decoy.extend(record);
        assert_eq!(count(&decoy, 3), Err(Refused::NotZip), "{size}");
    }
    // A second record in the comment of the first, and records the library passes over.
    let mut hidden = zip_of(1);
    let end = hidden.len() - END_SIZE;
    let inner = hidden[end..].to_vec();
    hidden[end + 20] = END_SIZE as u8 + 1;
    hidden.extend(inner);
    hidden.push(0);
    assert_eq!(count(&hidden, 3), Err(Refused::NotZip));
    for field in [4, 6, 8] {
        let mut skipped = zip_of(1);
        let at = skipped.len() - END_SIZE + field;
        skipped[at] += 1;
        assert_eq!(count(&skipped, 3), Err(Refused::NotZip), "{field}");
    }
    // A zip64 record the library would not read, beside classic fields that differ.
    let mut apart = with_zip64(&zip_of(1), 1);
    let at = apart.len() - END_SIZE + 16;
    apart[at] ^= 1;
    assert_eq!(count(&apart, 3), Err(Refused::NotZip));
}

/// An earlier record with a long list, then a list the library cannot read behind a zip64
/// record it ignores: it would fall back to the first.
#[test]
fn an_earlier_record_behind_an_ignored_zip64_record_is_refused() {
    let mut zip = zip_of(20);
    let at = zip.len() as u32;
    // One header of the right shape, whose zip64 extra field says an impossible offset.
    let mut header = vec![0; HEADER_SIZE];
    header[..4].copy_from_slice(&HEADER);
    header[30] = 12;
    header[42..46].copy_from_slice(&u32::MAX.to_le_bytes());
    header.extend([1, 0, 8, 0]);
    header.extend(u64::MAX.to_le_bytes());
    let size = header.len() as u32;
    zip.extend(header);
    let mut record = [0; END_SIZE];
    record[..4].copy_from_slice(&END);
    record[8] = 1;
    record[10] = 1;
    record[12..16].copy_from_slice(&size.to_le_bytes());
    record[16..20].copy_from_slice(&at.to_le_bytes());
    zip.extend(record);
    let crafted = with_zip64(&zip, 1);
    assert_eq!(count(&crafted, 3), Err(Refused::NotZip));
    // What the check stands between: the library alone reads the long list.
    assert_eq!(
        zip::ZipArchive::new(Cursor::new(&crafted))
            .map(|a| a.len())
            .ok(),
        Some(20)
    );
}
