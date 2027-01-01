// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

mod backup;
#[cfg(test)]
#[path = "../channel_rule.rs"]
mod channel_rule;
#[cfg(test)]
mod channel_rule_tests;
#[cfg(debug_assertions)]
mod dev_title;
mod github;
mod links;
#[cfg(target_os = "macos")]
mod quit;
mod video;
mod window_state;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use atlas_core::challenges::{ChallengeSummary, ChallengeTests, ChallengeView};
use atlas_core::exam::{Exam, ExamResult};
use atlas_core::format::{self, Item};
use atlas_core::highlight_cards::{HighlightCard, HighlightCards, WordsCursor, WordsPage};
use atlas_core::highlight_notes::{HighlightChange, HighlightNote};
use atlas_core::import_check::ImportCheck;
use atlas_core::location::Channel;
use atlas_core::notes::CodeItem;
use atlas_core::profiles::{self, ProfileList, ProfileStats, Profiles, Session};
use atlas_core::prompt;
use atlas_core::seed::ExampleChallenge;
use atlas_core::study::Pool;
use atlas_core::study::{Feedback, ListedItem, Prompt, Topic};
use atlas_core::topics::{Direction, MergeReport};
use atlas_core::trash::{Destination, Restored, TrashEntry};
use atlas_core::video_notes::VideoNote;
use atlas_core::{Db, ImportOptions, ImportReport};
use atlas_runner::judge::{self, Case, Limits, Report, Task};
use atlas_runner::{Language, Outcome, process};
use links::Link;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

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
        let program =
            std::env::current_exe().map_err(|e| Failure::from(atlas_core::Error::Io(e)))?;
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
#[derive(Debug, Serialize)]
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

/// A refused check: the failure, and what to tell the AI when another reply can fix it.
#[derive(Debug, Serialize)]
struct Refusal {
    #[serde(flatten)]
    failure: Failure,
    fix: Option<String>,
}

impl From<Failure> for Refusal {
    fn from(failure: Failure) -> Self {
        Refusal { failure, fix: None }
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
fn create_profile(app: State<App>, name: String, folder: Option<String>) -> Reply<String> {
    let session = app.session()?;
    Ok(match folder {
        Some(folder) => session.create_in(&name, Path::new(&folder))?,
        None => session.create(&name)?,
    })
}

/// Lists a folder that already holds a profile.
#[tauri::command(async)]
fn add_profile_folder(app: State<App>, folder: String) -> Reply<String> {
    Ok(app.session()?.add_folder(Path::new(&folder))?)
}

/// The profile that opens at start.
#[tauri::command(async)]
fn set_default_profile(app: State<App>, id: String) -> Reply<()> {
    Ok(app.session()?.set_default(&id)?)
}

/// Takes a profile off the list. Its files are never touched.
#[tauri::command(async)]
fn forget_profile(app: State<App>, id: String) -> Reply<()> {
    Ok(app.session()?.forget(&id)?)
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
fn reorder_topic(app: State<App>, profile: String, id: i64, direction: Direction) -> Reply<()> {
    app.with(&profile, |db| db.reorder_topic(id, direction))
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
fn drill(
    app: State<App>,
    profile: String,
    topic: i64,
    include_learned: bool,
) -> Reply<Vec<Prompt>> {
    app.with(&profile, |db| db.drill_with(topic, include_learned, now()))
}

#[tauri::command(async)]
fn drill_pool(app: State<App>, profile: String, topic: i64) -> Reply<Pool> {
    app.with(&profile, |db| db.drill_pool(topic, now()))
}

#[tauri::command(async)]
fn trash_item(app: State<App>, profile: String, id: i64) -> Reply<i64> {
    app.with(&profile, |db| db.trash_item(id, now()))
}

#[tauri::command(async)]
fn trash_topic(app: State<App>, profile: String, id: i64) -> Reply<i64> {
    app.with(&profile, |db| db.trash_topic(id, now()))
}

#[tauri::command(async)]
fn restore_entry(
    app: State<App>,
    profile: String,
    entry: i64,
    destination: Destination,
) -> Reply<Restored> {
    app.with(&profile, |db| db.restore_entry(entry, destination, now()))
}

#[tauri::command(async)]
fn list_trash(app: State<App>, profile: String) -> Reply<Vec<TrashEntry>> {
    app.with(&profile, |db| db.list_trash())
}

#[tauri::command(async)]
fn purge_entries(app: State<App>, profile: String, entries: Vec<i64>) -> Reply<Vec<i64>> {
    app.with(&profile, |db| db.purge_entries(&entries))
}

#[tauri::command(async)]
fn set_learned(app: State<App>, profile: String, ids: Vec<i64>, learned: bool) -> Reply<()> {
    app.with(&profile, |db| db.set_learned(&ids, learned, now()))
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
fn start_exam(
    app: State<App>,
    profile: String,
    topics: Vec<i64>,
    count: usize,
    include_learned: bool,
) -> Reply<Exam> {
    app.with(&profile, |db| {
        db.start_exam_with(&topics, count, include_learned, now())
    })
}

#[tauri::command(async)]
fn exam_pool(app: State<App>, profile: String, topics: Vec<i64>) -> Reply<Pool> {
    app.with(&profile, |db| db.exam_pool(&topics))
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
    seal: String,
) -> Reply<ImportReport> {
    // A pasted reply may come with a code fence or words around it; `parse` still checks the JSON.
    // `seal` is of the check the user saw: an import that would now do something else is refused.
    app.with(&profile, |db| {
        let payload = format::parse(format::extract(&json)?)?;
        db.import_checked(&payload, "app", options, &seal, now())
    })
}

/// What importing the pasted text would do. It saves nothing.
#[tauri::command(async)]
fn import_check(app: State<App>, profile: String, json: String) -> Result<ImportCheck, Refusal> {
    let mut session = app.session()?;
    let db = session.db(&profile).map_err(Failure::from)?;
    db.check_text(&json).map_err(|error| Refusal {
        // Built now, so the copy has nothing left to wait for.
        fix: prompt::fix_for(&error, json.len()),
        failure: error.into(),
    })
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

/// The transcript of a video in a note: the one kept, or else the one YouTube has, which is then kept. Only the video
/// id is sent, and only when none is kept.
#[tauri::command]
async fn video_transcript(
    app: AppHandle,
    profile: String,
    item_id: i64,
    video_id: String,
    lang: Option<String>,
) -> Reply<VideoNote> {
    // The network waits for up to a minute a time: it never holds a worker of the async runtime.
    tauri::async_runtime::spawn_blocking(move || {
        video::transcript(
            &app.state::<App>(),
            &app.state::<video::Fetching>(),
            &profile,
            item_id,
            &video_id,
            lang.as_deref(),
        )
    })
    .await
    .unwrap_or_else(|_| Err(fail("rejected", "the transcript did not finish")))
}

/// The title and picture of a video, to show before it plays. Only the video id is sent.
#[tauri::command]
async fn video_preview(
    site: String,
    video_id: String,
    hash: Option<String>,
) -> Reply<video::VideoPreview> {
    tauri::async_runtime::spawn_blocking(move || video::preview(&site, &video_id, hash.as_deref()))
        .await
        .unwrap_or_else(|_| Err(fail("rejected", "the preview did not finish")))
}

/// The notes of a note's highlights, kept apart from its text.
#[tauri::command(async)]
fn highlight_notes(app: State<App>, profile: String, item_id: i64) -> Reply<Vec<HighlightNote>> {
    app.with(&profile, |db| db.highlight_notes(item_id))
}

/// Writes the notes and learning statuses of some highlights of a note (an absent field stays).
#[tauri::command(async)]
fn set_highlight_notes(
    app: State<App>,
    profile: String,
    item_id: i64,
    notes: Vec<HighlightChange>,
) -> Reply<()> {
    app.with(&profile, |db| db.set_highlight_notes(item_id, &notes))
}

/// Makes a card from each highlight given, once: a highlight whose card exists is skipped.
#[tauri::command(async)]
fn create_highlight_cards(
    app: State<App>,
    profile: String,
    item_id: i64,
    cards: Vec<HighlightCard>,
) -> Reply<HighlightCards> {
    app.with(&profile, |db| {
        db.create_highlight_cards(item_id, &cards, now())
    })
}

/// The highlights of a note's stored text whose card exists, by their number in the text.
#[tauri::command(async)]
fn highlight_cards_made(app: State<App>, profile: String, item_id: i64) -> Reply<Vec<usize>> {
    app.with(&profile, |db| db.highlight_cards_made(item_id))
}

/// A page of the highlights that carry a learning status or a note, across notes.
#[tauri::command(async)]
fn highlight_words(
    app: State<App>,
    profile: String,
    topic: Option<i64>,
    after: Option<WordsCursor>,
    limit: usize,
) -> Reply<WordsPage> {
    app.with(&profile, |db| db.highlight_words(topic, after, limit))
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

#[tauri::command(async)]
fn create_item(app: State<App>, profile: String, topic: i64, item: Item) -> Reply<i64> {
    app.with(&profile, |db| db.create_item(topic, item, now()))
}

#[tauri::command(async)]
fn code_item(app: State<App>, profile: String, id: i64) -> Reply<CodeItem> {
    app.with(&profile, |db| db.code_item(id))
}

/// Whether the code in a note runs without the user saying they read it, for the revision the
/// screen shows (false when it changed since). Read only.
#[tauri::command(async)]
fn note_own(app: State<App>, profile: String, id: i64, revision: i64) -> Reply<bool> {
    app.with(&profile, |db| db.note_own(id, revision))
}

#[tauri::command(async)]
fn create_code(app: State<App>, profile: String, topic: i64, item: Item) -> Reply<i64> {
    app.with(&profile, |db| db.create_code(topic, item, now()))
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
fn example_challenges(app: State<App>, profile: String) -> Reply<Vec<ExampleChallenge>> {
    app.with(&profile, |db| db.example_challenges())
}

#[tauri::command(async)]
fn add_example_challenges(app: State<App>, profile: String, keys: Vec<String>) -> Reply<usize> {
    app.with(&profile, |db| db.add_example_challenges(&keys, now()))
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

/// Opens the page of a video whose player cannot be shown in a note (Dailymotion) in the system browser, on the user's
/// click. The window sends a site and an id; the address is built here from the checked id.
#[tauri::command(async)]
fn open_video(site: String, video_id: String) -> Reply<()> {
    let url = atlas_video::Site::parse(&site)
        .and_then(|site| atlas_video::watch_url(site, &video_id))
        .ok_or_else(|| fail("rejected", "that video cannot be opened"))?;
    open::that_detached(url).map_err(|_| Failure {
        message: "Could not open the browser. Copy the address instead.".into(),
        details: Vec::new(),
        code: "browser",
        params: BTreeMap::new(),
    })
}

/// The instructions an AI agent follows to write content, for the options chosen on the Import screen.
#[tauri::command]
fn import_prompt(options: prompt::Options) -> Reply<String> {
    Ok(prompt::build(&options)?)
}

/// Downloads a public GitHub repository and checks it, without saving anything.
#[tauri::command(async)]
fn github_preview(held: State<github::Preview>, link: String) -> Reply<github::Previewed> {
    github::preview(&held, &link)
}

/// Makes the study that was just previewed a new profile.
#[tauri::command(async)]
fn github_import(
    app: State<App>,
    held: State<github::Preview>,
    token: String,
) -> Reply<github::Imported> {
    github::import(&app, &held, &token)
}

/// Forgets the study that was previewed. Not on the main thread: an import in progress holds the study.
#[tauri::command(async)]
fn github_cancel(held: State<github::Preview>) {
    github::cancel(&held);
}

/// Writes the open profile's own content as a repository folder, inside a folder the user picks in the
/// system dialog. `None` if the dialog was cancelled. The window sends no path: it cannot make this
/// write anywhere it chooses.
#[tauri::command]
async fn export_study(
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

/// Asks the system for a folder. `title` is the dialog's title, in the interface language.
#[tauri::command]
async fn pick_folder(app: AppHandle, title: String) -> Option<String> {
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

/// The version this build shows: `M.m.p`, plus `+<commit>` for builds that are not a release.
#[tauri::command]
fn app_version() -> &'static str {
    env!("ATLAS_BUILD_VERSION")
}

/// Which kind of build this is, as `build.rs` decided.
fn channel() -> Channel {
    match env!("ATLAS_CHANNEL") {
        "released" => Channel::Released,
        _ => Channel::Development,
    }
    .effective()
}

/// The webview storage of development builds on macOS 14 or later, apart from any other store.
#[cfg(target_os = "macos")]
const DEVELOPMENT_STORE: [u8; 16] = *b"atlas-learn-dev1";

/// A development build makes its window here, to say where the webview keeps its data.
fn development_window(
    app: &AppHandle,
    mut config: tauri::utils::config::WindowConfig,
) -> tauri::Result<()> {
    config.title = "Atlas Learn Dev".into();
    let window = tauri::WebviewWindowBuilder::from_config(app, &config)?;
    // Windows and Linux: in the checkout, when there is one. macOS ignores a folder.
    #[cfg(not(target_os = "macos"))]
    let window = window.data_directory(channel().place(app.path().app_local_data_dir()?));
    #[cfg(target_os = "macos")]
    let window = window.profile_identifier(DEVELOPMENT_STORE);
    window.build()?;
    Ok(())
}

fn open() -> Result<Session, Box<dyn std::error::Error>> {
    let path = atlas_core::db::default_path(channel()).ok_or("no data folder on this system")?;
    let profiles = Profiles::new(path)?.for_channel(channel());
    Ok(Session::start(profiles, now())?)
}

/// What an AI agent needs to start the MCP server: the common `mcpServers` JSON entry. It
/// names this program with `--mcp`, so nothing else ships.
#[derive(serde::Serialize)]
struct AgentSetup {
    /// The name of the profile the agent will write to.
    profile: String,
    config: String,
}

fn agent_setup_for(
    channel: Channel,
    program: &str,
    database: Option<&str>,
    id: &str,
    name: &str,
) -> AgentSetup {
    // A development build has its own entry name, so pasting it replaces no released one.
    let (server, args) = match channel {
        Channel::Released => ("atlas-learn", vec!["--mcp", "--profile-id", id]),
        Channel::Development => (
            "atlas-learn-dev",
            vec!["--mcp", atlas_mcp::DEVELOPMENT_FLAG, "--profile-id", id],
        ),
    };
    let mut entry = serde_json::json!({ "command": program, "args": args });
    if let Some(database) = database {
        entry["env"] = serde_json::json!({ "ATLAS_LEARN_DB": database });
    }
    let config = serde_json::json!({ "mcpServers": { server: entry } });
    AgentSetup {
        profile: name.to_string(),
        config: serde_json::to_string_pretty(&config).unwrap_or_default(),
    }
}

/// The AppImage file, when this program really runs from one: `APPIMAGE` is trusted only together
/// with `APPDIR`, with this executable under it, and with `APPIMAGE` naming an existing file. Any
/// other environment is ignored, so a stray variable cannot point the command somewhere else.
fn appimage_file(
    image: Option<std::ffi::OsString>,
    dir: Option<std::ffi::OsString>,
    exe: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let image = std::path::PathBuf::from(image?);
    let dir = std::path::PathBuf::from(dir?);
    (image.is_absolute() && image.is_file() && !dir.as_os_str().is_empty() && exe.starts_with(&dir))
        .then_some(image)
}

/// The setup for the open profile. Inside an AppImage the running file is a temporary mount, so
/// the AppImage itself is named instead.
#[tauri::command(async)]
fn agent_setup(app: State<App>, profile: String) -> Reply<AgentSetup> {
    let rejected =
        |message: &str| -> Failure { atlas_core::Error::Rejected(message.to_string()).into() };
    let session = app.session()?;
    let list = session.list()?;
    let name = list
        .profiles
        .iter()
        .find(|p| p.id == profile && list.active.as_deref() == Some(p.id.as_str()))
        .map(|p| p.name.clone())
        .ok_or_else(|| rejected("that profile is not the one open"))?;
    let exe = std::env::current_exe().map_err(|e| Failure::from(atlas_core::Error::Io(e)))?;
    let program = appimage_file(
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
        &exe,
    )
    .unwrap_or(exe);
    let program = program
        .to_str()
        .ok_or_else(|| rejected("the path of this program is not valid text"))?;
    let database = std::env::var("ATLAS_LEARN_DB").ok();
    Ok(agent_setup_for(
        channel(),
        program,
        database.as_deref(),
        &profile,
        &name,
    ))
}

/// What AI agents may do in the open profile.
#[tauri::command(async)]
fn agent_access(app: State<App>, profile: String) -> Reply<atlas_core::app_db::Access> {
    let mut session = app.session()?;
    session.db(&profile)?;
    Ok(session.agents_access(&profile)?)
}

/// Switches agent reading or writing for the open profile. A missing value leaves a switch as it is.
#[tauri::command(async)]
fn set_agent_access(
    app: State<App>,
    profile: String,
    read: Option<bool>,
    write: Option<bool>,
) -> Reply<atlas_core::app_db::Access> {
    let mut session = app.session()?;
    session.db(&profile)?;
    Ok(session.set_agents_access(&profile, read, write)?)
}

/// The newest imports made by AI agents, with what each added and replaced.
#[tauri::command(async)]
fn agent_batches(app: State<App>, profile: String) -> Reply<Vec<atlas_core::undo::AgentBatch>> {
    app.with(&profile, |db| db.agent_batches())
}

/// Takes back one agent import. Work done on its items since stays, and the answer counts it.
#[tauri::command(async)]
fn undo_batch(app: State<App>, profile: String, batch: i64) -> Reply<atlas_core::undo::UndoReport> {
    app.with(&profile, |db| db.undo_batch(batch))
}

/// How often the app looks for a write made by another program (the MCP server).
const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// Tells the interface when another program has written to the open profile, so its lists
/// and counts can be read again. It never waits for the session: if a command holds it, the check
/// is made the next time round. Writes made by this app do not count.
fn watch_for_outside_writes(handle: AppHandle) {
    let mut last: Option<(String, i64)> = None;
    loop {
        std::thread::sleep(WATCH_EVERY);
        let app = handle.state::<App>();
        let Ok(session) = &app.0 else { continue };
        let seen = match session.try_lock() {
            Ok(guard) => guard.data_version(),
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().data_version(),
            Err(std::sync::TryLockError::WouldBlock) => continue,
        };
        if let (Some(before), Some(now)) = (&last, &seen)
            && before.0 == now.0
            && before.1 != now.1
        {
            let _ = handle.emit("data-changed", ());
        }
        last = seen;
    }
}

fn main() {
    // The same program is the script runner: it must not open the database or a window.
    if std::env::args().nth(1).as_deref() == Some(process::ARGUMENT) {
        process::child_main();
        return;
    }
    // `--mcp` runs the MCP server for AI agents from this same program: no window, and the
    // database is opened per call by the server, never by the app's own session.
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        std::process::exit(atlas_mcp::run_from_args(
            channel(),
            std::env::args().skip(2),
        ));
    }
    let session = open().map(Mutex::new).map_err(|e| e.to_string());
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(quit::menu).on_menu_event(quit::on_menu_event);
    let mut context = tauri::generate_context!();
    let mut development = Vec::new();
    if channel() == Channel::Development {
        for window in &mut context.config_mut().app.windows {
            development.push(window.clone());
            window.create = false;
        }
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(App(session))
        .manage(Runner::default())
        .manage(github::Preview::default())
        .manage(backup::Restoring::default())
        .manage(backup::BackingUp::default())
        .manage(video::Fetching::default())
        .setup(move |app| {
            for config in development {
                development_window(app.handle(), config)?;
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || watch_for_outside_writes(handle));
            // What a restore or a zip backup cut short by a crash left behind.
            let handle = app.handle().clone();
            std::thread::spawn(move || backup::sweep(&handle.state::<App>()));
            if let Some(window) = app.get_webview_window("main") {
                window_state::restore(&window.as_ref().window());
            }
            // Development builds name their branch in the window title.
            #[cfg(debug_assertions)]
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || dev_title::follow(handle));
            }
            Ok(())
        })
        // The interface may ask about unsaved text before the window closes: show it first.
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                window_state::follow(window)
            }
            tauri::WindowEvent::CloseRequested { .. } => {
                window_state::follow(window);
                window_state::save(window);
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            backup::backup_profile,
            backup::backup_cancel,
            backup::restore_preview,
            backup::restore_profile,
            backup::restore_cancel,
            app_version,
            add_profile_folder,
            set_default_profile,
            forget_profile,
            profiles,
            profile_stats,
            create_profile,
            rename_profile,
            switch_profile,
            topics,
            create_topic,
            rename_topic,
            move_topic,
            reorder_topic,
            merge_topic,
            delete_topic,
            items,
            drill,
            drill_pool,
            trash_item,
            trash_topic,
            restore_entry,
            list_trash,
            purge_entries,
            set_learned,
            answer_card,
            answer_choice,
            start_exam,
            exam_pool,
            submit_exam,
            import_check,
            import_content,
            create_note,
            update_note,
            video_transcript,
            video_preview,
            highlight_notes,
            set_highlight_notes,
            create_highlight_cards,
            highlight_cards_made,
            highlight_words,
            create_drawing,
            import_excalidraw,
            drawing,
            update_drawing,
            update_item,
            code_item,
            note_own,
            create_code,
            create_item,
            run_script,
            stop_script,
            challenges,
            challenge,
            example_challenges,
            add_example_challenges,
            run_challenge,
            import_prompt,
            github_preview,
            github_import,
            github_cancel,
            export_study,
            agent_setup,
            agent_access,
            set_agent_access,
            agent_batches,
            undo_batch,
            open_link,
            open_video
        ])
        .build(context)
        .expect("could not start Atlas Learn")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                window_state::save(app);
                // No sweep here: it can wait on a busy database and delay quitting. The next
                // start does it.
                app.state::<backup::Restoring>().clear();
            }
        });
}

#[cfg(test)]
mod agent_setup_tests {
    #[test]
    fn a_refused_check_is_one_flat_object() {
        let refusal = super::Refusal {
            fix: Some("please fix".into()),
            failure: atlas_core::Error::Changed.into(),
        };
        let sent = serde_json::to_value(refusal).unwrap();
        assert_eq!(sent["code"], "changed_since_check");
        assert_eq!(sent["fix"], "please fix");
        assert!(sent["message"].is_string() && sent["details"].is_array());
    }

    use super::*;

    #[test]
    fn the_entry_holds_a_path_with_spaces_and_quotes_unchanged() {
        let setup = agent_setup_for(
            super::Channel::Released,
            "/Apps/Atlas Learn/it's",
            None,
            "abc123",
            "Ana",
        );
        let config: serde_json::Value = serde_json::from_str(&setup.config).unwrap();
        let entry = &config["mcpServers"]["atlas-learn"];
        assert_eq!(entry["command"], "/Apps/Atlas Learn/it's");
        assert_eq!(
            entry["args"],
            serde_json::json!(["--mcp", "--profile-id", "abc123"])
        );
        assert!(entry.get("env").is_none());
    }

    #[test]
    fn a_development_database_travels_with_the_entry() {
        let setup = agent_setup_for(
            super::Channel::Released,
            "/p",
            Some("/tmp/dev.db"),
            "default",
            "Default",
        );
        let config: serde_json::Value = serde_json::from_str(&setup.config).unwrap();
        assert_eq!(
            config["mcpServers"]["atlas-learn"]["env"]["ATLAS_LEARN_DB"],
            "/tmp/dev.db"
        );
    }

    #[test]
    fn the_appimage_is_used_only_with_its_mount_and_a_real_file() {
        let dir = std::env::temp_dir().join(format!("atlas-appimage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("Atlas.AppImage");
        std::fs::write(&image, b"x").unwrap();
        let mount = std::ffi::OsString::from("/tmp/.mount_Atlas");
        let exe = std::path::Path::new("/tmp/.mount_Atlas/usr/bin/atlas");
        let some = |p: &std::path::Path| Some(p.as_os_str().to_owned());
        assert_eq!(
            appimage_file(some(&image), Some(mount.clone()), exe),
            Some(image.clone())
        );
        // Without the mount, or with an executable elsewhere, the variable is ignored.
        assert_eq!(appimage_file(some(&image), None, exe), None);
        assert_eq!(
            appimage_file(
                some(&image),
                Some(mount.clone()),
                std::path::Path::new("/usr/bin/atlas")
            ),
            None
        );
        // A path that is not a file, or is relative, is ignored.
        assert_eq!(
            appimage_file(Some("missing.AppImage".into()), Some(mount), exe),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
