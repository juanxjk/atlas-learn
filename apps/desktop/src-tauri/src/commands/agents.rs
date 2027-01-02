//! AI agents: their setup, what they may do, and taking back what they added.

use atlas_core::location::Channel;
use tauri::State;

use crate::{App, Failure, Reply, channel};

/// What an AI agent needs to start the MCP server: the common `mcpServers` JSON entry. It
/// names this program with `--mcp`, so nothing else ships.
#[derive(serde::Serialize)]
pub struct AgentSetup {
    /// The name of the profile the agent will write to.
    profile: String,
    config: String,
}

fn agent_setup_for(
    channel: Channel,
    program: &str,
    database: Option<&str>,
    id: &str,
    name: &str,
) -> AgentSetup {
    // A development build has its own entry name, so pasting it replaces no released one.
    let (server, args) = match channel {
        Channel::Released => ("atlas-learn", vec!["--mcp", "--profile-id", id]),
        Channel::Development => (
            "atlas-learn-dev",
            vec!["--mcp", atlas_mcp::DEVELOPMENT_FLAG, "--profile-id", id],
        ),
    };
    let mut entry = serde_json::json!({ "command": program, "args": args });
    if let Some(database) = database {
        entry["env"] = serde_json::json!({ "ATLAS_LEARN_DB": database });
    }
    let config = serde_json::json!({ "mcpServers": { server: entry } });
    AgentSetup {
        profile: name.to_string(),
        config: serde_json::to_string_pretty(&config).unwrap_or_default(),
    }
}

/// The AppImage file, when this program really runs from one: `APPIMAGE` is trusted only together
/// with `APPDIR`, with this executable under it, and with `APPIMAGE` naming an existing file. Any
/// other environment is ignored, so a stray variable cannot point the command somewhere else.
fn appimage_file(
    image: Option<std::ffi::OsString>,
    dir: Option<std::ffi::OsString>,
    exe: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let image = std::path::PathBuf::from(image?);
    let dir = std::path::PathBuf::from(dir?);
    (image.is_absolute() && image.is_file() && !dir.as_os_str().is_empty() && exe.starts_with(&dir))
        .then_some(image)
}

/// The setup for the open profile. Inside an AppImage the running file is a temporary mount, so
/// the AppImage itself is named instead.
#[tauri::command(async)]
pub fn agent_setup(app: State<App>, profile: String) -> Reply<AgentSetup> {
    let rejected =
        |message: &str| -> Failure { atlas_core::Error::Rejected(message.to_string()).into() };
    let session = app.session()?;
    let list = session.list()?;
    let name = list
        .profiles
        .iter()
        .find(|p| p.id == profile && list.active.as_deref() == Some(p.id.as_str()))
        .map(|p| p.name.clone())
        .ok_or_else(|| rejected("that profile is not the one open"))?;
    let exe = std::env::current_exe().map_err(|e| Failure::from(atlas_core::Error::Io(e)))?;
    let program = appimage_file(
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
        &exe,
    )
    .unwrap_or(exe);
    let program = program
        .to_str()
        .ok_or_else(|| rejected("the path of this program is not valid text"))?;
    let database = std::env::var("ATLAS_LEARN_DB").ok();
    Ok(agent_setup_for(
        channel(),
        program,
        database.as_deref(),
        &profile,
        &name,
    ))
}

/// What AI agents may do in the open profile.
#[tauri::command(async)]
pub fn agent_access(app: State<App>, profile: String) -> Reply<atlas_core::app_db::Access> {
    let mut session = app.session()?;
    session.db(&profile)?;
    Ok(session.agents_access(&profile)?)
}

/// Switches agent reading or writing for the open profile. A missing value leaves a switch as it is.
#[tauri::command(async)]
pub fn set_agent_access(
    app: State<App>,
    profile: String,
    read: Option<bool>,
    write: Option<bool>,
) -> Reply<atlas_core::app_db::Access> {
    let mut session = app.session()?;
    session.db(&profile)?;
    Ok(session.set_agents_access(&profile, read, write)?)
}

/// The newest imports made by AI agents, with what each added and replaced.
#[tauri::command(async)]
pub fn agent_batches(app: State<App>, profile: String) -> Reply<Vec<atlas_core::undo::AgentBatch>> {
    app.with(&profile, |db| db.agent_batches())
}

/// Takes back one agent import. Work done on its items since stays, and the answer counts it.
#[tauri::command(async)]
pub fn undo_batch(
    app: State<App>,
    profile: String,
    batch: i64,
) -> Reply<atlas_core::undo::UndoReport> {
    app.with(&profile, |db| db.undo_batch(batch))
}

#[cfg(test)]
#[path = "../../tests/unit/commands/agents.rs"]
mod tests;
