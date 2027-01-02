# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project intends to follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2027-01-01

### Changed

- Development builds are now `Atlas Learn Dev`, with their own data and settings, and never use the installed app's.
- The installed app no longer keeps a profile, or saves a backup or exported study, in a development
  build's data folder.
- From 0.1.1, you can check that a downloaded installer was built by this project, with `gh attestation verify`.
- For contributors: the code is in a folder per feature and tests are in folders of their own ([where to find what](docs/architecture.md#folders)).

### Fixed

- Ctrl+PageUp and Ctrl+PageDown in a code item keep working after the first switch.
- Cmd+K or Ctrl+K opens the command picker while a highlight’s note panel is open; a typed note is saved.
- Highlighting or erasing next to bold or italic text that starts or ends with punctuation is refused
  less often; some cases, such as erasing only the bold words inside a longer highlight, still are.
- Topic names are no longer cut to a letter in a small window; the row’s other buttons are in its “…” menu.
- Deleting a topic and moving its content no longer says both that nothing is destroyed and that it cannot be undone.

## [0.1.0] - 2026-12-30

The first release, a beta: expect bugs. Your data is kept, and each new release migrates data from older released versions.

### Added

- A desktop app for studying with notes, quick cards and multiple-choice questions, kept on your computer with no account.
- Topics inside topics, which you can create, rename, fold, reorder, move and merge from the sidebar or a topic's menu.
- A Markdown note editor with formulas, colored code, a preview, tags and shortcuts. Content is shown without raw HTML, remote images or links.
- Cards and questions you write or edit by hand, and a type icon and a filter by text or type in each topic.
- Drilling with spaced repetition, explanations for wrong answers, Skip and keyboard shortcuts, with at most 20 new items a day. Mark what you know as learned.
- Exams from one or more topics, with a score and a review. Leaving one before you submit asks first.
- Highlights written into your notes, with colors and comments; mark words to learn or known, see them all in one list and make cards from them.
- Copy a note as Markdown, with its highlights.
- Videos in notes from YouTube, Vimeo, Rumble and Dailymotion (which opens in your browser), with YouTube transcripts on request. A time like `[1:30]` jumps there (YouTube, Vimeo).
- Video titles and pictures load from the video's site by themselves; you can turn this off in Settings, Privacy.
- Drawings made offline with the built-in Excalidraw editor, which turns Mermaid flowcharts and sequence diagrams into shapes. Import `.excalidraw` files.
- A Lua and JavaScript scratchpad, code saved in topics with up to 20 files, ready-made examples, and code blocks you run from a note.
- 31 coding challenges in Lua and JavaScript, with hidden tests and timing. You pick which ones to add, and can get new ones from your AI.
- Scripts run only when you ask, with time and memory limits and no file or network functions. This is not a full sandbox.
- A shared study's or AI agent's code asks you to read it first. Restored backups and added folders are trusted like yours, after a warning.
- Import notes, cards, questions, challenges or code from your AI by copy and paste or a file, checked before saving (5 MB at most).
- AI agents that support MCP can search and add notes, cards, questions and challenges. You can undo that; writing starts off.
- Share your notes, cards, questions, challenges, code and drawings as a public GitHub repository, or import someone else's study as a new profile.
- Separate profiles, each a folder you can keep anywhere. They have no passwords.
- Back up a profile to a zip file or folder and restore it as a new profile. Backups are not encrypted; restore only ones you trust.
- A Trash for deleted items and topics, and a warning before closing the app or leaving with unsaved work.
- Example studies in math, programming and reading in English and Spanish, and a Welcome tour.
- A command picker (Cmd+K or Ctrl+K), color themes including light and dark, and a window that reopens as you left it.
- The interface in English, Brazilian Portuguese and Spanish, with Help guides inside the app.
- Unsigned installers for Linux (`.deb` and `.rpm`), Windows and macOS, with checksum files and install steps. So far the app has been tried only on macOS.
- Free software under the GNU AGPL, version 3 or later, with the licenses of what it uses shown in Settings, About.

[Unreleased]: https://github.com/juanxjk/atlas-learn/compare/v0.1.1...dev
[0.1.1]: https://github.com/juanxjk/atlas-learn/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/juanxjk/atlas-learn/releases/tag/v0.1.0
