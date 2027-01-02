//! Development builds only: the window title says which branch the app was started from and whether
//! it has changes that are not committed, so several running copies are easy to tell apart. It reads
//! the checkout the app runs from with the `git` program, every few seconds, and changes
//! nothing. A release build has none of this.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use tauri::{AppHandle, Manager};

const BASE: &str = "Atlas Learn";

/// The title for a branch (or a short commit when HEAD is detached) and whether tracked files have
/// changes that are not committed.
pub fn title(branch: &str, uncommitted: bool) -> String {
    if uncommitted {
        format!("{BASE} — {branch} · not committed")
    } else {
        format!("{BASE} — {branch}")
    }
}

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    // No optional locks: reading the status must never make a `git add` or `git commit` of the person fail.
    let out = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The current title of the repository, or `None` when it is not one (or `git` is missing).
fn current(repo: &Path) -> Option<String> {
    let branch = git(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let branch = if branch == "HEAD" {
        git(repo, &["rev-parse", "--short", "HEAD"])?
    } else {
        branch
    };
    // Tracked files only: untracked files of the person's own (editor settings, worktrees) are not
    // changes to the branch.
    let dirty = !git(repo, &["status", "--porcelain", "--untracked-files=no"])?.is_empty();
    Some(title(&branch, dirty))
}

/// Keeps the main window's title in step with the branch, until the app ends.
pub fn follow(app: AppHandle) {
    let Some(repo) = atlas_core::location::checkout() else {
        return;
    };
    let mut shown = String::new();
    loop {
        if let Some(next) = current(&repo)
            && next != shown
            && let Some(window) = app.get_webview_window("main")
            && window.set_title(&next).is_ok()
        {
            shown = next;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

#[cfg(test)]
#[path = "../tests/unit/dev_title.rs"]
mod tests;
