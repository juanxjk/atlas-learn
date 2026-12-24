# Architecture

A desktop app built with [Tauri](https://tauri.app): the interface is HTML rendered in a native window, and the logic is Rust. Data is stored in a local SQLite file, and no web server is needed. In the app you read notes, drill, and upload or paste content. Content from an AI agent or typed by hand goes through the same validation.

The app calls no AI provider: AI agents connect to it. It does go online for videos in notes and shared studies; every case is listed in [Security, Network](security.md#network).

The code is a Cargo workspace:

| Part | Role |
| --- | --- |
| `core` | Import format, validation, storage and scheduling |
| `desktop` | The Tauri app, whose interface calls `core` through Tauri commands |
| `runner` | Restricted Lua and JavaScript, run in a child process; also judges coding challenges |
| `mcp` | `atlas-mcp`: the MCP server for AI agents, built on `core`. The app runs it with `--mcp`; `atlas-learn-mcp` is the same code as its own program |
| `video` | `atlas-video`: videos in notes: the YouTube link, the title and picture of a video (YouTube, Vimeo, Dailymotion, Rumble), a YouTube video's captions when asked for (HTTPS to a fixed list of addresses) and a transport that follows no redirect. It is built on `core`; `core` and `mcp` do not depend on it |
| `archive` | `atlas-archive`: zip files. The checks every zip passes before it is read, and the zip form of a profile backup. No network code; `core` and `mcp` do not depend on it |
| `github` | `atlas-github`: studies shared as public GitHub repositories: the link, the download (HTTPS to one fixed address), the zip reader and the check that turns a study into a new profile. It is built on `core`; `core` and `mcp` do not depend on it |

The frontend is [Svelte](https://svelte.dev) with TypeScript.

```
AI agent (MCP) ──────┐
                     ├─▶ validation ──▶ SQLite ──▶ drilling
file or pasted JSON ─┘
```

See also [data model](data-model.md), [scheduling](scheduling.md) and [security](security.md).

The main window's size, position, maximized and fullscreen state are saved by `src-tauri/src/window_state.rs` in `window.json` in the app's config folder (on close and on exit; a killed process saves nothing), and restored at start. Values are points on macOS and Linux and physical pixels on Windows, the units in which all monitors share one coordinate space, so mixed scales do not move the window. A window whose title bar would not be reachable is centred on the primary monitor. The 1100x760 in `tauri.conf.json` is only the first-run size.

## Sidebar

Below the topic tree the sidebar holds **Study tools** and **Import**. Study tools (`StudyTools.svelte`, view `tools` in `Workspace.svelte`) is a page of cards grouped by area: Programming (Coding challenges, Scratchpad) and Languages (Highlights). Each card opens that tool's own screen; the Study tools row stays current while the page or any of its tools is open. A new tool is a new card. Import stays in the sidebar because it serves every topic.
