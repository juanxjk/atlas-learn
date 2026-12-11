// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod links;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use atlas_core::challenges::{ChallengeSummary, ChallengeTests, ChallengeView};
use atlas_core::exam::{Exam, ExamResult};
use atlas_core::format::Item;
use atlas_core::location::{self, Listed, Mode, Resolved, Target, Warning};
use atlas_core::profiles::{self, ProfileList, ProfileStats, Profiles, Session};
use atlas_core::study::{Feedback, ListedItem, Prompt, Topic};
use atlas_core::topics::MergeReport;
use atlas_core::{Db, ImportOptions, ImportReport};
use atlas_runner::judge::{self, Case, Limits, Report, Task};
use atlas_runner::{Language, Outcome, process};
use links::Link;
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

const AGENT_PROMPT: &str = include_str!("../../../../prompts/agent-system-prompt.txt");
const CHALLENGE_PROMPT: &str = include_str!("../../../../prompts/challenge-system-prompt.txt");

/// The open session, or why the data could not be opened. The window starts either
/// way, so the reason can be shown.
struct App(Result<Mutex<Session>, String>);

impl App {
    fn session(&self) -> Reply<MutexGuard<'_, Session>> {
        match &self.0 {
            // Every write is a transaction, so a poisoned lock leaves the data consistent.
            Ok(session) => Ok(session.lock().unwrap_or_else(|e| e.into_inner())),
            Err(reason) => Err(Failure {
                message: format!("Atlas Learn could not open your data: {reason}"),
                details: Vec::new(),
                code: "open_data",
                params: BTreeMap::from([("reason", reason.clone())]),
            }),
        }
    }

    /// Runs `action` on the data of `profile`, refusing if another one is open.
    fn with<T>(
        &self,
        profile: &str,
        action: impl FnOnce(&mut Db) -> atlas_core::Result<T>,
    ) -> Reply<T> {
        Ok(action(self.session()?.db(profile)?)?)
    }
}

/// The stop flag of the script now running, if any. Separate from the database lock.
#[derive(Default)]
struct Runner(Mutex<Option<Arc<AtomicBool>>>);

impl Runner {
    fn current(&self) -> MutexGuard<'_, Option<Arc<AtomicBool>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs `work` off the UI thread. One script at a time, and `stop_script` ends it.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path, &AtomicBool) -> T + Send + 'static,
    ) -> Reply<T> {
        let program = std::env::current_exe().map_err(|e| fail("other", &e.to_string()))?;
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut current = self.current();
            if current.is_some() {
                return Err(fail("script_busy", "a script is already running"));
            }
            *current = Some(stop.clone());
        }
        let result = tauri::async_runtime::spawn_blocking(move || work(&program, &stop)).await;
        *self.current() = None;
        result.map_err(|_| fail("runner_failed", "the script runner failed"))
    }
}

fn fail(code: &'static str, message: &str) -> Failure {
    Failure {
        message: message.into(),
        details: Vec::new(),
        code,
        params: BTreeMap::new(),
    }
}

/// What the interface receives for a refused action. `code` and `params` let it write the message in the
/// reader's language; `message` is the English text, shown when the code is unknown to it.
#[derive(Serialize)]
struct Failure {
    message: String,
    details: Vec<String>,
    code: &'static str,
    params: BTreeMap<&'static str, String>,
}

impl From<atlas_core::Error> for Failure {
    fn from(e: atlas_core::Error) -> Self {
        Failure {
            message: e.to_string(),
            details: e.details(),
            code: e.code(),
            params: e.params().into_iter().collect(),
        }
    }
}

// Database commands are `command(async)`, so a slow one never freezes the window.
type Reply<T> = Result<T, Failure>;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[tauri::command(async)]
fn profiles(app: State<App>) -> Reply<ProfileList> {
    Ok(app.session()?.list()?)
}

#[tauri::command(async)]
fn profile_stats(app: State<App>) -> Reply<Vec<ProfileStats>> {
    // The lock is released at the end of this line, so counting blocks no other command.
    let files = app.session()?.files()?;
    Ok(profiles::stats(files))
}

#[tauri::command(async)]
fn create_profile(app: State<App>, name: String) -> Reply<String> {
    Ok(app.session()?.create(&name)?)
}

#[tauri::command(async)]
fn rename_profile(app: State<App>, id: String, name: String) -> Reply<()> {
    Ok(app.session()?.rename(&id, &name)?)
}

#[tauri::command(async)]
fn switch_profile(app: State<App>, id: String) -> Reply<()> {
    Ok(app.session()?.switch(&id, now())?)
}

#[tauri::command(async)]
fn topics(app: State<App>, profile: String) -> Reply<Vec<Topic>> {
    app.with(&profile, |db| db.topics(now()))
}

#[tauri::command(async)]
fn create_topic(app: State<App>, profile: String, parent: Option<i64>, name: String) -> Reply<i64> {
    app.with(&profile, |db| db.create_topic(parent, &name))
}

#[tauri::command(async)]
fn rename_topic(app: State<App>, profile: String, id: i64, name: String) -> Reply<()> {
    app.with(&profile, |db| db.rename_topic(id, &name))
}

#[tauri::command(async)]
fn move_topic(app: State<App>, profile: String, id: i64, parent: Option<i64>) -> Reply<()> {
    app.with(&profile, |db| db.move_topic(id, parent))
}

#[tauri::command(async)]
fn merge_topic(app: State<App>, profile: String, source: i64, target: i64) -> Reply<MergeReport> {
    app.with(&profile, |db| db.merge_topic(source, target, now()))
}

#[tauri::command(async)]
fn delete_topic(
    app: State<App>,
    profile: String,
    id: i64,
    destination: Option<i64>,
) -> Reply<MergeReport> {
    app.with(&profile, |db| db.delete_topic(id, destination, now()))
}

#[tauri::command(async)]
fn items(app: State<App>, profile: String, topic: i64) -> Reply<Vec<ListedItem>> {
    app.with(&profile, |db| db.listed_items(topic))
}

#[tauri::command(async)]
fn drill(app: State<App>, profile: String, topic: i64) -> Reply<Vec<Prompt>> {
    app.with(&profile, |db| db.drill(topic, now()))
}

#[tauri::command(async)]
fn answer_card(app: State<App>, profile: String, id: i64, remembered: bool, ms: i64) -> Reply<()> {
    app.with(&profile, |db| db.answer_card(id, remembered, ms, now()))
}

#[tauri::command(async)]
fn answer_choice(
    app: State<App>,
    profile: String,
    id: i64,
    chosen: usize,
    guessed: bool,
    ms: i64,
) -> Reply<Feedback> {
    app.with(&profile, |db| {
        db.answer_choice(id, chosen, guessed, ms, now())
    })
}

#[tauri::command(async)]
fn start_exam(app: State<App>, profile: String, topics: Vec<i64>, count: usize) -> Reply<Exam> {
    app.with(&profile, |db| db.start_exam(&topics, count, now()))
}

#[tauri::command(async)]
fn submit_exam(
    app: State<App>,
    profile: String,
    exam: i64,
    answers: Vec<Option<usize>>,
) -> Reply<ExamResult> {
    app.with(&profile, |db| db.submit_exam(exam, &answers, now()))
}

#[tauri::command(async)]
fn import_content(
    app: State<App>,
    profile: String,
    json: String,
    options: ImportOptions,
) -> Reply<ImportReport> {
    app.with(&profile, |db| db.import(&json, "app", options, now()))
}

#[tauri::command(async)]
fn create_note(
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
fn update_note(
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
fn create_drawing(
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
fn import_excalidraw(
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
fn drawing(app: State<App>, profile: String, id: i64) -> Reply<atlas_core::notes::StoredDrawing> {
    app.with(&profile, |db| db.drawing(id))
}

#[tauri::command(async)]
fn update_drawing(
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

#[tauri::command(async)]
fn update_item(app: State<App>, profile: String, id: i64, revision: i64, item: Item) -> Reply<i64> {
    app.with(&profile, |db| db.update_item(id, revision, item, now()))
}

/// Runs only on the user's request, in a child process, never on the UI thread.
#[tauri::command]
async fn run_script(
    runner: State<'_, Runner>,
    language: Language,
    source: String,
) -> Result<Outcome, Failure> {
    runner
        .run(move |program, stop| process::run(program, language, &source, process::TIMEOUT, stop))
        .await
}

#[tauri::command(async)]
fn challenges(app: State<App>, profile: String) -> Reply<Vec<ChallengeSummary>> {
    app.with(&profile, |db| db.challenges())
}

#[tauri::command(async)]
fn challenge(app: State<App>, profile: String, id: i64) -> Reply<ChallengeView> {
    app.with(&profile, |db| db.challenge(id))
}

#[tauri::command(async)]
fn add_example_challenges(app: State<App>, profile: String) -> Reply<usize> {
    app.with(&profile, |db| db.add_example_challenges(now()))
}

#[derive(Serialize)]
struct ChallengeRun {
    #[serde(flatten)]
    report: Report,
    /// Why a submitted attempt could not be saved.
    unsaved: Option<String>,
}

/// Checks a solution, only when the user presses Run or Submit. Run tries the examples;
/// Submit tries every test and records the attempt. The database is not locked while
/// the code runs.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn run_challenge(
    app: State<'_, App>,
    runner: State<'_, Runner>,
    profile: String,
    id: i64,
    revision: i64,
    language: Language,
    source: String,
    submit: bool,
) -> Result<ChallengeRun, Failure> {
    let ChallengeTests {
        function,
        any_order,
        tests,
        ..
    } = app.with(&profile, |db| db.challenge_tests(id, revision))?;
    let task = Task {
        language,
        source,
        function,
        any_order,
        cases: tests
            .into_iter()
            .filter(|t| submit || !t.hidden)
            .map(|t| Case {
                args: t.args,
                expected: t.expected,
                hidden: t.hidden,
            })
            .collect(),
    };
    let (report, stopped) = runner
        .run(move |program, stop| {
            let report = judge::judge(program, &task, Limits::default(), stop);
            (report, stop.load(Ordering::Relaxed))
        })
        .await?;
    let mut unsaved = None;
    if submit && !stopped {
        let passed = report.all_passed();
        let ms = report.total_ms.round() as i64;
        unsaved = app
            .with(&profile, |db| {
                db.record_attempt(id, revision, passed, ms, now())
            })
            .err()
            .map(|e| e.message);
    }
    Ok(ChallengeRun { report, unsaved })
}

#[tauri::command]
fn stop_script(runner: State<Runner>) {
    if let Some(stop) = runner.current().as_ref() {
        stop.store(true, Ordering::Relaxed);
    }
}

/// Opens one of the app's own links in the system browser, on the user's click.
#[tauri::command(async)]
fn open_link(link: Link) -> Reply<()> {
    open::that_detached(link.url()).map_err(|_| Failure {
        message: "Could not open the browser. Copy the address instead.".into(),
        details: Vec::new(),
        code: "browser",
        params: BTreeMap::new(),
    })
}

#[tauri::command]
fn agent_prompt() -> &'static str {
    AGENT_PROMPT
}

#[tauri::command]
fn challenge_prompt() -> &'static str {
    CHALLENGE_PROMPT
}

/// Where the data was opened from, and where the choice is saved.
struct Where(Resolved);

/// What the settings screen shows about the data folder.
#[derive(Serialize)]
struct DataFolder {
    folder: String,
    default_folder: String,
    custom: bool,
    /// `ATLAS_LEARN_DB` decides, so a choice has no effect.
    env: bool,
    warning: Option<Warning>,
}

fn folder_of(main: &Path) -> String {
    main.parent().unwrap_or(main).to_string_lossy().into_owned()
}

#[tauri::command]
fn data_folder(place: State<Where>) -> DataFolder {
    DataFolder {
        folder: folder_of(&place.0.main),
        default_folder: location::default_folder()
            .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
        custom: place.0.custom,
        env: place.0.env,
        warning: place.0.warning.clone(),
    }
}

/// Asks the system for a folder. `title` is the dialog's title, in the interface language.
#[tauri::command]
async fn pick_data_folder(app: AppHandle, title: String) -> Option<String> {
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

/// What the folder holds, so the interface can offer to move the data. Refuses one that cannot be used.
#[tauri::command(async)]
fn check_data_folder(folder: String) -> Reply<Target> {
    let folder = location::validate_folder(Path::new(&folder))?;
    Ok(location::check_target(&folder)?)
}

/// While `ATLAS_LEARN_DB` decides, a choice would only be saved and then ignored.
fn refuse_env(place: &Resolved) -> Reply<()> {
    if place.env {
        return Err(atlas_core::Error::Rejected(
            "the ATLAS_LEARN_DB variable decides the data folder, so it cannot be changed here"
                .into(),
        )
        .into());
    }
    Ok(())
}

/// Saves the choice. The data is copied at the next start, so nothing written until then is lost.
#[tauri::command(async)]
fn set_data_folder(place: State<Where>, folder: String, move_data: bool) -> Reply<()> {
    refuse_env(&place.0)?;
    let config =
        location::config_file().ok_or_else(|| fail("other", "no config folder on this system"))?;
    let mode = if move_data { Mode::Move } else { Mode::Use };
    Ok(location::choose(
        &config,
        Path::new(&folder),
        &place.0.main,
        mode,
    )?)
}

/// The folders the app knows, most recent first. The default folder is not in the list.
#[tauri::command(async)]
fn data_folders() -> Reply<Vec<Listed>> {
    let config =
        location::config_file().ok_or_else(|| fail("other", "no config folder on this system"))?;
    Ok(location::list(&config)?)
}

/// Makes a listed folder the one that opens next.
#[tauri::command(async)]
fn open_data_folder(place: State<Where>, id: String) -> Reply<()> {
    refuse_env(&place.0)?;
    let config =
        location::config_file().ok_or_else(|| fail("other", "no config folder on this system"))?;
    Ok(location::open_vault(&config, &id)?)
}

/// Takes a folder off the list. Nothing in it is touched.
#[tauri::command(async)]
fn forget_data_folder(place: State<Where>, id: String) -> Reply<()> {
    refuse_env(&place.0)?;
    let config =
        location::config_file().ok_or_else(|| fail("other", "no config folder on this system"))?;
    Ok(location::forget(&config, &id)?)
}

#[tauri::command(async)]
fn use_default_data_folder(place: State<Where>) -> Reply<()> {
    refuse_env(&place.0)?;
    let config =
        location::config_file().ok_or_else(|| fail("other", "no config folder on this system"))?;
    Ok(location::use_default(&config)?)
}

#[tauri::command]
fn restart_app(app: AppHandle) {
    app.restart();
}

fn open(place: &Resolved) -> Result<Session, Box<dyn std::error::Error>> {
    Ok(Session::start(Profiles::new(place.main.clone())?, now())?)
}

fn main() {
    // The same program is the script runner: it must not open the database or a window.
    if std::env::args().nth(1).as_deref() == Some(process::ARGUMENT) {
        process::child_main();
        return;
    }
    let config = location::config_file();
    let place = location::resolve(config.as_deref()).unwrap_or_else(|e| Resolved {
        main: PathBuf::new(),
        custom: false,
        env: false,
        warning: Some(Warning {
            reason: "unusable",
            message: e.to_string(),
        }),
    });
    let session = open(&place).map(Mutex::new).map_err(|e| e.to_string());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Where(place))
        .manage(App(session))
        .manage(Runner::default())
        .invoke_handler(tauri::generate_handler![
            data_folder,
            data_folders,
            open_data_folder,
            forget_data_folder,
            pick_data_folder,
            check_data_folder,
            set_data_folder,
            use_default_data_folder,
            restart_app,
            profiles,
            profile_stats,
            create_profile,
            rename_profile,
            switch_profile,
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
            create_drawing,
            import_excalidraw,
            drawing,
            update_drawing,
            update_item,
            run_script,
            stop_script,
            challenges,
            challenge,
            add_example_challenges,
            run_challenge,
            agent_prompt,
            challenge_prompt,
            open_link
        ])
        .run(tauri::generate_context!())
        .expect("could not start Atlas Learn");
}
