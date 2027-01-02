//! Drawings.

use tauri::State;

use crate::{App, Reply, now};

#[tauri::command(async)]
pub fn create_drawing(
    app: State<App>,
    profile: String,
    topic: i64,
    title: String,
    scene: String,
) -> Reply<i64> {
    app.with(&profile, |db| {
        db.create_drawing(topic, &title, &scene, now())
    })
}

#[tauri::command(async)]
pub fn import_excalidraw(
    app: State<App>,
    profile: String,
    topic: i64,
    title: String,
    file: String,
) -> Reply<i64> {
    app.with(&profile, |db| {
        db.import_excalidraw(topic, &title, &file, now())
    })
}

#[tauri::command(async)]
pub fn drawing(
    app: State<App>,
    profile: String,
    id: i64,
) -> Reply<atlas_core::items::StoredDrawing> {
    app.with(&profile, |db| db.drawing(id))
}

#[tauri::command(async)]
pub fn update_drawing(
    app: State<App>,
    profile: String,
    id: i64,
    revision: i64,
    title: String,
    scene: String,
) -> Reply<i64> {
    app.with(&profile, |db| {
        db.update_drawing(id, revision, &title, &scene, now())
    })
}
