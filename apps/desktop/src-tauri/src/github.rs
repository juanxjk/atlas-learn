//! Importing a study from a public GitHub repository, in two steps.
//!
//! `github_preview` downloads and checks the study in Rust and keeps it here, then returns what is
//! in it. `github_import` takes only the token of that preview, so the window can only import what it
//! was shown. Nothing about the user is sent anywhere, and nothing is saved before the second step.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use atlas_core::export::Limits;
use atlas_core::format::MAX_ITEMS;
use atlas_github::archive::Study;
use atlas_github::{ExportError, FetchError, Https, Summary};
use serde::Serialize;

use crate::{App, Failure, Reply, now};

impl From<FetchError> for Failure {
    fn from(e: FetchError) -> Self {
        Failure {
            message: e.to_string(),
            details: Vec::new(),
            code: e.code(),
            params: e.params().into_iter().collect(),
        }
    }
}

impl From<ExportError> for Failure {
    fn from(e: ExportError) -> Self {
        Failure {
            message: e.to_string(),
            details: Vec::new(),
            code: e.code(),
            params: BTreeMap::new(),
        }
    }
}

/// The one study that was previewed and not yet imported. A new preview, a cancel and a finished
/// import each drop it.
#[derive(Default)]
pub struct Preview(Mutex<Option<Held>>);

struct Held {
    token: String,
    study: Study,
}

impl Preview {
    fn held(&self) -> MutexGuard<'_, Option<Held>> {
        // Only a token and a study live here, so a poisoned lock leaves nothing inconsistent.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn put(&self, study: Study) -> String {
        let token = atlas_github::new_token();
        *self.held() = Some(Held {
            token: token.clone(),
            study,
        });
        token
    }

    fn clear(&self) {
        *self.held() = None;
    }

    /// Runs `action` on the study of this token. The study is dropped only if it succeeds, so a failed
    /// import can be tried again without downloading again.
    fn with<T>(
        &self,
        token: &str,
        action: impl FnOnce(&Study) -> atlas_core::Result<T>,
    ) -> Reply<T> {
        let mut held = self.held();
        let study = match held.as_ref() {
            Some(h) if h.token == token => &h.study,
            _ => return Err(gone()),
        };
        let value = action(study)?;
        *held = None;
        Ok(value)
    }
}

fn gone() -> Failure {
    Failure {
        message: "this preview is no longer available; paste the link again".into(),
        details: Vec::new(),
        code: "preview_gone",
        params: BTreeMap::new(),
    }
}

/// What the window shows before anything is saved.
#[derive(Serialize)]
pub struct Previewed {
    token: String,
    /// `owner/repo`, rebuilt from the checked link.
    repo: String,
    #[serde(flatten)]
    summary: Summary,
}

#[derive(Serialize)]
pub struct Imported {
    id: String,
    name: String,
}

/// Downloads the repository behind a link, checks it, and keeps it for [`import`]. Saves nothing and
/// does not use the open profile, so it takes no lock on the data.
pub fn preview(held: &Preview, link: &str) -> Reply<Previewed> {
    let fetched = atlas_github::fetch(&Https::new(), link)?;
    let summary = atlas_github::check(&fetched.study)?;
    let token = held.put(fetched.study);
    Ok(Previewed {
        token,
        repo: fetched.repo,
        summary,
    })
}

/// Makes the previewed study a new profile. The open profile is not changed and not switched.
pub fn import(app: &App, held: &Preview, token: &str) -> Reply<Imported> {
    // The lock is released at the end of this line: the import takes as long as it takes.
    let store = app.session()?.store();
    let profile = held.with(token, |study| atlas_github::import(&store, study, now()))?;
    Ok(Imported {
        id: profile.id,
        name: profile.name,
    })
}

/// Forgets the previewed study.
pub fn cancel(held: &Preview) {
    held.clear();
}

/// What was written, for the window to tell the user.
#[derive(Serialize)]
pub struct Exported {
    folder: String,
    files: usize,
    items: usize,
}

/// A file of a shared study stays well under the import limit of 5 MB.
const EXPORT_FILE_BYTES: usize = 4_000_000;

/// Writes the content of the open `profile` as a repository folder inside `parent`, which the
/// caller got from the system's folder dialog. Only content goes: no history, and nothing that came
/// with the app. The data is read under the session lock and the files are written after it.
pub fn export(app: &App, profile: &str, parent: &Path) -> Reply<Exported> {
    let payloads = app.with(profile, |db| {
        db.export_payloads(Limits {
            max_items: MAX_ITEMS,
            max_bytes: EXPORT_FILE_BYTES,
        })
    })?;
    let name = app
        .session()?
        .list()?
        .profiles
        .into_iter()
        .find(|p| p.id == profile)
        .map(|p| p.name)
        .unwrap_or_default();
    crate::channel().refuse_other(parent)?;
    if let Ok(real) = std::fs::canonicalize(parent) {
        crate::channel().refuse_other(&real)?;
    }
    let written = atlas_github::write_study(parent, &name, &payloads)?;
    Ok(Exported {
        // Windows adds the \\?\ form to a canonical path; it means nothing to the user.
        folder: {
            let shown = written.folder.to_string_lossy().into_owned();
            shown
                .strip_prefix(r"\\?\")
                .map(str::to_owned)
                .unwrap_or(shown)
        },
        files: written.files,
        items: written.items,
    })
}

#[cfg(test)]
#[path = "../tests/unit/github.rs"]
mod tests;
