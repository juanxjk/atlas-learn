// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use atlas_core::exam::{Exam, ExamResult};
use atlas_core::study::{Feedback, Prompt, StoredItem, Topic};
use atlas_core::topics::MergeReport;
use atlas_core::{Db, ImportOptions, ImportReport};
use atlas_runner::{Language, Outcome, process};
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

/// The stop flag of the script now running, if any. Separate from the database lock.
#[derive(Default)]
struct Runner(Mutex<Option<Arc<AtomicBool>>>);

impl Runner {
    fn current(&self) -> MutexGuard<'_, Option<Arc<AtomicBool>>> {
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
fn create_topic(app: State<App>, parent: Option<i64>, name: String) -> Reply<i64> {
    Ok(app.db().create_topic(parent, &name)?)
}

#[tauri::command]
fn rename_topic(app: State<App>, id: i64, name: String) -> Reply<()> {
    Ok(app.db().rename_topic(id, &name)?)
}

#[tauri::command]
fn move_topic(app: State<App>, id: i64, parent: Option<i64>) -> Reply<()> {
    Ok(app.db().move_topic(id, parent)?)
}

#[tauri::command]
fn merge_topic(app: State<App>, source: i64, target: i64) -> Reply<MergeReport> {
    Ok(app.db().merge_topic(source, target, now())?)
}

#[tauri::command]
fn delete_topic(app: State<App>, id: i64, destination: Option<i64>) -> Reply<MergeReport> {
    Ok(app.db().delete_topic(id, destination, now())?)
}

#[tauri::command]
fn items(app: State<App>, topic: i64) -> Reply<Vec<StoredItem>> {
    Ok(app.db().items(topic)?)
}

#[tauri::command]
fn drill(app: State<App>, topic: i64) -> Reply<Vec<Prompt>> {
    Ok(app.db().drill(topic, now())?)
}

#[tauri::command]
fn answer_card(app: State<App>, id: i64, remembered: bool, ms: i64) -> Reply<()> {
    Ok(app.db().answer_card(id, remembered, ms, now())?)
}

#[tauri::command]
fn answer_choice(
    app: State<App>,
    id: i64,
    chosen: usize,
    guessed: bool,
    ms: i64,
) -> Reply<Feedback> {
    Ok(app.db().answer_choice(id, chosen, guessed, ms, now())?)
}

#[tauri::command]
fn start_exam(app: State<App>, topics: Vec<i64>, count: usize) -> Reply<Exam> {
    Ok(app.db().start_exam(&topics, count, now())?)
}

#[tauri::command]
fn submit_exam(app: State<App>, exam: i64, answers: Vec<Option<usize>>) -> Reply<ExamResult> {
    Ok(app.db().submit_exam(exam, &answers, now())?)
}

#[tauri::command]
fn import_content(app: State<App>, json: String, options: ImportOptions) -> Reply<ImportReport> {
    Ok(app.db().import(&json, "app", options, now())?)
}

#[tauri::command]
fn create_note(
    app: State<App>,
    topic: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Reply<i64> {
    Ok(app.db().create_note(topic, &title, &body, tags, now())?)
}

#[tauri::command]
fn update_note(
    app: State<App>,
    id: i64,
    revision: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Reply<i64> {
    Ok(app
        .db()
        .update_note(id, revision, &title, &body, tags, now())?)
}

/// Runs only on the user's request, in a child process, never on the UI thread.
#[tauri::command]
async fn run_script(
    runner: State<'_, Runner>,
    language: Language,
    source: String,
) -> Result<Outcome, Failure> {
    let fail = |message: &str| Failure {
        message: message.into(),
        details: Vec::new(),
    };
    let program = std::env::current_exe().map_err(|e| fail(&e.to_string()))?;
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut current = runner.current();
        if current.is_some() {
            return Err(fail("a script is already running"));
        }
        *current = Some(stop.clone());
    }
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        process::run(&program, language, &source, process::TIMEOUT, &stop)
    })
    .await;
    *runner.current() = None;
    outcome.map_err(|_| fail("the script runner failed"))
}

#[tauri::command]
fn stop_script(runner: State<Runner>) {
    if let Some(stop) = runner.current().as_ref() {
        stop.store(true, Ordering::Relaxed);
    }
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
    // The same program is the script runner: it must not open the database or a window.
    if std::env::args().nth(1).as_deref() == Some(process::ARGUMENT) {
        process::child_main();
        return;
    }
    let db = open().expect("could not open the database");
    tauri::Builder::default()
        .manage(App(Mutex::new(db)))
        .manage(Runner::default())
        .invoke_handler(tauri::generate_handler![
            topics,
            create_topic,
            rename_topic,
            move_topic,
            merge_topic,
            delete_topic,
            items,
            drill,
            answer_card,
            answer_choice,
            start_exam,
            submit_exam,
            import_content,
            create_note,
            update_note,
            run_script,
            stop_script,
            agent_prompt
        ])
        .run(tauri::generate_context!())
        .expect("could not start Atlas Learn");
}
