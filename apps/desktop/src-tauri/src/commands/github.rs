//! Studies shared through GitHub. The work is in `github.rs` beside `main.rs`.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::{App, Reply, fail, github};

/// Downloads a public GitHub repository and checks it, without saving anything.
#[tauri::command(async)]
pub fn github_preview(held: State<github::Preview>, link: String) -> Reply<github::Previewed> {
    github::preview(&held, &link)
}

/// Makes the study that was just previewed a new profile.
#[tauri::command(async)]
pub fn github_import(
    app: State<App>,
    held: State<github::Preview>,
    token: String,
) -> Reply<github::Imported> {
    github::import(&app, &held, &token)
}

/// Forgets the study that was previewed. Not on the main thread: an import in progress holds the study.
#[tauri::command(async)]
pub fn github_cancel(held: State<github::Preview>) {
    github::cancel(&held);
}

/// Writes the open profile's own content as a repository folder, inside a folder the user picks in the
/// system dialog. `None` if the dialog was cancelled. The window sends no path: it cannot make this
/// write anywhere it chooses.
#[tauri::command]
pub async fn export_study(
    app: AppHandle,
    profile: String,
    title: String,
) -> Reply<Option<github::Exported>> {
    let title: String = title
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect();
    let Some(parent) = app
        .dialog()
        .file()
        .set_title(title)
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        github::export(&app.state::<App>(), &profile, &parent).map(Some)
    })
    .await
    .unwrap_or_else(|_| Err(fail("rejected", "the export did not finish")))
}
