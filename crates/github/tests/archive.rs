use std::io::Write;

use atlas_github::archive::{MAX_ENTRIES, MAX_FILE_BYTES, MAX_STUDY_FILES, MAX_TOTAL_BYTES};
use atlas_github::{ArchiveError, read_study};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

const MANIFEST: &str = r#"{ "version": 1, "name": "Calculus basics" }"#;
const PAYLOAD: &str = r#"{ "version": 1, "topic": ["A"], "items": [] }"#;

fn options(method: CompressionMethod) -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(method)
}

fn zip_with(entries: &[(&str, &[u8])], method: CompressionMethod) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        zip.start_file(*name, options(method)).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    zip_with(entries, CompressionMethod::Stored)
}

fn study(entries: &[(&str, &[u8])]) -> Result<atlas_github::Study, ArchiveError> {
    read_study(&stored(entries))
}

#[test]
fn a_study_is_read_below_the_root_folder_in_path_order() {
    let found = study(&[
        ("repo-main/atlas-learn.json", MANIFEST.as_bytes()),
        ("repo-main/content/b.json", PAYLOAD.as_bytes()),
        ("repo-main/content/a/z.json", PAYLOAD.as_bytes()),
        ("repo-main/content/a.json", PAYLOAD.as_bytes()),
        ("repo-main/README.md", b"hello"),
        ("repo-main/content/notes.txt", b"ignored"),
        ("repo-main/other/x.json", b"not read"),
    ])
    .unwrap();
    assert_eq!(found.manifest.name, "Calculus basics");
    assert_eq!(found.manifest.content, "content");
    let paths: Vec<_> = found.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        ["content/a.json", "content/a/z.json", "content/b.json"]
    );
    assert_eq!(found.files[0].json, PAYLOAD);
}

#[test]
fn deflated_entries_are_read_too() {
    let big = format!(r#"{{ "version": 1, "pad": "{}" }}"#, "x".repeat(10_000));
    let bytes = zip_with(
        &[
            ("r/atlas-learn.json", MANIFEST.as_bytes()),
            ("r/content/a.json", big.as_bytes()),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(read_study(&bytes).unwrap().files[0].json, big);
}

#[test]
fn the_manifest_fields_are_checked() {
    let full = r#"{ "version": 1, "name": " Física ", "description": "Two\r\nlines\tend", "language": "pt-BR", "content": "study/" }"#;
    let found = study(&[
        ("r/atlas-learn.json", full.as_bytes()),
        ("r/study/a.json", PAYLOAD.as_bytes()),
    ])
    .unwrap();
    assert_eq!(found.manifest.name, "Física");
    assert_eq!(
        found.manifest.description.as_deref(),
        Some("Two\r\nlines\tend")
    );
    assert_eq!(found.manifest.language.as_deref(), Some("pt-BR"));
    assert_eq!(found.manifest.content, "study");
}

fn manifest_refused(manifest: &str) -> ArchiveError {
    study(&[
        ("r/atlas-learn.json", manifest.as_bytes()),
        ("r/content/a.json", PAYLOAD.as_bytes()),
    ])
    .unwrap_err()
}

#[test]
fn bad_manifests_are_refused_with_the_field() {
    let long = "n".repeat(41);
    let cases = [
        (r#"{ "version": 1 }"#.to_string(), "fields"),
        (r#"{ "version": 1, "name": 5 }"#.to_string(), "fields"),
        (r#"{ "version": 1, "name": "" }"#.to_string(), "name"),
        (format!(r#"{{ "version": 1, "name": "{long}" }}"#), "name"),
        (r#"{ "version": 1, "name": "a\nb" }"#.to_string(), "name"),
        (
            r#"{ "version": 1, "name": "a\u202eb" }"#.to_string(),
            "name",
        ),
        (
            r#"{ "version": 1, "name": "a", "description": "x\u202ey" }"#.to_string(),
            "description",
        ),
        (
            r#"{ "version": 1, "name": "a", "description": "x\u0007" }"#.to_string(),
            "description",
        ),
        (
            format!(
                r#"{{ "version": 1, "name": "a", "description": "{}" }}"#,
                "d".repeat(501)
            ),
            "description",
        ),
        (
            r#"{ "version": 1, "name": "a", "language": "en us" }"#.to_string(),
            "language",
        ),
        (
            r#"{ "version": 1, "name": "a", "language": "" }"#.to_string(),
            "language",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": "." }"#.to_string(),
            "content",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": ".." }"#.to_string(),
            "content",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": "../x" }"#.to_string(),
            "content",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": "/x" }"#.to_string(),
            "content",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": "a//b" }"#.to_string(),
            "content",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": "a\\b" }"#.to_string(),
            "content",
        ),
        (
            r#"{ "version": 1, "name": "a", "content": "" }"#.to_string(),
            "content",
        ),
        (r#"{ "version": 0, "name": "a" }"#.to_string(), "version"),
        (r#"{ "name": "a" }"#.to_string(), "version"),
        ("not json".to_string(), "json"),
    ];
    for (manifest, field) in cases {
        assert_eq!(
            manifest_refused(&manifest),
            ArchiveError::Manifest(field),
            "{manifest}"
        );
    }
}

#[test]
fn a_newer_manifest_version_says_so() {
    assert_eq!(
        manifest_refused(r#"{ "version": 2, "name": "a" }"#),
        ArchiveError::NewerVersion
    );
}

#[test]
fn an_added_manifest_field_is_named_and_may_be_from_a_newer_version() {
    let error = manifest_refused(r#"{ "version": 1, "name": "a", "license": "CC0" }"#);
    assert_eq!(error, ArchiveError::UnknownField("license".into()));
    assert!(error.to_string().contains("newer version"));
}

#[test]
fn every_known_manifest_field_is_read() {
    let manifest = r#"{ "version": 1, "name": "a", "description": "d", "language": "en", "content": "content" }"#;
    assert!(
        study(&[
            ("r/atlas-learn.json", manifest.as_bytes()),
            ("r/content/a.json", PAYLOAD.as_bytes())
        ])
        .is_ok()
    );
}

#[test]
fn a_missing_manifest_or_content_is_refused() {
    assert_eq!(
        study(&[("r/content/a.json", PAYLOAD.as_bytes())]).unwrap_err(),
        ArchiveError::NoManifest
    );
    assert_eq!(
        study(&[
            ("r/atlas-learn.json", MANIFEST.as_bytes()),
            ("r/README.md", b"x")
        ])
        .unwrap_err(),
        ArchiveError::Empty
    );
    // the manifest must be at the top of the repository
    assert_eq!(
        study(&[("r/sub/atlas-learn.json", MANIFEST.as_bytes())]).unwrap_err(),
        ArchiveError::NoManifest
    );
}

#[test]
fn more_than_one_root_or_a_file_outside_it_is_refused() {
    assert_eq!(
        study(&[
            ("a/atlas-learn.json", MANIFEST.as_bytes()),
            ("b/content/x.json", b"{}")
        ])
        .unwrap_err(),
        ArchiveError::MoreThanOneRoot
    );
    assert_eq!(
        study(&[("atlas-learn.json", MANIFEST.as_bytes())]).unwrap_err(),
        ArchiveError::MoreThanOneRoot
    );
}

#[test]
fn unsafe_names_of_files_that_would_be_read_are_refused() {
    for name in [
        "r/content/../evil.json",
        "r/content/a\\b.json",
        "r/content/a\u{202e}.json",
        "r/content/a\u{0007}.json",
        "r/content/a//b.json",
    ] {
        let found = study(&[("r/atlas-learn.json", MANIFEST.as_bytes()), (name, b"{}")]);
        assert!(
            matches!(found, Err(ArchiveError::UnsafeEntry(_))),
            "{name:?}: {found:?}"
        );
    }
    let long = format!("r/content/{}.json", "n".repeat(300));
    assert!(matches!(
        study(&[("r/atlas-learn.json", MANIFEST.as_bytes()), (&long, b"{}")]),
        Err(ArchiveError::UnsafeEntry(_))
    ));
    // a name that starts with a slash has no root folder
    assert!(matches!(
        study(&[
            ("r/atlas-learn.json", MANIFEST.as_bytes()),
            ("/abs/x.json", b"{}")
        ]),
        Err(ArchiveError::UnsafeEntry(_))
    ));
}

#[test]
fn the_name_in_the_message_does_not_carry_the_hidden_characters() {
    let found = study(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a\u{202e}b.json", b"{}"),
    ]);
    let Err(ArchiveError::UnsafeEntry(shown)) = found else {
        panic!("{found:?}")
    };
    assert!(!shown.contains('\u{202e}'), "{shown:?}");
    assert!(shown.contains('\u{fffd}'));
}

#[test]
fn odd_entries_that_are_never_read_do_not_refuse_the_study() {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = options(CompressionMethod::Stored);
    for (name, body) in [
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a.json", PAYLOAD.as_bytes()),
        ("r/README.md", b"one"),
        ("r/readme.md", b"two"),
        ("r/images/a\\b.png", b"x"),
        ("r/docs/../x.md", b"x"),
    ] {
        zip.start_file(name, stored).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.add_symlink("r/link", "/etc/passwd", stored).unwrap();
    let long = format!("r/{}", "n".repeat(400));
    zip.start_file(long.as_str(), stored).unwrap();
    let found = read_study(&zip.finish().unwrap().into_inner()).unwrap();
    assert_eq!(found.files.len(), 1);
}

#[test]
fn the_entry_count_in_the_end_record_is_judged_before_the_zip_is_parsed() {
    let bytes = stored(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a.json", PAYLOAD.as_bytes()),
    ]);
    let end = bytes
        .windows(4)
        .rposition(|w| w == [0x50, 0x4b, 0x05, 0x06])
        .unwrap();
    for count in [(MAX_ENTRIES + 1) as u16, u16::MAX] {
        let mut lying = bytes.clone();
        lying[end + 10..end + 12].copy_from_slice(&count.to_le_bytes());
        assert_eq!(
            read_study(&lying).unwrap_err(),
            ArchiveError::TooManyEntries,
            "{count}"
        );
    }
    assert!(read_study(&bytes).is_ok());
}

#[test]
fn symbolic_links_are_refused() {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("r/atlas-learn.json", options(CompressionMethod::Stored))
        .unwrap();
    zip.write_all(MANIFEST.as_bytes()).unwrap();
    zip.add_symlink(
        "r/content/link.json",
        "/etc/passwd",
        options(CompressionMethod::Stored),
    )
    .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(matches!(
        read_study(&bytes),
        Err(ArchiveError::UnsafeEntry(_))
    ));
}

/// Changes a field of every central directory header (offset from its signature).
fn patch_central(mut bytes: Vec<u8>, offset: usize, apply: impl Fn(&mut u8)) -> Vec<u8> {
    let signature = [0x50, 0x4b, 0x01, 0x02];
    let mut at = 0;
    while at + 4 <= bytes.len() {
        if bytes[at..at + 4] == signature {
            apply(&mut bytes[at + offset]);
        }
        at += 1;
    }
    bytes
}

#[test]
fn encrypted_entries_are_refused() {
    let bytes = stored(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a.json", PAYLOAD.as_bytes()),
    ]);
    // bit 0 of the general purpose flags
    let bytes = patch_central(bytes, 8, |b| *b |= 1);
    assert_eq!(read_study(&bytes).unwrap_err(), ArchiveError::Encrypted);
}

#[test]
fn other_compression_methods_are_refused() {
    let bytes = stored(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a.json", PAYLOAD.as_bytes()),
    ]);
    // method 12 is bzip2
    let bytes = patch_central(bytes, 10, |b| *b = 12);
    assert_eq!(read_study(&bytes).unwrap_err(), ArchiveError::Unsupported);
}

#[test]
fn names_that_collide_after_case_folding_or_normalising_are_refused() {
    for (a, b) in [
        ("r/content/A.json", "r/content/a.json"),
        ("r/content/\u{e9}.json", "r/content/e\u{301}.json"),
    ] {
        let found = study(&[
            ("r/atlas-learn.json", MANIFEST.as_bytes()),
            (a, b"{}"),
            (b, b"{}"),
        ]);
        assert!(
            matches!(found, Err(ArchiveError::Collision(_))),
            "{a} {b}: {found:?}"
        );
    }
}

#[test]
fn depth_is_limited_below_the_content_folder() {
    let ok = "r/content/a/b/c/d/x.json";
    let deep = "r/content/a/b/c/d/e/x.json";
    let found = study(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        (ok, PAYLOAD.as_bytes()),
        (deep, PAYLOAD.as_bytes()),
    ])
    .unwrap();
    assert_eq!(found.files.len(), 1);
    assert_eq!(found.files[0].path, "content/a/b/c/d/x.json");
}

#[test]
fn too_many_entries_or_files_are_refused() {
    let names: Vec<String> = (0..MAX_ENTRIES + 1)
        .map(|i| format!("r/f{i}.txt"))
        .collect();
    let mut entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b""[..])).collect();
    entries.push(("r/atlas-learn.json", MANIFEST.as_bytes()));
    assert_eq!(study(&entries).unwrap_err(), ArchiveError::TooManyEntries);

    let names: Vec<String> = (0..MAX_STUDY_FILES + 1)
        .map(|i| format!("r/content/{i:04}.json"))
        .collect();
    let mut entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|n| (n.as_str(), PAYLOAD.as_bytes()))
        .collect();
    entries.push(("r/atlas-learn.json", MANIFEST.as_bytes()));
    assert_eq!(study(&entries).unwrap_err(), ArchiveError::TooManyFiles);
    entries.remove(0);
    assert!(study(&entries).is_ok());
}

#[test]
fn a_small_zip_that_inflates_past_the_file_limit_is_refused() {
    // 5 MB and a byte of zeros is a few kilobytes in the zip.
    let big = vec![b' '; MAX_FILE_BYTES + 1];
    let bytes = zip_with(
        &[
            ("r/atlas-learn.json", MANIFEST.as_bytes()),
            ("r/content/big.json", &big),
        ],
        CompressionMethod::Deflated,
    );
    assert!(
        bytes.len() < 100_000,
        "the bomb should be small: {}",
        bytes.len()
    );
    assert_eq!(
        read_study(&bytes).unwrap_err(),
        ArchiveError::FileTooBig("content/big.json".into())
    );
    // exactly at the limit is fine here: it is the import that judges the content
    let at = vec![b' '; MAX_FILE_BYTES];
    let bytes = zip_with(
        &[
            ("r/atlas-learn.json", MANIFEST.as_bytes()),
            ("r/content/big.json", &at),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(
        read_study(&bytes).unwrap().files[0].json.len(),
        MAX_FILE_BYTES
    );
}

#[test]
fn the_total_is_limited_too() {
    let each = vec![b' '; MAX_FILE_BYTES];
    let names: Vec<String> = (0..MAX_TOTAL_BYTES / MAX_FILE_BYTES + 1)
        .map(|i| format!("r/content/{i:02}.json"))
        .collect();
    let mut entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|n| (n.as_str(), each.as_slice()))
        .collect();
    entries.push(("r/atlas-learn.json", MANIFEST.as_bytes()));
    let bytes = zip_with(&entries, CompressionMethod::Deflated);
    assert_eq!(read_study(&bytes).unwrap_err(), ArchiveError::TooBig);
}

#[test]
fn a_content_file_that_is_not_text_is_refused_and_a_byte_order_mark_is_dropped() {
    let found = study(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a.json", &[0xff, 0xfe, 0x00]),
    ]);
    assert_eq!(
        found.unwrap_err(),
        ArchiveError::NotText("content/a.json".into())
    );
    let with_bom = format!("\u{feff}{PAYLOAD}");
    let found = study(&[
        ("r/atlas-learn.json", MANIFEST.as_bytes()),
        ("r/content/a.json", with_bom.as_bytes()),
    ])
    .unwrap();
    assert_eq!(found.files[0].json, PAYLOAD);
}

#[test]
fn text_that_is_not_a_zip_is_refused() {
    assert_eq!(
        read_study(b"<html>404</html>").unwrap_err(),
        ArchiveError::NotZip
    );
    assert_eq!(read_study(b"").unwrap_err(), ArchiveError::NotZip);
}

#[test]
fn every_error_has_a_code_and_a_message_without_the_manifest_text() {
    let errors = [
        ArchiveError::NotZip,
        ArchiveError::TooManyEntries,
        ArchiveError::UnsafeEntry("p".into()),
        ArchiveError::Encrypted,
        ArchiveError::Unsupported,
        ArchiveError::Collision("p".into()),
        ArchiveError::MoreThanOneRoot,
        ArchiveError::NoManifest,
        ArchiveError::Manifest("name"),
        ArchiveError::NewerVersion,
        ArchiveError::Empty,
        ArchiveError::TooManyFiles,
        ArchiveError::FileTooBig("p".into()),
        ArchiveError::TooBig,
        ArchiveError::NotText("p".into()),
    ];
    let mut codes: Vec<_> = errors.iter().map(|e| e.code()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), errors.len());
    assert!(codes.iter().all(|c| c.starts_with("archive_")));
}
