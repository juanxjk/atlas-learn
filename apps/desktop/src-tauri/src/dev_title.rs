//! Development builds only: the window title says which branch the app was started from and whether
//! it has changes that are not committed, so several running copies are easy to tell apart. It reads
//! the repository the app was compiled from with the `git` program, every few seconds, and changes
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
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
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
mod tests {
    use super::*;

    #[test]
    fn the_title_names_the_branch_and_uncommitted_changes() {
        assert_eq!(title("feat/x", false), "Atlas Learn — feat/x");
        assert_eq!(
            title("feat/x", true),
            "Atlas Learn — feat/x · not committed"
        );
    }

    #[test]
    fn a_folder_that_is_not_a_repository_has_no_title() {
        let dir = std::env::temp_dir().join("atlas-dev-title-none");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(current(&dir), None);
    }
}
