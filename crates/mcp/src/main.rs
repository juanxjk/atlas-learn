//! `atlas-learn-mcp`: the MCP server as its own program, for development and tests. The app runs
//! the same code with `--mcp`.

fn main() -> std::process::ExitCode {
    atlas_mcp::run_from_args(std::env::args().skip(1))
}
