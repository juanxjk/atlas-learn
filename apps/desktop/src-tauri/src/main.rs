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
#[path = "../tests/unit/channel_rule.rs"]
mod channel_rule_tests;
mod commands;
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
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use atlas_core::Db;
use atlas_core::location::Channel;
use atlas_core::profiles::{Profiles, Session};
use atlas_runner::process;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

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

// Database commands are `command(async)`, so a slow one never freezes the window.
type Reply<T> = Result<T, Failure>;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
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
            commands::profiles::pick_folder,
            backup::backup_profile,
            backup::backup_cancel,
            backup::restore_preview,
            backup::restore_profile,
            backup::restore_cancel,
            commands::app::app_version,
            commands::profiles::add_profile_folder,
            commands::profiles::set_default_profile,
            commands::profiles::forget_profile,
            commands::profiles::profiles,
            commands::profiles::profile_stats,
            commands::profiles::create_profile,
            commands::profiles::rename_profile,
            commands::profiles::switch_profile,
            commands::topics::topics,
            commands::topics::create_topic,
            commands::topics::rename_topic,
            commands::topics::move_topic,
            commands::topics::reorder_topic,
            commands::topics::merge_topic,
            commands::topics::delete_topic,
            commands::items::items,
            commands::study::drill,
            commands::study::drill_pool,
            commands::trash::trash_item,
            commands::trash::trash_topic,
            commands::trash::restore_entry,
            commands::trash::list_trash,
            commands::trash::purge_entries,
            commands::items::set_learned,
            commands::study::answer_card,
            commands::study::answer_choice,
            commands::study::start_exam,
            commands::study::exam_pool,
            commands::study::submit_exam,
            commands::import::import_check,
            commands::import::import_content,
            commands::items::create_note,
            commands::items::update_note,
            commands::video::video_transcript,
            commands::video::video_preview,
            commands::highlights::highlight_notes,
            commands::highlights::set_highlight_notes,
            commands::highlights::create_highlight_cards,
            commands::highlights::highlight_cards_made,
            commands::highlights::highlight_words,
            commands::drawings::create_drawing,
            commands::drawings::import_excalidraw,
            commands::drawings::drawing,
            commands::drawings::update_drawing,
            commands::items::update_item,
            commands::code::code_item,
            commands::code::note_own,
            commands::code::create_code,
            commands::items::create_item,
            commands::code::run_script,
            commands::code::stop_script,
            commands::challenges::challenges,
            commands::challenges::challenge,
            commands::challenges::example_challenges,
            commands::challenges::add_example_challenges,
            commands::challenges::run_challenge,
            commands::import::import_prompt,
            commands::github::github_preview,
            commands::github::github_import,
            commands::github::github_cancel,
            commands::github::export_study,
            commands::agents::agent_setup,
            commands::agents::agent_access,
            commands::agents::set_agent_access,
            commands::agents::agent_batches,
            commands::agents::undo_batch,
            commands::app::open_link,
            commands::video::open_video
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
