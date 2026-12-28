//! `atlas-learn-mcp`: the MCP server as its own program, for development and tests. The app runs
//! the same code with `--mcp`.

// Not for tests: shipped code handles an error or says why it cannot happen, and every `unsafe` says why it is safe.
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::undocumented_unsafe_blocks)
)]

fn main() -> std::process::ExitCode {
    let code = atlas_mcp::run_from_args(std::env::args().skip(1));
    std::process::ExitCode::from(u8::try_from(code).unwrap_or(1))
}
