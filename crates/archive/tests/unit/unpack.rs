use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use atlas_core::backup::Limits;
use atlas_core::profiles::{Profile, Profiles};
use atlas_core::restore::Staged;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::*;
use crate::pack;

const NOW: i64 = 1_798_034_700;

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp() -> Temp {
    let path = std::env::temp_dir().join(format!("atlas-zip-{:016x}", rand::random::<u64>()));
    fs::create_dir_all(path.join("out")).unwrap();
    Temp(fs::canonicalize(path).unwrap())
}

fn library(temp: &Temp) -> (Profiles, String) {
    let store = Profiles::new(temp.0.join("data/atlas-learn.db")).unwrap();
    let id = store.create("Work").unwrap().id;
    (store, id)
}

fn files_of(store: &Profiles, id: &str) -> PathBuf {
    let listed = store.load().unwrap().profiles;
    let profile = listed.into_iter().find(|p| p.id == id).unwrap();
    Path::new(&profile.location).join("files")
}

fn zip_backup(temp: &Temp, store: &Profiles, id: &str) -> PathBuf {
    let (made, parent) = store
        .back_up_for_zip(id, &temp.0.join("out"), "0.1.0", NOW)
        .unwrap();
    pack(&made.folder, &made.name, &parent).unwrap()
}

fn stage(store: &Profiles, zip: &Path) -> atlas_core::Result<Staged> {
    store.stage_with(Limits::default(), |into| {
        unpack(zip, into, Limits::default())
    })
}

fn restore(store: &Profiles, zip: &Path) -> atlas_core::Result<Profile> {
    let made = store.restore(stage(store, zip)?, NOW)?;
    // The list is where a profile's place is filled in.
    let listed = store.load()?.profiles;
    Ok(listed.into_iter().find(|p| p.id == made.id).unwrap())
}

fn hidden(temp: &Temp) -> usize {
    fs::read_dir(temp.0.join("data/atlas-learn.profiles"))
        .map(|list| {
            list.filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with('.')
            })
            .count()
        })
        .unwrap_or(0)
}

fn options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer.start_file(*name, options()).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn unpacked(temp: &Temp, zip: &[u8], limits: Limits) -> (atlas_core::Result<()>, PathBuf) {
    let file = temp.0.join("in.zip");
    fs::write(&file, zip).unwrap();
    let into = temp.0.join(format!("into-{:016x}", rand::random::<u64>()));
    fs::create_dir(&into).unwrap();
    (unpack(&file, &into, limits), into)
}

/// The names and contents of a real backup zip, to zip again in other ways.
fn contents(zip: &Path) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(File::open(zip).unwrap()).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut entry = archive.by_index(i).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect()
}

/// A round trip, with and without a root folder and with what a file manager
/// adds, and no name taken twice.
#[test]
fn a_zip_backup_restores_also_when_zipped_again_by_hand() {
    let t = temp();
    let (store, id) = library(&t);
    let files = files_of(&store, &id);
    fs::create_dir_all(files.join("sub")).unwrap();
    fs::write(files.join("sub/a.bin"), b"abc").unwrap();
    let one = zip_backup(&t, &store, &id);
    let two = zip_backup(&t, &store, &id);
    assert_ne!(one, two);
    assert_eq!(fs::read_dir(t.0.join("out")).unwrap().count(), 2);
    assert_eq!(hidden(&t), 0, "the working folder is removed");

    let restored = restore(&store, &one).unwrap();
    assert_eq!(restored.name, "Work (2)");
    assert_eq!(
        fs::read(Path::new(&restored.location).join("files/sub/a.bin")).unwrap(),
        b"abc"
    );

    let held = contents(&one);
    for root in [true, false] {
        let mut entries: Vec<(String, Vec<u8>)> = held
            .iter()
            .map(|(name, bytes)| {
                let name = if root {
                    name.clone()
                } else {
                    name.split_once('/').unwrap().1.to_string()
                };
                (name, bytes.clone())
            })
            .collect();
        entries.push(("__MACOSX/x/._profile.db".into(), b"j".to_vec()));
        entries.push((".DS_Store".into(), b"j".to_vec()));
        let list: Vec<(&str, &[u8])> = entries
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .collect();
        let again = t.0.join("again.zip");
        fs::write(&again, zip_of(&list)).unwrap();
        restore(&store, &again).unwrap();
    }
    assert_eq!(hidden(&t), 0);
}

/// Nothing is written outside the staging folder.
#[test]
fn unsafe_and_ambiguous_names_are_refused() {
    let t = temp();
    for name in [
        "../x",
        "/x",
        "C:\\x",
        "a\\..\\b",
        "files/CON",
        "files/a:b",
        "files/x.",
        "a/../../x",
    ] {
        let zip = zip_of(&[("profile.db", b"d"), (name, b"x")]);
        let (done, _) = unpacked(&t, &zip, Limits::default());
        assert!(done.is_err(), "{name}");
    }
    assert!(!t.0.join("x").exists());
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .add_symlink("files/link", "/etc/passwd", options())
        .unwrap();
    let link = writer.finish().unwrap().into_inner();
    assert!(unpacked(&t, &link, Limits::default()).0.is_err());
    for pair in [
        ["profile.db", "Profile.db"],
        ["files/caf\u{e9}", "files/cafe\u{301}"],
    ] {
        let zip = zip_of(&[(pair[0], b"a"), (pair[1], b"b")]);
        assert!(unpacked(&t, &zip, Limits::default()).0.is_err(), "{pair:?}");
    }
    // Two entries of one name: the writer refuses to make them, so one name is edited.
    let mut same = zip_of(&[("files/a", b"1"), ("files/b", b"2")]);
    let needle = b"files/b";
    while let Some(at) = same.windows(needle.len()).position(|w| w == needle) {
        same[at + 6] = b'a';
    }
    assert!(unpacked(&t, &same, Limits::default()).0.is_err());
    let two_roots = zip_of(&[("a/profile.db", b"1"), ("b/profile.db", b"2")]);
    assert!(unpacked(&t, &two_roots, Limits::default()).0.is_err());
    let journal = zip_of(&[("profile.db", b"1"), ("profile.db-journal", b"2")]);
    assert!(unpacked(&t, &journal, Limits::default()).0.is_err());
}

/// A newer backup is refused for its version, before anything else in its zip is judged.
#[test]
fn a_newer_backup_is_called_newer_whatever_else_its_zip_holds() {
    let temp = temp();
    let newer: &[u8] = br#"{"version":2,"kind":"atlas-learn-backup"}"#;
    for root in ["", "study/"] {
        let zip = zip_of(&[
            (&format!("{root}backup.json"), newer),
            (&format!("{root}files/a:b?"), b"x"),
            ("other/thing", b"x"),
        ]);
        let (result, _) = unpacked(&temp, &zip, Limits::default());
        let message = result.unwrap_err().to_string();
        assert!(message.contains("newer version"), "{message}");
    }
}

/// Sizes are refused from what is declared, and counted from what comes out.
#[test]
fn sizes_are_limited_and_must_be_what_the_zip_says() {
    let t = temp();
    let zeros = vec![0_u8; 100_000];
    let zip = zip_of(&[("profile.db", &zeros), ("files/a", &zeros)]);
    let exact = Limits {
        bytes: 200_000,
        files: 1,
        entries: 10,
    };
    assert!(unpacked(&t, &zip, exact).0.is_ok());
    for over in [
        Limits {
            bytes: 199_999,
            ..exact
        },
        Limits { files: 0, ..exact },
    ] {
        let (done, into) = unpacked(&t, &zip, over);
        assert!(done.is_err());
        assert_eq!(fs::read_dir(into).unwrap().count(), 0);
    }
    // The central directory says fewer, or more, bytes than the entry holds.
    let zip = zip_of(&[("profile.db", &zeros)]);
    let central = zip
        .windows(4)
        .position(|w| w == [0x50, 0x4b, 0x01, 0x02])
        .unwrap();
    for declared in [10_u32, 200_000] {
        let mut lying = zip.clone();
        lying[central + 24..central + 28].copy_from_slice(&declared.to_le_bytes());
        assert!(
            unpacked(&t, &lying, Limits::default()).0.is_err(),
            "{declared}"
        );
    }
}

/// A damaged zip is refused, never a crash, and leaves nothing behind.
#[test]
fn a_cut_or_changed_zip_is_refused() {
    let t = temp();
    let (store, id) = library(&t);
    let good = fs::read(zip_backup(&t, &store, &id)).unwrap();
    let file = t.0.join("bad.zip");
    for tenth in 0..10 {
        fs::write(&file, &good[..good.len() * tenth / 10]).unwrap();
        assert!(restore(&store, &file).is_err(), "{tenth}");
    }
    let mut changed = good.clone();
    let middle = changed.len() / 2;
    changed[middle] ^= 0xff;
    fs::write(&file, &changed).unwrap();
    assert!(restore(&store, &file).is_err());
    let mut encrypted = good.clone();
    for (signature, flags) in [([0x50, 0x4b, 0x03, 0x04], 6), ([0x50, 0x4b, 0x01, 0x02], 8)] {
        let at = encrypted.windows(4).position(|w| w == signature).unwrap();
        encrypted[at + flags] |= 1;
    }
    fs::write(&file, &encrypted).unwrap();
    assert!(restore(&store, &file).is_err());
    assert_eq!(store.load().unwrap().profiles.len(), 2);
    assert_eq!(hidden(&t), 0);
}

/// A backup over 4 GiB, run by hand: `cargo test -p atlas-archive -- --ignored`. Needs about 15 GB free.
#[test]
#[ignore = "writes several gigabytes"]
fn a_backup_over_four_gigabytes_round_trips() {
    let t = temp();
    let (store, id) = library(&t);
    let files = files_of(&store, &id);
    fs::create_dir_all(&files).unwrap();
    let big = 4 * 1024 * 1024 * 1024_u64 + 1024;
    File::create(files.join("big.bin"))
        .unwrap()
        .set_len(big)
        .unwrap();
    let started = std::time::Instant::now();
    let zip = zip_backup(&t, &store, &id);
    eprintln!("packed in {:?}", started.elapsed());
    let restored = restore(&store, &zip).unwrap();
    eprintln!("round trip in {:?}", started.elapsed());
    let back = Path::new(&restored.location).join("files/big.bin");
    assert_eq!(fs::metadata(back).unwrap().len(), big);
}

/// The small files that describe a backup are not counted, so what was accepted when
/// writing is accepted here.
#[test]
fn a_backup_at_the_size_limit_restores() {
    let t = temp();
    let (store, id) = library(&t);
    let zip = zip_backup(&t, &store, &id);
    let database: u64 = contents(&zip)
        .iter()
        .filter(|(name, _)| name.ends_with("profile.db"))
        .map(|(_, bytes)| bytes.len() as u64)
        .sum();
    let exact = Limits {
        bytes: database,
        ..Limits::default()
    };
    store
        .stage_with(exact, |into| unpack(&zip, into, exact))
        .unwrap();
    let under = Limits {
        bytes: database - 1,
        ..exact
    };
    assert!(
        store
            .stage_with(under, |into| unpack(&zip, into, under))
            .is_err()
    );
}

/// What fails half way leaves no zip, and a file already there stays as it is.
#[test]
fn packing_never_replaces_a_file_or_leaves_half_a_zip() {
    let t = temp();
    let (store, id) = library(&t);
    let out = t.0.join("out");
    let (made, parent) = store.back_up_for_zip(&id, &out, "0.1.0", NOW).unwrap();
    let taken = out.join(format!("{}.zip", made.name));
    fs::write(&taken, b"mine").unwrap();
    let written = pack(&made.folder, &made.name, &parent).unwrap();
    assert_ne!(written, taken);
    assert_eq!(fs::read(&taken).unwrap(), b"mine");
    assert!(pack(&t.0.join("gone"), "x", &parent).is_err());
    assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    let working = made.folder.clone();
    drop(made);
    assert!(!working.exists());
}

#[test]
fn a_stopped_preview_of_a_zip_leaves_nothing_behind() {
    let temp = temp();
    let (store, id) = library(&temp);
    let zip = zip_backup(&temp, &store, &id);
    // Set after staging has begun, so it is the unpacking that sees it.
    let stop = std::sync::atomic::AtomicBool::new(false);
    let stopped = store.stage_with_until(Limits::default(), &stop, |into| {
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        unpack_until(&zip, into, Limits::default(), &stop)
    });
    assert!(stopped.unwrap_err().to_string().contains("cancelled"));
    assert_eq!(hidden(&temp), 0);
}

/// What a crash while zipping leaves is a file the user can see, and it is never written over.
#[test]
fn an_unfinished_zip_is_visible_and_kept() {
    let temp = temp();
    let (store, id) = library(&temp);
    let (made, parent) = store
        .back_up_for_zip(&id, &temp.0.join("out"), "0.1.0", NOW)
        .unwrap();
    let left = parent.join(format!("{}.zip-unfinished", made.name));
    fs::write(&left, "half").unwrap();
    let written = pack(&made.folder, &made.name, &parent).unwrap();
    assert_eq!(written, parent.join(format!("{}-2.zip", made.name)));
    assert_eq!(fs::read(&left).unwrap(), b"half");
    let mut names: Vec<String> = fs::read_dir(&parent)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            format!("{}-2.zip", made.name),
            format!("{}.zip-unfinished", made.name)
        ]
    );
}
