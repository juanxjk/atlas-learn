//! Code items, and running a script.

use std::sync::atomic::Ordering;

use atlas_core::format::Item;
use atlas_core::items::CodeItem;
use atlas_runner::{Language, Outcome, process};
use tauri::State;

use crate::{App, Failure, Reply, Runner, now};

#[tauri::command(async)]
pub fn code_item(app: State<App>, profile: String, id: i64) -> Reply<CodeItem> {
    app.with(&profile, |db| db.code_item(id))
}

/// Whether the code in a note runs without the user saying they read it, for the revision the
/// screen shows (false when it changed since). Read only.
#[tauri::command(async)]
pub fn note_own(app: State<App>, profile: String, id: i64, revision: i64) -> Reply<bool> {
    app.with(&profile, |db| db.note_own(id, revision))
}

#[tauri::command(async)]
pub fn create_code(app: State<App>, profile: String, topic: i64, item: Item) -> Reply<i64> {
    app.with(&profile, |db| db.create_code(topic, item, now()))
}

/// Runs only on the user's request, in a child process, never on the UI thread.
#[tauri::command]
pub async fn run_script(
    runner: State<'_, Runner>,
    language: Language,
    source: String,
) -> Result<Outcome, Failure> {
    runner
        .run(move |program, stop| process::run(program, language, &source, process::TIMEOUT, stop))
        .await
}

#[tauri::command]
pub fn stop_script(runner: State<Runner>) {
    if let Some(stop) = runner.current().as_ref() {
        stop.store(true, Ordering::Relaxed);
    }
}
