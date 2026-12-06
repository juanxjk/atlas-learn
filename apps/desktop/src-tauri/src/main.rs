// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use atlas_core::study::{StoredItem, Topic};
use atlas_core::{Db, ImportOptions, ImportReport};
use serde::Serialize;
use tauri::State;

const AGENT_PROMPT: &str = include_str!("../../../../prompts/agent-system-prompt.txt");

struct App(Mutex<Db>);

impl App {
    fn db(&self) -> MutexGuard<'_, Db> {
        // Every write is a transaction, so a poisoned lock leaves the data consistent.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Serialize)]
struct Failure {
    message: String,
    details: Vec<String>,
}

impl From<atlas_core::Error> for Failure {
    fn from(e: atlas_core::Error) -> Self {
        Failure {
            message: e.to_string(),
            details: e.details(),
        }
    }
}

type Reply<T> = Result<T, Failure>;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[tauri::command]
fn topics(app: State<App>) -> Reply<Vec<Topic>> {
    Ok(app.db().topics(now())?)
}

#[tauri::command]
fn items(app: State<App>, topic: i64) -> Reply<Vec<StoredItem>> {
    Ok(app.db().items(topic)?)
}

#[tauri::command]
fn import_content(app: State<App>, json: String, options: ImportOptions) -> Reply<ImportReport> {
    Ok(app.db().import(&json, "app", options, now())?)
}

#[tauri::command]
fn agent_prompt() -> &'static str {
    AGENT_PROMPT
}

fn open() -> Result<Db, Box<dyn std::error::Error>> {
    let path = atlas_core::db::default_path().ok_or("no data folder on this system")?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut db = Db::open(&path)?;
    db.seed_if_empty(now())?;
    Ok(db)
}

fn main() {
    let db = open().expect("could not open the database");
    tauri::Builder::default()
        .manage(App(Mutex::new(db)))
        .invoke_handler(tauri::generate_handler![
            topics,
            items,
            import_content,
            agent_prompt
        ])
        .run(tauri::generate_context!())
        .expect("could not start Atlas Learn");
}
