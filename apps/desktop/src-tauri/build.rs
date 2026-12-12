use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The version shown in the app: `M.m.p` from the `VERSION` file at the repository root, plus
/// `+<short commit>` unless the commit is tagged `vM.m.p` or `ATLAS_RELEASE=1`. Same rule as
/// `scripts/version.mjs print`. `ATLAS_BUILD_VERSION` overrides it (CI sets it).
fn build_version() -> String {
    println!("cargo:rerun-if-env-changed=ATLAS_BUILD_VERSION");
    println!("cargo:rerun-if-env-changed=ATLAS_RELEASE");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_NAME");
    if let Ok(v) = std::env::var("ATLAS_BUILD_VERSION") {
        return v;
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../VERSION");
    println!("cargo:rerun-if-changed={}", file.display());
    let version = std::fs::read_to_string(&file)
        .expect("VERSION file")
        .trim()
        .to_string();
    if std::env::var("ATLAS_RELEASE").as_deref() == Ok("1") {
        return version;
    }
    // In a worktree `.git` is a file, so ask git where HEAD and its branch live.
    for what in ["HEAD", "logs/HEAD"] {
        if let Some(p) = git(&["rev-parse", "--git-path", what]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    let sha = std::env::var("GITHUB_SHA")
        .ok()
        .or_else(|| git(&["rev-parse", "HEAD"]));
    let Some(hash) = sha
        .map(|s| s.chars().take(7).collect::<String>())
        .filter(|s| !s.is_empty())
    else {
        return version;
    };
    let tag = format!("v{version}");
    // CI checks out without tags, but names the tag it runs on.
    let tagged = std::env::var("GITHUB_REF_NAME").is_ok_and(|r| r == tag)
        || git(&["tag", "--points-at", "HEAD"]).is_some_and(|t| t.lines().any(|l| l == tag));
    if tagged {
        version
    } else {
        format!("{version}+{hash}")
    }
}

fn main() {
    println!("cargo:rustc-env=ATLAS_BUILD_VERSION={}", build_version());
    tauri_build::build()
}
