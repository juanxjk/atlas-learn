//! Reading a study out of the zip GitHub makes for a repository.
//!
//! The zip is untrusted. It is read from memory: nothing is ever written to disk. Only the manifest
//! and the content `*.json` files are decompressed, and the bytes are counted as they come out,
//! never taken from the sizes the zip declares.

use std::collections::HashSet;
use std::io::{Cursor, Read};

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use zip::{CompressionMethod, ZipArchive};

/// Entries in the zip; more refuses the repository.
pub const MAX_ENTRIES: usize = 2_000;
/// Content files in a study.
pub const MAX_STUDY_FILES: usize = 200;
/// Bytes of one content file, the same limit as any import.
pub const MAX_FILE_BYTES: usize = atlas_core::format::MAX_PAYLOAD_BYTES;
/// Decompressed bytes of all the content files together.
pub const MAX_TOTAL_BYTES: usize = 50_000_000;
const MAX_NAME_BYTES: usize = 300;
/// Folders below the content folder.
const MAX_DEPTH: usize = 4;
const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_DESCRIPTION: usize = 500;
const MAX_LANGUAGE: usize = 20;
const MAX_CONTENT_PATH: usize = 100;
const MANIFEST: &str = "atlas-learn.json";
const DEFAULT_CONTENT: &str = "content";

/// Why a repository's zip was refused. `code` is a stable name for the interface to translate;
/// `path` and `field` fill in the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    NotZip,
    TooManyEntries,
    UnsafeEntry(String),
    Encrypted,
    Unsupported,
    Collision(String),
    MoreThanOneRoot,
    NoManifest,
    Manifest(&'static str),
    NewerVersion,
    Empty,
    TooManyFiles,
    FileTooBig(String),
    TooBig,
    NotText(String),
}

impl ArchiveError {
    pub fn code(&self) -> &'static str {
        match self {
            ArchiveError::NotZip => "archive_not_zip",
            ArchiveError::TooManyEntries => "archive_too_many_entries",
            ArchiveError::UnsafeEntry(_) => "archive_unsafe_entry",
            ArchiveError::Encrypted => "archive_encrypted",
            ArchiveError::Unsupported => "archive_unsupported",
            ArchiveError::Collision(_) => "archive_collision",
            ArchiveError::MoreThanOneRoot => "archive_more_than_one_root",
            ArchiveError::NoManifest => "archive_no_manifest",
            ArchiveError::Manifest(_) => "archive_manifest",
            ArchiveError::NewerVersion => "archive_newer_version",
            ArchiveError::Empty => "archive_empty",
            ArchiveError::TooManyFiles => "archive_too_many_files",
            ArchiveError::FileTooBig(_) => "archive_file_too_big",
            ArchiveError::TooBig => "archive_too_big",
            ArchiveError::NotText(_) => "archive_not_text",
        }
    }

    /// The values a translated message puts into its text: a path or the manifest field.
    pub fn params(&self) -> Vec<(&'static str, String)> {
        match self {
            ArchiveError::UnsafeEntry(path)
            | ArchiveError::Collision(path)
            | ArchiveError::FileTooBig(path)
            | ArchiveError::NotText(path) => vec![("path", path.clone())],
            ArchiveError::Manifest(field) => vec![("field", (*field).to_string())],
            _ => Vec::new(),
        }
    }
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArchiveError::NotZip => write!(f, "the download is not a readable zip"),
            ArchiveError::TooManyEntries => {
                write!(f, "the repository has more than {MAX_ENTRIES} files")
            }
            ArchiveError::UnsafeEntry(path) => write!(f, "the zip has an unsafe entry: {path}"),
            ArchiveError::Encrypted => write!(f, "the zip has an encrypted entry"),
            ArchiveError::Unsupported => {
                write!(f, "the zip uses a compression that is not supported")
            }
            ArchiveError::Collision(path) => {
                write!(f, "two files in the zip have the same name: {path}")
            }
            ArchiveError::MoreThanOneRoot => write!(f, "the zip is not one repository folder"),
            ArchiveError::NoManifest => write!(f, "the repository has no {MANIFEST}"),
            ArchiveError::Manifest(field) => write!(f, "{MANIFEST} is not valid: {field}"),
            ArchiveError::NewerVersion => {
                write!(f, "this study was made by a newer version of Atlas Learn")
            }
            ArchiveError::Empty => write!(f, "the study has no content files"),
            ArchiveError::TooManyFiles => {
                write!(f, "the study has more than {MAX_STUDY_FILES} content files")
            }
            ArchiveError::FileTooBig(path) => write!(f, "a content file is too big: {path}"),
            ArchiveError::TooBig => write!(f, "the content is bigger than {MAX_TOTAL_BYTES} bytes"),
            ArchiveError::NotText(path) => write!(f, "a content file is not text: {path}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

/// What `atlas-learn.json` says about the study.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub description: Option<String>,
    pub language: Option<String>,
    /// The folder of the content files, relative to the repository.
    pub content: String,
}

/// One content file: the path below the repository, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyFile {
    pub path: String,
    pub json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Study {
    pub manifest: Manifest,
    pub files: Vec<StudyFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    #[allow(dead_code)]
    version: u32,
    name: String,
    description: Option<String>,
    language: Option<String>,
    content: Option<String>,
}

struct Entry {
    index: usize,
    /// The path below the repository folder, in NFC.
    path: String,
}

/// Reads the manifest and the content files of a repository zip.
///
/// Only the entries that will be read are held to the strict checks (the manifest and the content
/// `*.json` files); anything else in the repository is never opened, so a stray file there does not
/// refuse the study.
pub fn read_study(zip: &[u8]) -> Result<Study, ArchiveError> {
    refuse_too_many_entries(zip)?;
    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|_| ArchiveError::NotZip)?;
    let entries = list(&mut archive)?;

    let manifest_entry = entries
        .iter()
        .find(|e| e.path == MANIFEST)
        .ok_or(ArchiveError::NoManifest)?;
    let mut seen = HashSet::new();
    check(&mut archive, manifest_entry, &mut seen)?;
    let manifest = manifest(&read(
        &mut archive,
        manifest_entry.index,
        MAX_MANIFEST_BYTES,
    )?)?;

    let prefix = format!("{}/", manifest.content);
    let mut selected: Vec<&Entry> = entries
        .iter()
        .filter(|e| {
            e.path.strip_prefix(&prefix).is_some_and(|rest| {
                rest.ends_with(".json") && rest.matches('/').count() <= MAX_DEPTH
            })
        })
        .collect();
    selected.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    if selected.is_empty() {
        return Err(ArchiveError::Empty);
    }
    if selected.len() > MAX_STUDY_FILES {
        return Err(ArchiveError::TooManyFiles);
    }
    for entry in &selected {
        check(&mut archive, entry, &mut seen)?;
    }

    let mut files = Vec::with_capacity(selected.len());
    let mut total = 0usize;
    for entry in selected {
        let bytes = read(&mut archive, entry.index, MAX_FILE_BYTES).map_err(|e| match e {
            ArchiveError::TooBig => ArchiveError::FileTooBig(entry.path.clone()),
            other => other,
        })?;
        total += bytes.len();
        if total > MAX_TOTAL_BYTES {
            return Err(ArchiveError::TooBig);
        }
        let text =
            String::from_utf8(bytes).map_err(|_| ArchiveError::NotText(entry.path.clone()))?;
        files.push(StudyFile {
            path: entry.path.clone(),
            json: text.strip_prefix('\u{feff}').unwrap_or(&text).to_string(),
        });
    }
    Ok(Study { manifest, files })
}

/// Refuses a zip that says it has more than `MAX_ENTRIES` entries, from the end-of-central-directory
/// record alone, before the zip library builds its table of all of them.
fn refuse_too_many_entries(zip: &[u8]) -> Result<(), ArchiveError> {
    const SIGNATURE: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
    const RECORD: usize = 22;
    let tail = &zip[zip.len().saturating_sub(RECORD + usize::from(u16::MAX))..];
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
        if total == u16::MAX || usize::from(total) > MAX_ENTRIES {
            return Err(ArchiveError::TooManyEntries);
        }
        return Ok(());
    }
    Ok(())
}

/// The files of the zip below its single root folder, by name only: nothing is decompressed and
/// nothing is judged yet beyond the root. Entries whose name is not text are left out, since they
/// can never be the manifest or a content file.
fn list(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<Vec<Entry>, ArchiveError> {
    let mut root: Option<String> = None;
    let mut out = Vec::new();
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|_| ArchiveError::NotZip)?;
        let Ok(raw) = file.name() else { continue };
        let name: String = raw.nfc().collect();
        let (first, rest) = name.split_once('/').ok_or(ArchiveError::MoreThanOneRoot)?;
        if first.is_empty() {
            return Err(ArchiveError::UnsafeEntry(shown(&name)));
        }
        match &root {
            None => root = Some(first.to_string()),
            Some(known) if known == first => {}
            Some(_) => return Err(ArchiveError::MoreThanOneRoot),
        }
        if !rest.is_empty() && !file.is_dir() {
            out.push(Entry {
                index,
                path: rest.to_string(),
            });
        }
    }
    Ok(out)
}

/// The strict checks, for an entry that will be read: a safe name, not a link, not encrypted, a
/// compression that is supported, and a name nobody else has once case and normalization are ignored.
fn check(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    entry: &Entry,
    seen: &mut HashSet<String>,
) -> Result<(), ArchiveError> {
    let file = archive
        .by_index_raw(entry.index)
        .map_err(|_| ArchiveError::NotZip)?;
    let raw = file
        .name()
        .map(|name| name.into_owned())
        .map_err(|_| ArchiveError::UnsafeEntry("(unreadable name)".into()))?;
    let unsafe_name = entry.path.len() > MAX_NAME_BYTES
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
        return Err(ArchiveError::UnsafeEntry(shown(&raw)));
    }
    if file.encrypted() {
        return Err(ArchiveError::Encrypted);
    }
    if !matches!(
        file.compression(),
        CompressionMethod::Stored | CompressionMethod::Deflated
    ) {
        return Err(ArchiveError::Unsupported);
    }
    if !seen.insert(entry.path.to_lowercase()) {
        return Err(ArchiveError::Collision(shown(&entry.path)));
    }
    Ok(())
}

/// A name for a message: cut short, with controls and invisible characters made visible.
fn shown(name: &str) -> String {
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

/// Decompresses one entry, counting the bytes that come out. More than `limit` is `TooBig`.
fn read(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    index: usize,
    limit: usize,
) -> Result<Vec<u8>, ArchiveError> {
    let file = archive.by_index(index).map_err(|_| ArchiveError::NotZip)?;
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ArchiveError::NotZip)?;
    if bytes.len() > limit {
        return Err(ArchiveError::TooBig);
    }
    Ok(bytes)
}

fn manifest(bytes: &[u8]) -> Result<Manifest, ArchiveError> {
    let bad = ArchiveError::Manifest;
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| bad("json"))?;
    match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(1) => {}
        Some(n) if n > 1 => return Err(ArchiveError::NewerVersion),
        _ => return Err(bad("version")),
    }
    let raw: RawManifest = serde_json::from_value(value).map_err(|_| bad("fields"))?;

    let name = atlas_core::profiles::valid_name(&raw.name).map_err(|_| bad("name"))?;
    // The profile rules keep out control characters; direction marks and the like are kept out here.
    if name.chars().any(atlas_core::format::invisible) {
        return Err(bad("name"));
    }
    let description = match raw.description {
        Some(text) => {
            let text = text.trim().to_string();
            if text.chars().count() > MAX_DESCRIPTION
                || text.chars().any(|c| {
                    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                        || atlas_core::format::invisible(c)
                })
            {
                return Err(bad("description"));
            }
            (!text.is_empty()).then_some(text)
        }
        None => None,
    };
    let language = match raw.language {
        Some(tag) => {
            if tag.is_empty()
                || tag.len() > MAX_LANGUAGE
                || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                return Err(bad("language"));
            }
            Some(tag)
        }
        None => None,
    };
    let content = content_folder(raw.content.as_deref().unwrap_or(DEFAULT_CONTENT))
        .ok_or_else(|| bad("content"))?;
    Ok(Manifest {
        name,
        description,
        language,
        content,
    })
}

/// A relative folder inside the repository: no `.`, `..`, empty parts, backslashes or hidden
/// characters. A trailing `/` is allowed and dropped. Returned in NFC.
fn content_folder(folder: &str) -> Option<String> {
    let folder = folder.strip_suffix('/').unwrap_or(folder);
    if folder.is_empty()
        || folder.len() > MAX_CONTENT_PATH
        || folder.contains('\\')
        || folder
            .chars()
            .any(|c| c.is_control() || atlas_core::format::invisible(c))
        || folder
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
    {
        return None;
    }
    Some(folder.nfc().collect())
}
