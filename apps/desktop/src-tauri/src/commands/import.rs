//! Importing pasted content, and the instructions for the AI that writes it.

use atlas_core::format;
use atlas_core::import_check::ImportCheck;
use atlas_core::prompt;
use atlas_core::{ImportOptions, ImportReport};
use serde::Serialize;
use tauri::State;

use crate::{App, Failure, Reply, now};

/// A refused check: the failure, and what to tell the AI when another reply can fix it.
#[derive(Debug, Serialize)]
pub struct Refusal {
    #[serde(flatten)]
    failure: Failure,
    fix: Option<String>,
}

impl From<Failure> for Refusal {
    fn from(failure: Failure) -> Self {
        Refusal { failure, fix: None }
    }
}

#[tauri::command(async)]
pub fn import_content(
    app: State<App>,
    profile: String,
    json: String,
    options: ImportOptions,
    seal: String,
) -> Reply<ImportReport> {
    // A pasted reply may come with a code fence or words around it; `parse` still checks the JSON.
    // `seal` is of the check the user saw: an import that would now do something else is refused.
    app.with(&profile, |db| {
        let payload = format::parse(format::extract(&json)?)?;
        db.import_checked(&payload, "app", options, &seal, now())
    })
}

/// What importing the pasted text would do. It saves nothing.
#[tauri::command(async)]
pub fn import_check(
    app: State<App>,
    profile: String,
    json: String,
) -> Result<ImportCheck, Refusal> {
    let mut session = app.session()?;
    let db = session.db(&profile).map_err(Failure::from)?;
    db.check_text(&json).map_err(|error| Refusal {
        // Built now, so the copy has nothing left to wait for.
        fix: prompt::fix_for(&error, json.len()),
        failure: error.into(),
    })
}

/// The instructions an AI agent follows to write content, for the options chosen on the Import screen.
#[tauri::command]
pub fn import_prompt(options: prompt::Options) -> Reply<String> {
    Ok(prompt::build(&options)?)
}

#[cfg(test)]
#[path = "../../tests/unit/commands/import.rs"]
mod tests;
