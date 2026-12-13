use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use atlas_core::format::{self, Payload};
use atlas_github::{ExportError, check, read_study, write_study};
use serde_json::json;
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("atlas-export-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn payload(topic: &[&str], titles: &[&str]) -> Payload {
    let items: Vec<_> = titles
        .iter()
        .map(|t| json!({ "type": "note", "key": t, "title": t, "body": "body" }))
        .collect();
    format::parse(&json!({ "version": 1, "topic": topic, "items": items }).to_string()).unwrap()
}

/// Zips a folder the way GitHub does, under one root folder.
fn zipped(folder: &Path) -> Vec<u8> {
    fn add(zip: &mut ZipWriter<std::io::Cursor<Vec<u8>>>, dir: &Path, name: &str) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let name = format!("{name}/{}", entry.file_name().to_string_lossy());
            if path.is_dir() {
                add(zip, &path, &name);
            } else {
                zip.start_file(
                    name,
                    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
                )
                .unwrap();
                zip.write_all(&fs::read(&path).unwrap()).unwrap();
            }
        }
    }
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    add(&mut zip, folder, "study-main");
    zip.finish().unwrap().into_inner()
}

#[test]
fn the_layout_is_exact_and_names_use_only_safe_characters() {
    let out = Folder::new();
    let written = write_study(
        &out.0,
        "Calculus & Más!",
        &[
            payload(&["Math", "Límites"], &["a", "b"]),
            payload(&["Physics"], &["c"]),
        ],
    )
    .unwrap();
    assert_eq!((written.files, written.items), (2, 3));
    assert_eq!(out.names(), ["atlas-learn-calculus-m-s"]);
    assert_eq!(
        written.folder.file_name().unwrap(),
        "atlas-learn-calculus-m-s"
    );
    let root = &written.folder;
    let mut inside: Vec<String> = fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    inside.sort();
    assert_eq!(inside, ["atlas-learn.json", "content"]);
    let mut content: Vec<String> = fs::read_dir(root.join("content"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    content.sort();
    assert_eq!(content, ["001-math-l-mites.json", "002-physics.json"]);
    for name in &content {
        assert!(
            name.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.')),
            "{name}"
        );
    }
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("atlas-learn.json")).unwrap()).unwrap();
    assert_eq!(manifest, json!({ "version": 1, "name": "Calculus & Más!" }));
}

#[test]
fn the_written_folder_reads_back_as_the_same_study() {
    let out = Folder::new();
    let payloads = [
        payload(&["A", "B"], &["one", "two"]),
        payload(&["C"], &["three"]),
    ];
    let written = write_study(&out.0, "Round trip", &payloads).unwrap();
    let study = read_study(&zipped(&written.folder)).unwrap();
    assert_eq!(study.manifest.name, "Round trip");
    assert_eq!(study.files.len(), 2);
    let summary = check(&study).unwrap();
    assert_eq!(
        (summary.items, summary.notes, summary.topics_total),
        (3, 3, 2)
    );
    assert_eq!(summary.topics, ["A / B", "C"]);
}

#[test]
fn a_name_with_nothing_safe_in_it_still_gets_a_folder_and_a_valid_manifest() {
    let out = Folder::new();
    let written = write_study(&out.0, "日本語\u{202e}", &[payload(&["日本語"], &["x"])]).unwrap();
    assert_eq!(out.names(), ["atlas-learn-profile"]);
    let study = read_study(&zipped(&written.folder)).unwrap();
    assert_eq!(study.manifest.name, "日本語");
    assert!(
        written
            .folder
            .join("content")
            .join("001-topic.json")
            .exists()
    );
    let other = Folder::new();
    let only_hidden =
        write_study(&other.0, "\u{202e}\u{200b}", &[payload(&["T"], &["x"])]).unwrap();
    assert_eq!(
        read_study(&zipped(&only_hidden.folder))
            .unwrap()
            .manifest
            .name,
        "Study"
    );
}

#[test]
fn a_long_name_is_cut_in_the_folder_name_and_in_the_manifest() {
    let out = Folder::new();
    let name = "n".repeat(60);
    let written = write_study(&out.0, &name, &[payload(&["T"], &["x"])]).unwrap();
    assert!(written.folder.file_name().unwrap().len() <= "atlas-learn-".len() + 40);
    let study = read_study(&zipped(&written.folder)).unwrap();
    assert_eq!(study.manifest.name.chars().count(), 40);
}

#[test]
fn an_existing_folder_is_refused_and_nothing_in_it_is_touched() {
    let out = Folder::new();
    let there = out.0.join("atlas-learn-mine");
    fs::create_dir_all(there.join("content")).unwrap();
    fs::write(there.join("atlas-learn.json"), "keep me").unwrap();
    assert_eq!(
        write_study(&out.0, "Mine", &[payload(&["T"], &["x"])]).unwrap_err(),
        ExportError::Exists
    );
    assert_eq!(
        fs::read_to_string(there.join("atlas-learn.json")).unwrap(),
        "keep me"
    );
    // a second export of the same name is refused too, never merged or overwritten
    write_study(&out.0, "Other", &[payload(&["T"], &["x"])]).unwrap();
    assert_eq!(
        write_study(&out.0, "Other", &[payload(&["T"], &["y"])]).unwrap_err(),
        ExportError::Exists
    );
}

#[test]
fn a_file_with_the_name_of_the_folder_is_not_replaced() {
    let out = Folder::new();
    fs::write(out.0.join("atlas-learn-mine"), "a file").unwrap();
    assert_eq!(
        write_study(&out.0, "Mine", &[payload(&["T"], &["x"])]).unwrap_err(),
        ExportError::Exists
    );
    assert_eq!(
        fs::read_to_string(out.0.join("atlas-learn-mine")).unwrap(),
        "a file"
    );
}

#[test]
fn nothing_is_written_over_the_limits_of_a_study() {
    let out = Folder::new();
    assert_eq!(
        write_study(&out.0, "Empty", &[]).unwrap_err(),
        ExportError::Empty
    );
    let many: Vec<Payload> = (0..201)
        .map(|n| payload(&["T"], &[&format!("k{n}")]))
        .collect();
    assert_eq!(
        write_study(&out.0, "Many", &many).unwrap_err(),
        ExportError::TooManyFiles
    );
    let big_body = "x".repeat(19_000);
    let items: Vec<_> = (0..300)
        .map(|n| json!({ "type": "note", "key": format!("n{n}"), "title": "t", "body": big_body }))
        .collect();
    let big = format::parse(&json!({ "version": 1, "topic": ["T"], "items": items }).to_string());
    // 300 notes of 19 KB is over the 5 MB a file may have
    if let Ok(big) = big {
        assert_eq!(
            write_study(&out.0, "Big", &[big]).unwrap_err(),
            ExportError::TooBig
        );
    }
    assert!(out.names().is_empty(), "{:?}", out.names());
}

#[test]
fn a_folder_that_is_not_usable_is_refused() {
    let out = Folder::new();
    let ok = [payload(&["T"], &["x"])];
    assert_eq!(
        write_study(&out.0.join("missing"), "A", &ok).unwrap_err(),
        ExportError::Folder
    );
    assert_eq!(
        write_study(Path::new("relative/path"), "A", &ok).unwrap_err(),
        ExportError::Folder
    );
    assert!(out.names().is_empty());
}

#[test]
fn every_error_has_a_code_and_a_message() {
    let all = [
        ExportError::Empty,
        ExportError::TooManyFiles,
        ExportError::TooBig,
        ExportError::Exists,
        ExportError::Folder,
    ];
    let mut codes: Vec<_> = all.iter().map(|e| e.code()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), all.len());
    assert!(codes.iter().all(|c| c.starts_with("export_")));
    assert!(all.iter().all(|e| !e.to_string().is_empty()));
}
