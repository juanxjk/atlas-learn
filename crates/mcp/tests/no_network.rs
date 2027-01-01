//! The server talks over stdio only: no HTTP or TLS crate may enter its dependency tree, and no code
//! of its own may open a socket. This cannot show that sockets are out of reach: `rmcp` needs the
//! `net` feature of `tokio` for stdio, so that code is compiled in, and nothing here calls it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The libraries that reach a network, and the crates of this project that hold the network code.
/// `http` is what every HTTP transport of `rmcp` brings.
const BANNED: [&str; 20] = [
    "http",
    "h2",
    "reqwest",
    "hyper",
    "hyper-util",
    "curl",
    "quinn",
    "tungstenite",
    "axum",
    "tonic",
    "rmcp-macros",
    "tokio-tungstenite",
    "ureq",
    "ureq-proto",
    "rustls",
    "tokio-rustls",
    "native-tls",
    "openssl",
    "atlas-github",
    "atlas-video",
];

/// The banned names in the tree of what `package` ships with, on any system.
fn banned_in(package: &str) -> Vec<&'static str> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args([
            "tree", "--locked", "-p", package, "--prefix", "none", "--edges", "normal", "--target",
            "all",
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

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// The standard library needs no crate to open a socket, so the tree would not show it.
#[test]
fn no_code_of_the_server_or_the_core_names_a_socket() {
    let mine = Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in [mine.join("src"), mine.join("../core/src")] {
        let mut files = Vec::new();
        rust_files(&dir, &mut files);
        assert!(files.len() >= 4, "{} was not read", dir.display());
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            for word in [
                "net::",
                "TcpStream",
                "TcpListener",
                "UdpSocket",
                "UnixStream",
                "UnixListener",
                "ToSocketAddrs",
            ] {
                assert!(!source.contains(word), "{word} is in {}", file.display());
            }
        }
    }
}
