//! The Trash.

use atlas_core::trash::{Destination, Restored, TrashEntry};
use tauri::State;

use crate::{App, Reply, now};

#[tauri::command(async)]
pub fn trash_item(app: State<App>, profile: String, id: i64) -> Reply<i64> {
    app.with(&profile, |db| db.trash_item(id, now()))
}

#[tauri::command(async)]
pub fn trash_topic(app: State<App>, profile: String, id: i64) -> Reply<i64> {
    app.with(&profile, |db| db.trash_topic(id, now()))
}

#[tauri::command(async)]
pub fn restore_entry(
    app: State<App>,
    profile: String,
    entry: i64,
    destination: Destination,
) -> Reply<Restored> {
    app.with(&profile, |db| db.restore_entry(entry, destination, now()))
}

#[tauri::command(async)]
pub fn list_trash(app: State<App>, profile: String) -> Reply<Vec<TrashEntry>> {
    app.with(&profile, |db| db.list_trash())
}

#[tauri::command(async)]
pub fn purge_entries(app: State<App>, profile: String, entries: Vec<i64>) -> Reply<Vec<i64>> {
    app.with(&profile, |db| db.purge_entries(&entries))
}
