<p align="center"><img src="assets/logo.svg" alt="Atlas Learn logo" width="128"></p>

# Atlas Learn

**Organize what you study, then drill it until it sticks.**

Atlas Learn is an open-source desktop app that keeps your study material in one place and helps you review it. Your data stays on your computer, with no account needed.

> [!WARNING]
> **Alpha stage.** Atlas Learn is unfinished. Expect bugs and breaking changes, including to your saved data, and don't rely on it for anything you can't lose.

> [!CAUTION]
> **Vibe-coded app.** The code is written mostly by an AI coding agent, directed by a person. It has had no independent code review or security audit. Use it at your own risk.

## Features

- **Notes** in Markdown, with formulas and colored code, organized in topics inside topics.
- **Cards and multiple-choice questions**, drilled with spaced repetition, which brings weak spots back sooner. A wrong answer comes with an explanation. Mark what you already know as learned to leave it out of drills and exams.
- **Exams** with a score and a review of your answers.
- **Videos** in your notes: put a YouTube, Vimeo, Dailymotion or Rumble link on its own line and watch it there. Get a YouTube transcript only if you want it.
- **Highlights** in your notes, with comments. Track the words you are learning and turn them into cards.
- **Drawings** with the built-in Excalidraw editor, offline. Paste Mermaid text to get an editable diagram.
- **Coding practice** in Lua and JavaScript: a scratchpad, runnable code files saved in your topics, and 31 challenges checked against hidden tests.
- **Sharing** through public GitHub repositories: import someone else's study, or save yours to publish.
- **Profiles**, each a folder you can keep anywhere, such as another disk. They keep things tidy but are not private: there are no passwords.
- **Example studies** to start with: math, programming, and reading in English and Spanish.

Scripts run on your computer, only when you ask. They get no file or network functions, but this is not a full sandbox. Code from someone else, such as a shared study or an AI agent, never runs on import, and the app asks you to read it before you run it. Only run code you understand.

See the [roadmap](ROADMAP.md) for what comes next and the [changelog](CHANGELOG.md) for what changed.

## Bring your own AI

Atlas Learn calls no AI provider. Use the agent you already have to turn your material into notes, cards, questions, code files or coding challenges:

- **Copy and paste:** the Import screen writes the instructions for your agent. Paste the reply back, and it is checked before anything is saved.
- **MCP:** agents that support it, such as Claude Code, can search and add notes, cards and questions directly. They cannot delete, you can undo what they imported, and you switch their reading and writing on or off for each profile.

## Languages

Your study content can be in any language. The interface is in English, Brazilian Portuguese or Spanish: it follows your system language, and you can change it in Settings. Your notes and cards are never translated.

## Documentation

How the app works, for people and AI agents who want to change it, is in [docs](docs/README.md). Inside the app, Help explains how to use it.

## Where it will run

Linux, Windows and macOS. So far it has only been tried on macOS, and there are no downloads yet.

## Try it

You need Rust and Node.js (versions are listed in `.tool-versions`), pnpm and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

### Run

```sh
cd apps/desktop
pnpm install
pnpm tauri dev
```

The first run compiles the Rust side and takes a few minutes. After that the interface reloads as you edit it, and Rust changes rebuild and restart the app. To keep your own data out of it, point `ATLAS_LEARN_DB` at a temporary file:

```sh
ATLAS_LEARN_DB=/tmp/atlas-learn.db pnpm tauri dev
```

### Build

To build the app yourself:

```sh
cd apps/desktop
pnpm install
pnpm tauri build
```

This builds the interface and the Rust code, then packages an installer for the system you are on. You'll find it under `target/release/bundle/` at the repository root. Installers are unsigned.

Installers for Linux, Windows and macOS can also be built on GitHub: open Actions, choose **build**, then **Run workflow**.

### Check your changes

```sh
cd apps/desktop && pnpm check && pnpm test   # interface
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test   # Rust, from the repository root
```

## License

Atlas Learn is free software under the GNU Affero General Public License, version 3 or any later version (AGPL-3.0-or-later). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
