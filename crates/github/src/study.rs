//! Checking a downloaded study, and turning it into a new profile.
//!
//! Every file goes through the same validation as any import. The study is first imported into a
//! throwaway in-memory database, so nothing is saved until the user has seen what is in it.

use std::collections::BTreeSet;

use atlas_core::format::{self, Item};
use atlas_core::profiles::{Profile, Profiles};
use atlas_core::{Db, Error, ImportOptions, Result};
use serde::Serialize;

use crate::archive::{Manifest, Study};

/// The `source` every item of a study is stored with. It is fixed text, never built from the owner
/// or the repository, and it is not `seed`, so a challenge from a study is not "shipped" and keeps
/// the read-the-code gate.
pub const SOURCE: &str = "github";

/// Topic paths named in a summary; the rest is only counted.
const MAX_TOPICS_SHOWN: usize = 50;
/// Problems listed in total when files do not follow the format.
const MAX_DETAILS: usize = 30;

const OPTIONS: ImportOptions = ImportOptions {
    create_topics: true,
    update_existing: false,
};

/// What the user is shown before saving.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub name: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub files: usize,
    /// Topic paths, joined with ` / `, sorted, at most 50.
    pub topics: Vec<String>,
    pub topics_total: usize,
    pub items: usize,
    pub notes: usize,
    pub cards: usize,
    pub questions: usize,
    pub challenges: usize,
    pub code_files: usize,
    pub drawings: usize,
}

/// Validates every file and does a trial import in memory. Fails with the problems of the files that
/// do not follow the format, or with the usual error if the files do not fit together (for example a
/// key used twice in one topic).
pub fn check(study: &Study) -> Result<Summary> {
    let mut summary = summary_of(&study.manifest, study.files.len());
    let mut topics = BTreeSet::new();
    let mut details = Vec::new();
    let mut parsed = 0;
    for file in &study.files {
        match format::parse(&file.json) {
            Ok(payload) => {
                parsed += 1;
                topics.insert(payload.topic.join(" / "));
                for item in &payload.items {
                    summary.items += 1;
                    match item {
                        Item::Note { .. } => summary.notes += 1,
                        Item::Card { .. } => summary.cards += 1,
                        Item::MultipleChoice { .. } => summary.questions += 1,
                        Item::Challenge { .. } => summary.challenges += 1,
                        Item::Code { .. } => summary.code_files += 1,
                        Item::Drawing { .. } => summary.drawings += 1,
                    }
                }
            }
            Err(Error::Invalid(lines)) => {
                for line in lines {
                    if details.len() < MAX_DETAILS {
                        details.push(format!("{}: {line}", file.path));
                    }
                }
            }
            Err(Error::NewerFormat(_)) => {
                return Err(Error::Rejected(
                    "this study was made by a newer version of Atlas Learn".into(),
                ));
            }
            Err(other) => return Err(other),
        }
    }
    if parsed != study.files.len() {
        return Err(Error::Invalid(details));
    }
    let mut trial = Db::in_memory()?;
    fill(&mut trial, study, 0)?;
    summary.topics_total = topics.len();
    summary.topics = topics.into_iter().take(MAX_TOPICS_SHOWN).collect();
    Ok(summary)
}

/// Makes a new profile from the study. It is filled before it is listed: if any file fails, nothing
/// is listed and nothing is left behind. The open profile is not touched.
pub fn import(store: &Profiles, study: &Study, now: i64) -> Result<Profile> {
    store.create_filled(&study.manifest.name, |db| fill(db, study, now))
}

fn fill(db: &mut Db, study: &Study, now: i64) -> Result<()> {
    for file in &study.files {
        db.import(&file.json, SOURCE, OPTIONS, now)?;
    }
    Ok(())
}

fn summary_of(manifest: &Manifest, files: usize) -> Summary {
    Summary {
        name: manifest.name.clone(),
        description: manifest.description.clone(),
        language: manifest.language.clone(),
        files,
        topics: Vec::new(),
        topics_total: 0,
        items: 0,
        notes: 0,
        cards: 0,
        questions: 0,
        challenges: 0,
        code_files: 0,
        drawings: 0,
    }
}
