//! Writing a study as a repository folder, ready to be published on GitHub.
//!
//! The folder is new: nothing is ever overwritten. Every file name is built from `a-z`, `0-9` and
//! `-` only, never from text the user typed as it stands.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use atlas_core::folders::validate_folder;
use atlas_core::format::Payload;
use serde::Serialize;

use crate::archive::{MAX_FILE_BYTES, MAX_STUDY_FILES, MAX_TOTAL_BYTES};

/// Characters of a slug in a file name.
const MAX_SLUG: usize = 40;
/// Characters of the profile name in the manifest, as for any profile name.
const MAX_NAME: usize = atlas_core::profiles::MAX_NAME;
const MANIFEST: &str = "atlas-learn.json";
const CONTENT: &str = "content";

/// Why a study could not be written. `code` is a stable name for the interface to translate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// The profile has no content of its own to share.
    Empty,
    TooManyFiles,
    TooBig,
    /// A folder with the name of the study is already there.
    Exists,
    /// The folder to write in is not usable, or a file could not be written.
    Folder,
}

impl ExportError {
    pub fn code(&self) -> &'static str {
        match self {
            ExportError::Empty => "export_empty",
            ExportError::TooManyFiles => "export_too_many_files",
            ExportError::TooBig => "export_too_big",
            ExportError::Exists => "export_exists",
            ExportError::Folder => "export_folder",
        }
    }
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ExportError::Empty => "there is no content of your own to share in this profile",
            ExportError::TooManyFiles => "the content would need more files than a study may have",
            ExportError::TooBig => "the content is bigger than a study may be",
            ExportError::Exists => "a folder with this name is already there",
            ExportError::Folder => "the study could not be written in that folder",
        })
    }
}

impl std::error::Error for ExportError {}

/// What was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The new folder.
    pub folder: PathBuf,
    pub files: usize,
    pub items: usize,
}

#[derive(Serialize)]
struct ManifestOut<'a> {
    version: u32,
    name: &'a str,
}

/// Writes `payloads` as a study in a new folder named after `name`, inside `parent`.
///
/// The limits of a study are checked first, so a study that could not be imported again is never
/// written. If anything fails while writing, the folder made here is removed.
pub fn write_study(
    parent: &Path,
    name: &str,
    payloads: &[Payload],
) -> Result<Written, ExportError> {
    if payloads.is_empty() {
        return Err(ExportError::Empty);
    }
    if payloads.len() > MAX_STUDY_FILES {
        return Err(ExportError::TooManyFiles);
    }
    let mut files = Vec::with_capacity(payloads.len());
    let mut total = 0usize;
    for (n, payload) in payloads.iter().enumerate() {
        let mut text = serde_json::to_string_pretty(payload).map_err(|_| ExportError::Folder)?;
        text.push('\n');
        total += text.len();
        if text.len() > MAX_FILE_BYTES || total > MAX_TOTAL_BYTES {
            return Err(ExportError::TooBig);
        }
        let slug = slug(&payload.topic.join("-"), "topic");
        files.push((format!("{:03}-{slug}.json", n + 1), text));
    }
    let manifest = {
        let mut text = serde_json::to_string_pretty(&ManifestOut {
            version: 1,
            name: &manifest_name(name),
        })
        .map_err(|_| ExportError::Folder)?;
        text.push('\n');
        text
    };

    let parent = validate_folder(parent).map_err(|_| ExportError::Folder)?;
    let target = parent.join(format!("atlas-learn-{}", slug(name, "profile")));
    match fs::create_dir(&target) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(ExportError::Exists),
        Err(_) => return Err(ExportError::Folder),
    }
    let written = (|| -> std::io::Result<()> {
        fs::create_dir(target.join(CONTENT))?;
        create(&target.join(MANIFEST), &manifest)?;
        for (file, text) in &files {
            create(&target.join(CONTENT).join(file), text)?;
        }
        Ok(())
    })();
    if written.is_err() {
        // The folder was made just now, by this call, and holds only what this call wrote.
        let _ = fs::remove_dir_all(&target);
        return Err(ExportError::Folder);
    }
    Ok(Written {
        folder: target,
        files: files.len(),
        items: payloads.iter().map(|p| p.items.len()).sum(),
    })
}

/// Writes a file that must not exist yet.
fn create(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(text.as_bytes())
}

/// `a-z`, `0-9` and single `-` only, at most `MAX_SLUG` characters; `fallback` when nothing is left.
fn slug(text: &str, fallback: &str) -> String {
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

/// The profile name as a study name: one line, no hidden characters, within the length of a name.
fn manifest_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !atlas_core::format::invisible(*c))
        .take(MAX_NAME)
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        "Study".to_string()
    } else {
        clean.to_string()
    }
}
