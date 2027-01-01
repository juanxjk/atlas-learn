//! The MCP server: lets an AI agent read the topic tree, search, validate and import study
//! content over stdio. It shares a profile's database with the app, so every call opens the
//! database, does its work and lets go (see [`tools`]).
//!
//! Protocol messages go to stdout; this crate prints nothing else there. Problems go to stderr
//! as fixed texts, never as study content.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

mod format_info;
mod server;
pub mod tools;

use atlas_core::location::Channel;
pub use server::Server;
use std::path::PathBuf;

/// What the server needs to find the profile it serves.
#[derive(Debug, Clone)]
pub struct Config {
    /// The database that names everything else, as for the app (`ATLAS_LEARN_DB` or the default).
    pub main_db: PathBuf,
    /// A profile id, or `None` for the default profile.
    pub profile_id: Option<String>,
}

const USAGE: &str = "usage: atlas-learn-mcp [--profile-id <id>]";

/// Names a setup made by a development build. A released build does not know it and stops, so such a
/// setup never reaches the released app's data.
pub const DEVELOPMENT_FLAG: &str = "--development";

/// Reads the command line (`--profile-id <id>`) and runs the server until the client closes stdin.
/// Returns the exit code of the program.
pub fn run_from_args(channel: Channel, args: impl Iterator<Item = String>) -> i32 {
    let mut profile_id = None;
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            DEVELOPMENT_FLAG if channel.effective() == Channel::Development => {}
            "--profile-id" => match args.next() {
                Some(id) if !id.is_empty() => profile_id = Some(id),
                _ => {
                    eprintln!("{USAGE}");
                    return 2;
                }
            },
            _ => {
                eprintln!("{USAGE}");
                return 2;
            }
        }
    }
    let Some(main_db) = atlas_core::db::default_path(channel) else {
        eprintln!("atlas-learn-mcp: no data folder found on this computer");
        return 1;
    };
    match run(Config {
        main_db,
        profile_id,
    }) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("atlas-learn-mcp: {message}");
            1
        }
    }
}

/// Serves MCP over this process's stdin and stdout until the client closes it.
pub fn run(config: Config) -> Result<(), String> {
    // Fail at start, with a clear message, if the profile cannot be served at all.
    tools::check_ready(&config).map_err(|e| e.message)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(server::serve_stdio(config))
}
