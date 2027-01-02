//! The topic tree.

use atlas_core::study::Topic;
use atlas_core::topics::{Direction, MergeReport};
use tauri::State;

use crate::{App, Reply, now};

#[tauri::command(async)]
pub fn topics(app: State<App>, profile: String) -> Reply<Vec<Topic>> {
    app.with(&profile, |db| db.topics(now()))
}

#[tauri::command(async)]
pub fn create_topic(
    app: State<App>,
    profile: String,
    parent: Option<i64>,
    name: String,
) -> Reply<i64> {
    app.with(&profile, |db| db.create_topic(parent, &name))
}

#[tauri::command(async)]
pub fn rename_topic(app: State<App>, profile: String, id: i64, name: String) -> Reply<()> {
    app.with(&profile, |db| db.rename_topic(id, &name))
}

#[tauri::command(async)]
pub fn move_topic(app: State<App>, profile: String, id: i64, parent: Option<i64>) -> Reply<()> {
    app.with(&profile, |db| db.move_topic(id, parent))
}

#[tauri::command(async)]
pub fn reorder_topic(app: State<App>, profile: String, id: i64, direction: Direction) -> Reply<()> {
    app.with(&profile, |db| db.reorder_topic(id, direction))
}

#[tauri::command(async)]
pub fn merge_topic(
    app: State<App>,
    profile: String,
    source: i64,
    target: i64,
) -> Reply<MergeReport> {
    app.with(&profile, |db| db.merge_topic(source, target, now()))
}

#[tauri::command(async)]
pub fn delete_topic(
    app: State<App>,
    profile: String,
    id: i64,
    destination: Option<i64>,
) -> Reply<MergeReport> {
    app.with(&profile, |db| db.delete_topic(id, destination, now()))
}
