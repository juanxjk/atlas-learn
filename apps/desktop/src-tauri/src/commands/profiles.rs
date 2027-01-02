//! Profiles: the list, opening, creating and renaming them, and picking a folder.

use std::path::Path;

use atlas_core::profiles::{self, ProfileList, ProfileStats};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::{App, Reply, now};

#[tauri::command(async)]
pub fn profiles(app: State<App>) -> Reply<ProfileList> {
    Ok(app.session()?.list()?)
}

#[tauri::command(async)]
pub fn profile_stats(app: State<App>) -> Reply<Vec<ProfileStats>> {
    // The lock is released at the end of this line, so counting blocks no other command.
    let files = app.session()?.files()?;
    Ok(profiles::stats(files))
}

#[tauri::command(async)]
pub fn create_profile(app: State<App>, name: String, folder: Option<String>) -> Reply<String> {
    let session = app.session()?;
    Ok(match folder {
        Some(folder) => session.create_in(&name, Path::new(&folder))?,
        None => session.create(&name)?,
    })
}

/// Lists a folder that already holds a profile.
#[tauri::command(async)]
pub fn add_profile_folder(app: State<App>, folder: String) -> Reply<String> {
    Ok(app.session()?.add_folder(Path::new(&folder))?)
}

/// The profile that opens at start.
#[tauri::command(async)]
pub fn set_default_profile(app: State<App>, id: String) -> Reply<()> {
    Ok(app.session()?.set_default(&id)?)
}

/// Takes a profile off the list. Its files are never touched.
#[tauri::command(async)]
pub fn forget_profile(app: State<App>, id: String) -> Reply<()> {
    Ok(app.session()?.forget(&id)?)
}

#[tauri::command(async)]
pub fn rename_profile(app: State<App>, id: String, name: String) -> Reply<()> {
    Ok(app.session()?.rename(&id, &name)?)
}

#[tauri::command(async)]
pub fn switch_profile(app: State<App>, id: String) -> Reply<()> {
    Ok(app.session()?.switch(&id, now())?)
}

/// Asks the system for a folder. `title` is the dialog's title, in the interface language.
#[tauri::command]
pub async fn pick_folder(app: AppHandle, title: String) -> Option<String> {
    let title: String = title
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect();
    app.dialog()
        .file()
        .set_title(title)
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}
