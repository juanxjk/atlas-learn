//! The server talks over stdio only: no HTTP or networking crates may enter its dependency tree.

use std::process::Command;

/// The libraries that reach a network, and the crates of this project that hold the network code.
const BANNED: [&str; 12] = [
    "reqwest",
    "hyper",
    "axum",
    "tonic",
    "rmcp-macros",
    "tokio-tungstenite",
    "ureq",
    "ureq-proto",
    "rustls",
    "native-tls",
    "atlas-github",
    "atlas-video",
];

/// The banned names in the tree of what `package` ships with.
fn banned_in(package: &str) -> Vec<&'static str> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args([
            "tree", "--locked", "-p", package, "--prefix", "none", "--edges", "normal",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tree = String::from_utf8(out.stdout).unwrap();
    let held = |name: &str| {
        tree.lines()
            .any(|l| l.split_whitespace().next() == Some(name))
    };
    BANNED.into_iter().filter(|name| held(name)).collect()
}

#[test]
fn the_dependency_tree_has_no_network_crates() {
    assert_eq!(banned_in("atlas-mcp"), [""; 0]);
}

/// So the check above cannot pass only because it looks for the wrong names.
#[test]
fn the_check_finds_the_network_crates_of_a_crate_that_has_them() {
    let found = banned_in("atlas-video");
    for name in ["ureq", "ureq-proto", "rustls"] {
        assert!(found.contains(&name), "{name} not found: {found:?}");
    }
}
