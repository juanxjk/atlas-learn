//! The server talks over stdio only: no HTTP or networking crates may enter its dependency tree.

use std::process::Command;

#[test]
fn the_dependency_tree_has_no_network_crates() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args([
            "tree",
            "--locked",
            "-p",
            "atlas-mcp",
            "--prefix",
            "none",
            "--edges",
            "normal",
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
    for banned in [
        "reqwest",
        "hyper",
        "axum",
        "tonic",
        "rmcp-macros",
        "tokio-tungstenite",
    ] {
        assert!(
            !tree
                .lines()
                .any(|l| l.split_whitespace().next() == Some(banned)),
            "{banned} is in the tree"
        );
    }
}
