//! Backing up a profile and restoring one.
//!
//! The file and folder dialogs open here: the window never sends a path, so it cannot make the app
//! read or write anywhere it chooses. A restore takes two steps, as the GitHub import does:
//! `restore_preview` copies and checks the backup and keeps the copy, and `restore_profile` takes
//! only the token of that preview. A running backup is cancelled by the id of its profile.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use atlas_core::backup::{CANCELLED, Limits, Stop};
use atlas_core::profiles::{Figures, Profiles};
use atlas_core::restore::{Preview, Staged};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::{App, Failure, Reply, fail, now};

/// A folder of files, or the same as one zip file.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Folder,
    Zip,
}

/// The one backup that was previewed and not yet restored.
#[derive(Default)]
pub struct Restoring(Mutex<Held>);

#[derive(Default)]
struct Held {
    /// Changes on every new preview and cancel, so a slow preview that is no longer wanted is
    /// dropped when it ends instead of being kept.
    wanted: u64,
    /// Set to stop the copying of the preview that is being made.
    stop: Arc<AtomicBool>,
    staged: Option<(String, Staged)>,
}

impl Restoring {
    fn held(&self) -> MutexGuard<'_, Held> {
        // Only a number and a staged copy live here, so a poisoned lock leaves nothing
        // inconsistent.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Drops what is held, which removes its copy, stops one still being made, and returns the
    /// number of the next preview with the flag that stops it.
    fn drop_held(&self) -> (u64, Arc<AtomicBool>) {
        let mut held = self.held();
        held.wanted += 1;
        held.staged = None;
        held.stop.store(true, Ordering::Relaxed);
        held.stop = Arc::default();
        (held.wanted, held.stop.clone())
    }

    /// Keeps `staged` under a new token, unless it stopped being wanted.
    fn put(&self, wanted: u64, staged: Staged) -> Option<String> {
        let mut held = self.held();
        if held.wanted != wanted {
            return None;
        }
        let token = atlas_github::new_token();
        held.staged = Some((token.clone(), staged));
        Some(token)
    }

    fn take(&self, token: &str) -> Reply<Staged> {
        let mut held = self.held();
        match held.staged.take() {
            Some((kept, staged)) if kept == token => Ok(staged),
            other => {
                held.staged = other;
                Err(fail("rejected", "choose the backup again"))
            }
        }
    }

    /// At exit: the copy of a preview goes with the app.
    pub fn clear(&self) {
        self.drop_held();
    }
}

/// The flags of the backups being made, by profile.
type Flags = Arc<Mutex<Vec<(String, Arc<AtomicBool>)>>>;

/// The backups being made, so each can be cancelled. Kept apart from [`Restoring`], so neither
/// stops the other.
#[derive(Default)]
pub struct BackingUp(Flags);

fn flags(flags: &Flags) -> MutexGuard<'_, Vec<(String, Arc<AtomicBool>)>> {
    // A list of flags stays consistent whatever panicked while holding it.
    flags.lock().unwrap_or_else(|e| e.into_inner())
}

/// One running backup. Dropping it forgets its flag.
struct Running {
    all: Flags,
    flag: Arc<AtomicBool>,
}

impl Running {
    fn stop(&self) -> Stop {
        let flag = self.flag.clone();
        Arc::new(move || flag.load(Ordering::Relaxed))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        flags(&self.all).retain(|(_, flag)| !Arc::ptr_eq(flag, &self.flag));
    }
}

impl BackingUp {
    fn start(&self, id: &str) -> Running {
        let flag = Arc::<AtomicBool>::default();
        flags(&self.0).push((id.to_owned(), flag.clone()));
        Running {
            all: self.0.clone(),
            flag,
        }
    }

    fn cancel(&self, id: &str) {
        for (_, flag) in flags(&self.0).iter().filter(|(of, _)| of == id) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

fn clean(title: &str) -> String {
    title
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}

/// The path as a person reads it: Windows adds the `\\?\` form to a canonical one.
fn shown(path: PathBuf) -> String {
    let path = path.to_string_lossy().into_owned();
    path.strip_prefix(r"\\?\")
        .map(str::to_owned)
        .unwrap_or(path)
}

fn unfinished() -> Failure {
    fail("rejected", "the work did not finish")
}

/// The store of profiles, without holding the session's lock while the copying runs. It works with
/// no profile open, which is when a restore is needed most.
fn store(app: &App) -> Reply<Profiles> {
    Ok(app.session()?.store())
}

#[derive(Serialize)]
pub struct BackedUp {
    path: String,
    figures: Option<Figures>,
}

/// `None` if it was cancelled, which leaves nothing.
fn back_up(
    store: &Profiles,
    id: &str,
    form: Form,
    parent: PathBuf,
    stop: &Stop,
) -> Reply<Option<BackedUp>> {
    let version = env!("ATLAS_BUILD_VERSION");
    let made = (|| -> atlas_core::Result<_> {
        Ok(match form {
            Form::Folder => {
                let made =
                    store.back_up_until(id, &parent, version, now(), Limits::default(), stop)?;
                (made.path, made.figures)
            }
            Form::Zip => {
                let (made, parent) =
                    store.back_up_for_zip_until(id, &parent, version, now(), stop)?;
                let path = atlas_archive::pack_until(&made.folder, &made.name, &parent, stop)?;
                (path, made.figures)
            }
        })
    })();
    match made {
        Ok((path, figures)) => Ok(Some(BackedUp {
            path: shown(path),
            figures,
        })),
        Err(atlas_core::Error::Rejected(message)) if message == CANCELLED => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Saves a checked copy of a profile in a folder the user picks. `None` if the dialog or the
/// backup was cancelled.
#[tauri::command]
pub async fn backup_profile(
    app: AppHandle,
    id: String,
    form: Form,
    title: String,
) -> Reply<Option<BackedUp>> {
    // Before anything that can wait, so a cancel that comes early is not lost.
    let running = app.state::<BackingUp>().start(&id);
    let store = store(&app.state::<App>())?;
    if (running.stop())() {
        return Ok(None);
    }
    let Some(parent) = app
        .dialog()
        .file()
        .set_title(clean(&title))
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        back_up(&store, &id, form, parent, &running.stop())
    })
    .await
    .unwrap_or_else(|_| Err(unfinished()))
}

/// Asks the running backup of a profile to stop. It removes what it made.
#[tauri::command(async)]
pub fn backup_cancel(running: State<BackingUp>, id: String) {
    running.cancel(&id);
}

#[derive(Serialize)]
pub struct Previewed {
    token: String,
    #[serde(flatten)]
    preview: Preview,
}

fn stage(
    store: &Profiles,
    form: Form,
    source: PathBuf,
    stop: &AtomicBool,
) -> atlas_core::Result<Staged> {
    match form {
        Form::Folder => store.stage_backup_until(&source, Limits::default(), stop),
        Form::Zip => store.stage_with_until(Limits::default(), stop, |into| {
            atlas_archive::unpack_until(&source, into, Limits::default(), stop)
        }),
    }
}

/// Copies the backup the user picks and checks the copy. Nothing is listed yet. `None` if the
/// dialog was cancelled, or the preview was no longer wanted when it was ready.
#[tauri::command]
pub async fn restore_preview(
    app: AppHandle,
    form: Form,
    title: String,
) -> Reply<Option<Previewed>> {
    let store = store(&app.state::<App>())?;
    let (wanted, stop) = app.state::<Restoring>().drop_held();
    let dialog = app.dialog().file().set_title(clean(&title));
    let source = match form {
        Form::Folder => dialog.blocking_pick_folder(),
        Form::Zip => dialog.add_filter("zip", &["zip"]).blocking_pick_file(),
    };
    let Some(source) = source.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let staged = match stage(&store, form, source, &stop) {
            Ok(staged) => staged,
            // Cancelled: nothing to tell.
            Err(_) if stop.load(Ordering::Relaxed) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let preview = staged.preview.clone();
        Ok(app
            .state::<Restoring>()
            .put(wanted, staged)
            .map(|token| Previewed { token, preview }))
    })
    .await
    .unwrap_or_else(|_| Err(unfinished()))
}

#[derive(Serialize)]
pub struct Restored {
    id: String,
    name: String,
}

/// Makes the previewed copy a new profile. It is not opened.
#[tauri::command(async)]
pub fn restore_profile(app: State<App>, held: State<Restoring>, token: String) -> Reply<Restored> {
    let store = store(&app)?;
    let profile = store.restore(held.take(&token)?, now())?;
    Ok(Restored {
        id: profile.id,
        name: profile.name,
    })
}

/// Forgets the previewed backup, or the one now being copied, and removes the copy.
#[tauri::command(async)]
pub fn restore_cancel(held: State<Restoring>) {
    held.drop_held();
}

/// Removes what a restore or a zip backup that never finished left behind.
pub fn sweep(app: &App) {
    if let Ok(store) = app.session().map(|s| s.store()) {
        store.sweep_restores();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use atlas_core::profiles::Profiles;

    use super::*;

    #[test]
    fn a_cancel_reaches_only_the_backups_of_that_profile() {
        let all = BackingUp::default();
        let (one, other) = (all.start("one"), all.start("other"));
        all.cancel("one");
        assert!((one.stop())());
        assert!(!(other.stop())());
        // A later backup of the same profile is not born cancelled.
        drop(one);
        assert!(!(all.start("one").stop())());
        drop(other);
        assert!(flags(&all.0).is_empty());
    }

    #[test]
    fn a_token_is_used_once_and_an_unwanted_preview_is_dropped() {
        let base = std::env::temp_dir().join(format!("atlas-hold-{}", atlas_github::new_token()));
        fs::create_dir_all(base.join("out")).unwrap();
        let base = fs::canonicalize(base).unwrap();
        let store = Profiles::new(base.join("data/atlas-learn.db")).unwrap();
        let id = store.create("Work").unwrap().id;
        let made = store
            .back_up(&id, &base.join("out"), "0.1.0", now())
            .unwrap();
        let held = Restoring::default();

        let (wanted, stop) = held.drop_held();
        let staged = stage(&store, Form::Folder, made.path.clone(), &stop).unwrap();
        held.drop_held();
        assert!(stop.load(Ordering::Relaxed));
        assert!(held.put(wanted, staged).is_none());
        // A preview cancelled before it copied anything leaves nothing.
        assert!(stage(&store, Form::Folder, made.path.clone(), &stop).is_err());

        let (wanted, stop) = held.drop_held();
        let staged = stage(&store, Form::Folder, made.path, &stop).unwrap();
        let token = held.put(wanted, staged).unwrap();
        assert!(held.take("other").is_err());
        let staged = held.take(&token).unwrap();
        assert!(held.take(&token).is_err());
        drop(staged);
        let left = fs::read_dir(base.join("data/atlas-learn.profiles"))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".restoring")
            })
            .count();
        assert_eq!(left, 0);
        fs::remove_dir_all(base).unwrap();
    }
}
