<p align="center"><img src="assets/logo.svg" alt="Atlas Learn logo" width="128"></p>

# Atlas Learn

**Organize what you study, then drill it until it sticks.**

Atlas Learn is an open-source desktop app that keeps your study material in one place and helps you review it. Your data stays on your computer, with no account needed.

> [!WARNING]
> **Alpha stage.** Atlas Learn is unfinished. Expect bugs and breaking changes, including to your saved data, and don't rely on it for anything you can't lose.

> [!CAUTION]
> **Vibe-coded app.** The code is written mostly by an AI coding agent, directed by a person. It has had no independent code review or security audit. Use it at your own risk.

## What works today

- Start with a Welcome tour of the app and ready-made studies: basic math, and Python, JavaScript, Rust and Lua for beginners.
- Browse topics, from Math down to Differentials, with formulas displayed properly.
- Organize topics your way: create, rename, move, merge or delete them without losing what you studied.
- Write and edit notes in Markdown, with a live preview and colored code in many programming languages. Editors indent with Tab, close brackets, suggest words and search with Ctrl/Cmd-F.
- Keep code of several files in a topic, with colored syntax, and save your scratchpad scripts there. Saved code is only stored, never run.
- Fix or improve your cards and questions as you go, without losing your review progress.
- Put a YouTube, Vimeo, Dailymotion or Rumble link on its own line in a note and watch the video there, as many as you like. Get a YouTube transcript only if you want it, and click a line to jump to that moment.
- Highlight terms and phrases in a note, whatever the subject: add notes and colors, use a highlighter pen, and keep your highlights when you edit the text. Mark what you are still learning or already know, see all your words in one list, and turn them into cards.
- Mark what you already know as learned, to tuck it out of the way and leave it out of drills and exams. You can bring it back at any time.
- Draw diagrams and sketches inside a topic with the Excalidraw editor, offline, or import a `.excalidraw` file. Paste Mermaid text to get an editable flowchart or sequence diagram.
- Drill cards and multiple-choice questions, from the keyboard if you like, with an explanation when you get one wrong.
- Take an exam and see your score and answers at the end.
- Practise programming with 31 short coding challenges in Lua or JavaScript. Your code is checked against examples and hidden tests, and you see how long it took. The app remembers which ones you solved, but not your code once you close it.
- Import your own content, with a ready-made prompt to give your AI agent.
- Import a study that someone shared as a public GitHub repository, as a new profile of its own, or save your own as a folder to publish.
- Try out Lua and JavaScript in a scratchpad that runs on your computer. Scripts can't reach your files or the network and stop after 5 seconds, but this isn't a full sandbox, so only run code you understand.
- Pick a color theme (light, dark, black and white, developer or colorful), or follow your system.
- Keep separate profiles, each with its own topics, progress and exams. They are for keeping things tidy, not private: there are no passwords.
- Each profile is a folder you can keep anywhere, such as another disk. Create one where you want it, open a folder that already holds a profile, and choose which profile opens at start. Removing a profile from the list never deletes its files.

See the [roadmap](ROADMAP.md) for what is done and what comes next, and the [changelog](CHANGELOG.md) for what changed.

## What we are building

- **Keep notes** on each topic you are learning.
- **Review quick cards** with a question on one side and the answer on the other.
- **Answer multiple-choice questions**, and learn why when you get one wrong.
- **Remember for longer** with spaced repetition, which brings weak spots back sooner.
- **Test yourself** in exam mode, with a score that shows where you stand.

## Bring your own AI

Ask the AI agent you already use, such as Claude Code, to turn your material into notes, cards and questions. On the Import screen, choose what you want (notes, cards, questions, coding challenges or code files), the language it should write in and, if you like, the topic, write or paste the material, then copy the instructions, which already contain it, and paste the agent's reply back. The same screen opens from the **Import** button of any topic. Atlas Learn checks the content before saving it. You can also write it yourself.

If your agent supports MCP, such as Claude Code, it can add content directly, with no copying and pasting. The AI agents screen shows the command to connect it. It can add and search, but it cannot delete anything, you can undo what it imported, and you can switch its reading and writing off for each profile.

The coding challenges category asks your agent for new challenges. A challenge from outside the app can contain code someone else wrote. Importing it runs nothing, and the app asks you to read the code before running it. There is no full sandbox yet, so only run code you understand.

If you already use Atlas Learn, open Challenges and press **Add example challenges** to get the 31 examples.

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

No license has been chosen yet.
