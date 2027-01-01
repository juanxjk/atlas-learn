<p align="center"><img src="assets/logo.svg" alt="Atlas Learn logo" width="128"></p>

# Atlas Learn

**Organize what you study, then drill it until it sticks.**

Atlas Learn is an open-source desktop app that keeps your study material in one place and helps you review it. Your data stays on your computer, with no account needed. The app goes online only for videos in notes and to import studies from GitHub (see below).

> [!WARNING]
> **Beta.** Expect bugs. Your data is kept: each new release migrates data from older released versions. A development build, made from unreleased code, is alpha and may change or break your data.

## Features

- **Notes** in Markdown, with formulas and colored code, organized in topics inside topics.
- **Cards and multiple-choice questions**, drilled with spaced repetition, which brings weak spots back sooner. A wrong answer comes with an explanation. Mark what you already know as learned to leave it out of drills and exams.
- **Exams** with a score and a review of your answers.
- **Videos** in your notes: put a YouTube, Vimeo, Dailymotion or Rumble link on its own line and watch it there (Dailymotion videos open in your browser). Get a YouTube transcript only if you want it.
- **Highlights** in your notes, with comments. Track the words you are learning and turn them into cards.
- **Drawings** with the built-in Excalidraw editor, offline. Paste Mermaid text to get an editable diagram.
- **Coding practice** in Lua and JavaScript: a scratchpad, runnable code files saved in your topics, and 31 coding challenges checked against hidden tests.
- **Sharing** through public GitHub repositories: import someone else's study, or save yours to publish.
- **Profiles**, each a folder you can keep anywhere, such as another disk. They keep things tidy but are not private: there are no passwords. You can back one up to a zip file or folder and restore it.
- **Example studies** to start with: math, programming, and reading in English and Spanish.

Scripts run on your computer, only when you ask. They get no file or network functions, but this is not a full sandbox. Code from someone else, such as a shared study or an AI agent, never runs on import, and the app asks you to read it before you run it. A restored backup or an added profile folder is trusted like your own, so use only ones you trust. Only run code you understand.

See the [roadmap](ROADMAP.md) for what comes next and the [changelog](CHANGELOG.md) for what changed.

## What goes online

- **Video titles and pictures** are fetched from YouTube, Vimeo, Dailymotion or Rumble as soon as a note with a video is shown. This is on by default; turn it off in Settings, Privacy.
- **Playing a video** loads its site's player, which connects to that site (and, for YouTube, to Google) and may contact other services of its own.
- **Transcripts** are asked of YouTube, and **studies** are downloaded from GitHub, only when you press the button.
- Some buttons open a web page in your browser: a Dailymotion video, the project and its author.

The app never sends your notes. An AI agent you use with it may send what it reads to its own service.

## Bring your own AI

Atlas Learn calls no AI provider. Use the agent you already have to turn your material into notes, cards, questions, code files or coding challenges:

- **Copy and paste:** the Import screen writes the instructions for your agent. Paste the reply back, and it is checked before anything is saved.
- **MCP:** agents that support it can search and add notes, cards, questions and coding challenges directly. They cannot delete, you can undo what they imported, and you switch their reading and writing on or off for each profile.

## Languages

Your study content can be in any language. The interface is in English, Brazilian Portuguese or Spanish: it follows your system language, and you can change it in Settings. Your notes and cards are never translated.

## Documentation

How the app works, for people and AI agents who want to change it, is in [docs](docs/README.md). Inside the app, Help explains how to use it.

## Where it runs

Linux, Windows and macOS. So far it has only been tried on macOS.

## Download and install

Download the installer for your system from the [releases page](https://github.com/juanxjk/atlas-learn/releases). You can also build the app yourself (below).

The installers are not signed with a developer certificate, so your system warns you. Only continue with a file you got from this repository, after checking it.

The installers are for 64-bit Intel or AMD computers on Windows and Linux, and for both Apple silicon and Intel Macs.

**Check the file.** Download the `SHA256SUMS-<system>.txt` of your system into the same folder as the installer, then:

- macOS: `shasum -a 256 -c --ignore-missing SHA256SUMS-macos.txt`
- Linux: `sha256sum -c --ignore-missing SHA256SUMS-linux.txt`
- Windows (PowerShell): run `Get-FileHash <file>` and compare the result with the line for that file in `SHA256SUMS-windows.txt` (capital or small letters do not matter).

On macOS and Linux, the line for your file must end in `OK`.

The checksum shows the download is complete and matches the list. It does not prove who made it.

**Check who built it** (from version 0.1.1; 0.1.0 has checksums only). Each installer has a signed build record on GitHub. With [GitHub CLI](https://cli.github.com) 2.102.0 or newer (older versions have security flaws in this command), signed in (`gh auth login`, any GitHub account), run this on one line, with the name of your file and its version in place of `X.Y.Z`:

```sh
gh attestation verify <file> --repo juanxjk/atlas-learn --signer-workflow juanxjk/atlas-learn/.github/workflows/build.yml --source-ref refs/tags/vX.Y.Z
```

It must report that verification succeeded: the file was built by this repository's build workflow from that release. It does not show that the app is free of faults, and your system still warns you, as the installer is not signed.

**Install.**

- **macOS** (`.dmg`): drag Atlas Learn to Applications and open it once. After the warning, go to System Settings, Privacy & Security, and choose **Open Anyway**.
- **Windows** (`-setup.exe` or `.msi`): on "Windows protected your PC", choose **More info**, then **Run anyway**. Smart App Control and some work computers block unsigned apps with no such button.
- **Linux**: run `sudo apt install ./<file>.deb` or `sudo dnf install ./<file>.rpm`. Linux builds need a system at least as new as Ubuntu 22.04 or Debian 12.

To report a security problem, see the [security policy](SECURITY.md).

## Try it

You need Rust and Node.js (versions are listed in `.tool-versions`), pnpm and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

### Run

```sh
cd apps/desktop
pnpm install
pnpm tauri dev
```

The first run compiles the Rust side and takes a few minutes. After that the interface reloads as you edit it, and Rust changes rebuild and restart the app. It keeps its data in `.dev-data/` in your copy of the project, apart from the installed app.

### Build

To build the app yourself:

```sh
cd apps/desktop
pnpm install
pnpm tauri build
```

This builds the interface and the Rust code, then packages an installer for the system you are on. You'll find it under `target/release/bundle/` at the repository root. Installers are unsigned.

A build made this way is **Atlas Learn Dev**, which keeps its own data. To build the released app, check out the tag of a version (`vM.m.p`), change nothing and run `pnpm tauri build --config src-tauri/tauri.released.conf.json`.

Installers for Linux, Windows and macOS can also be built on GitHub: open Actions, choose **build**, then **Run workflow**.

### Check your changes

```sh
cd apps/desktop && pnpm format:check && pnpm lint && pnpm knip && pnpm check && pnpm test   # interface
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test   # Rust, from the repository root
```

## License

Atlas Learn is free software under the GNU Affero General Public License, version 3 or any later version (AGPL-3.0-or-later). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
