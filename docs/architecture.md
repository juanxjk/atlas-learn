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

## Folders

The code of a feature has the same name on both sides where it can. Paths are below `apps/desktop/src/lib/` (interface), `apps/desktop/src-tauri/src/commands/` (Tauri commands) and `crates/core/src/` (core).

| Feature | Interface | Commands | Core |
| --- | --- | --- | --- |
| Topic tree | `topics/` | `topics.rs` | `topics.rs`; read by `study.rs` |
| Items of a topic, cards, questions | `browse/` | `items.rs` | `items.rs`; listed by `study.rs`, learned marks in `study/learned.rs` |
| Trash | `browse/` | `trash.rs` | `trash.rs` |
| Note editor | `notes/` | `items.rs` | `items.rs` |
| Showing Markdown, where highlights are parsed | `markdown/` | | `notes/highlights.rs` |
| Highlights, their notes and cards | `highlights/` | `highlights.rs` | `notes/` |
| Videos in notes | `video/` | `video.rs` | `notes/video_notes.rs`, and the `video` crate |
| Code items, Scratchpad, running code in notes | `code/` | `code.rs` | `items.rs`, and the `runner` crate |
| Coding challenges | `challenges/` | `challenges.rs` | `study/challenges.rs`, the shipped ones in `content/seed.rs`, and the `runner` crate |
| Drawings | `drawings/` | `drawings.rs` | `content/drawing.rs`, `items.rs` |
| Drills and exams | `study/` | `study.rs` | `study.rs`, `study/` |
| Import, and the instructions for agents | `import/` | `import.rs` | `content/`, and `prompts/` |
| Profiles | `profiles/` | `profiles.rs` | `profiles.rs`, `profiles/` |
| Backup and restore | `profiles/` | `backup.rs`, beside `main.rs` | `profiles/backup.rs`, `profiles/restore.rs`, and the `archive` crate |
| Studies on GitHub | `profiles/` | `github.rs` | `content/export.rs`, and the `github` crate |
| Settings, About, licenses | `settings/` | `app.rs` | |
| AI agents | `settings/` | `agents.rs` | `agent.rs`, `undo.rs`, the read and write switches in `profiles.rs` and `profiles/app_db.rs`, and the `mcp` crate |

- Interface: `shell/` is the window around the screens (`Workspace.svelte`, the command picker, the close dialog), `help/` and `i18n/` the help articles and the dictionaries, `ui/` the pieces several features use. Files at the root of `lib/` are used everywhere (`api.ts`, `errors.ts`, `theme.ts`). Neither the root nor `ui/` imports from a feature folder, and folders do not import each other in a circle.
- Tauri app: `main.rs` starts the app and registers the commands. The files beside it do the longer work (`github.rs`, `video.rs`, `backup.rs`, `window_state.rs`).
- Core: `db.rs` opens the database and holds the schema and the import. Modules in folders are also exported by their short name (`atlas_core::format`).
- Tests are in `apps/desktop/tests/`, in the same folders as `src/lib`, and in each crate's `tests/`, where `tests/unit/` has the tests of private code in the same folders as `src`. `testdata/` holds the cases that the Rust and TypeScript tests share.

## Sidebar

Below the topic tree the sidebar holds **Study tools** and **Import**. Study tools (`StudyTools.svelte`, view `tools` in `Workspace.svelte`) is a page of cards grouped by area: Programming (Coding challenges, Scratchpad) and Languages (Highlights). Each card opens that tool's own screen; the Study tools row stays current while the page or any of its tools is open. A new tool is a new card. Import stays in the sidebar because it serves every topic.
