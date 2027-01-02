use std::path::Path;
use std::process::Command;

#[path = "channel_rule.rs"]
mod channel_rule;

/// Git's answer about this source tree, or `None` when it cannot say.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn env(name: &str) -> Option<String> {
    println!("cargo:rerun-if-env-changed={name}");
    std::env::var(name).ok()
}

/// The version the app shows (see `channel_rule`).
fn build_version(root: &Path) -> String {
    let file = root.join("VERSION");
    println!("cargo:rerun-if-changed={}", file.display());
    let version = std::fs::read_to_string(&file)
        .expect("VERSION file")
        .trim()
        .to_string();
    // A source tree unpacked inside some other repository says nothing about itself.
    let own = git(root, &["rev-parse", "--show-toplevel"])
        .is_some_and(|top| std::fs::canonicalize(top).ok() == std::fs::canonicalize(root).ok());
    let ask = |args: &[&str]| own.then(|| git(root, args)).flatten();
    // In a worktree `.git` is a file, so ask git where HEAD and its branch live.
    for what in ["HEAD", "logs/HEAD"] {
        if let Some(p) = ask(&["rev-parse", "--git-path", what]) {
            println!("cargo:rerun-if-changed={}", root.join(p).display());
        }
    }
    let hash = env("GITHUB_SHA")
        .or_else(|| ask(&["rev-parse", "HEAD"]))
        .map(|s| s.chars().take(7).collect::<String>())
        .filter(|s| !s.is_empty());
    let tag = format!("v{version}");
    // CI checks out without tags, but names the tag it runs on.
    let on_tag = env("GITHUB_REF_TYPE").as_deref() == Some("tag")
        && env("GITHUB_REF_NAME").as_deref() == Some(tag.as_str());
    let tagged =
        on_tag || ask(&["tag", "--points-at", "HEAD"]).is_some_and(|t| t.lines().any(|l| l == tag));
    channel_rule::version(&channel_rule::Facts {
        version: &version,
        release_env: env("ATLAS_RELEASE").as_deref(),
        build_version: env("ATLAS_BUILD_VERSION").as_deref(),
        hash: hash.as_deref(),
        repository: own,
        // The user's own settings could hide new files.
        clean: ask(&["status", "--porcelain", "--untracked-files=normal"])
            .is_some_and(|s| s.is_empty()),
        tagged,
    })
}

/// The identifier Tauri will build with: `--config` arrives in `TAURI_CONFIG`.
fn identifier() -> String {
    let read = |text: &str| {
        serde_json::from_str::<serde_json::Value>(text)
            .expect("configuration JSON")
            .get("identifier")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    println!("cargo:rerun-if-changed=tauri.conf.json");
    env("TAURI_CONFIG")
        .and_then(|text| read(&text))
        .or_else(|| read(&std::fs::read_to_string("tauri.conf.json").expect("tauri.conf.json")))
        .unwrap_or_default()
}

fn main() {
    // Read at run time: Cargo may reuse this script, compiled, in a checkout at another path.
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo");
    let root = Path::new(&manifest).join("../../..");
    let mut version = build_version(&root);
    let release_profile = std::env::var("PROFILE").as_deref() == Ok("release");
    let released =
        channel_rule::released(release_profile, &version, &identifier()).unwrap_or_else(|why| {
            let changed = git(
                &root,
                &["status", "--porcelain", "--untracked-files=normal"],
            );
            panic!(
                "{why}. This build's version is {version}; a published one needs the commit tagged \
                 with that number and no changed or new file.\n{}",
                changed.unwrap_or_default()
            )
        });
    // A development build never shows a plain version, which would call it a released one.
    if !released && !version.contains('+') {
        version.push_str("+dev");
    }
    if released {
        // Edits elsewhere in the workspace would not run this again, so always run it: a released
        // build must not stay one after the sources changed.
        println!("cargo:rerun-if-changed=.always-check-the-sources");
    }
    println!("cargo:rustc-env=ATLAS_BUILD_VERSION={version}");
    println!(
        "cargo:rustc-env=ATLAS_CHANNEL={}",
        if released { "released" } else { "development" }
    );
    tauri_build::build()
}
