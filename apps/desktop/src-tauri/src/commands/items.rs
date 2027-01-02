//! The items of a topic: listing them, and writing notes, cards and questions.

use atlas_core::format::Item;
use atlas_core::study::ListedItem;
use tauri::State;

use crate::{App, Reply, now};

#[tauri::command(async)]
pub fn items(app: State<App>, profile: String, topic: i64) -> Reply<Vec<ListedItem>> {
    app.with(&profile, |db| db.listed_items(topic))
}

#[tauri::command(async)]
pub fn set_learned(app: State<App>, profile: String, ids: Vec<i64>, learned: bool) -> Reply<()> {
    app.with(&profile, |db| db.set_learned(&ids, learned, now()))
}

#[tauri::command(async)]
pub fn create_note(
    app: State<App>,
    profile: String,
    topic: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Reply<i64> {
    app.with(&profile, |db| {
        db.create_note(topic, &title, &body, tags, now())
    })
}

#[tauri::command(async)]
pub fn update_note(
    app: State<App>,
    profile: String,
    id: i64,
    revision: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Reply<i64> {
    app.with(&profile, |db| {
        db.update_note(id, revision, &title, &body, tags, now())
    })
}

#[tauri::command(async)]
pub fn update_item(
    app: State<App>,
    profile: String,
    id: i64,
    revision: i64,
    item: Item,
) -> Reply<i64> {
    app.with(&profile, |db| db.update_item(id, revision, item, now()))
}

#[tauri::command(async)]
pub fn create_item(app: State<App>, profile: String, topic: i64, item: Item) -> Reply<i64> {
    app.with(&profile, |db| db.create_item(topic, item, now()))
}
