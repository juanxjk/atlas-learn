# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project intends to follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Nothing has been released yet. This lists what is in the `dev` branch.

### Added

- Right-click a topic in the sidebar (or use its “…” button, or Shift+F10) for a menu of everything you can do with it.
- Back up a profile to a zip file or folder, and restore it as a new profile. A running backup can be cancelled.
- Help guides on organizing topics, drawings and coding challenges, and the other guides are brought up to date.
- Help guides on deleting and restoring, and on Settings and About; the other guides are corrected to match the app.
- New challenges from AI on the Challenges page, and AI agents connected directly (MCP) can add coding challenges. Their code runs only after you say you read it.
- Each exam now keeps its settings (topics, number of questions, learned ones included), ready for a later score history.
- A security policy, install steps for the unsigned installers and checksum files for each installer build.
- Settings, About can show the license texts of the app and of the packages and fonts it is built from.
- Delete notes, cards, questions, challenges, drawings, code items and whole topics. They go to a Trash, where you can restore them or delete them permanently.
- When a reply is refused, Copy a fix request for your AI gives you a message that asks for a corrected one.
- After an import, Open topic takes you to the items.
- Filter the items of a topic by text and by type.
- A challenge in a topic shows its example inputs and expected outputs, and how many tests are hidden.
- New card and New question on a topic, to write your own without an AI agent.
- Leaving an exam that you have not submitted now asks first, so your answers are not lost by accident.
- Closing the window, or Quit on macOS, now asks first when unsaved text, Scratchpad text or challenge solutions would be lost.
- For contributors: automatic checks of code format, likely mistakes and known flaws in dependencies (`docs/development.md`).
- For contributors: `node scripts/coverage.mjs` reports the test coverage of the interface and the Rust code, and lists the files no test covers.
- Up and down arrows on each topic in the sidebar reorder it without opening its menu.
- Each item in a topic shows an icon for its type: note, card, question, challenge, drawing or code.
- For contributors: `pnpm seed:refresh` reloads the example studies into the default profile's database, keeping the old file.
- Atlas Learn is now free software under the GNU Affero General Public License, version 3 or later (AGPL-3.0-or-later).
- Run a Lua or JavaScript code block of a note right from the note, with its output under it, or open any code block in the Scratchpad or a new code item. Code from an imported note runs or opens only after you tick that you read it.
- Videos in notes (YouTube, Vimeo, Dailymotion and Rumble): a video link alone on a line of a note becomes a video, as many as you like. A Transcript button under each one gets what is said, only when you press it; click a line or a time to jump there. Each video shows its title and picture before it plays (turn this off in Settings, Privacy); the player loads when you click it.
- An Examples menu in the Scratchpad and in code items with ready-made Lua and JavaScript programs, from the basics to coroutines, classes and generators. Picking one fills the editor, and Undo brings your text back.
- Run the code of a code item with Run or Cmd/Ctrl+Enter, one Lua or JavaScript file at a time, with its output beside the editor. Code that did not start in the app runs only after you tick that you read it.
- A Help guide on writing and running code.
- Development builds show their git branch in the window title, with "not committed" while it has uncommitted changes.
- Track what you are learning with your highlights: mark a word to learn or known (or every word of a selection at once), see how many words you know, list all your highlights across notes on a new Highlights screen, and make cards from highlighted words with their notes, never twice for the same word.
- Example reading texts for language learning, in English and in Spanish, under a new Languages topic. Only a new database gets them.
- Highlights for any subject, written into the note's own text (`==text==`) so editing around or inside them never breaks them: select words or whole lines to highlight them, add notes and colors, use a highlighter pen with a default color, erase part of one, highlight every occurrence of a word, remove many at once with an Undo, and copy the Markdown without the notes.
- Tags on notes are now pills: type a tag and press Enter or comma to add it, click its cross or press Backspace to remove it. The tag field is clearer, with a visible focus and larger targets.
- Fold and unfold topics with the arrow in the sidebar, and put topics in your own order with Move up and Move down in a topic's menu. New topics go last.
- A command picker, opened with Cmd+K or Ctrl+K or the search button above the topics: type to jump to a topic or screen, or start an action such as Drill or Import, or change the theme or language.
- Skip an item during a drill with the Skip button or the S key. It comes back at the end of the session, and nothing is recorded for it.
- The window remembers its size, position and maximized state, so it opens as you left it.
- A note saved without a title is named after the first line of its text, so saving no longer fails.
- Tags show as small labels on notes, cards, questions and challenges.
- A Help guide on writing notes.
- Share your own study: save a profile's notes, cards and questions as a folder you can publish as a public GitHub repository. Content that came with the app is left out.
- Import a study shared as a public GitHub repository: paste its link on the Profiles screen, check what it holds, and it becomes a new profile. Nothing of yours is sent, and nothing is saved until you confirm.
- A Help section in the sidebar with short guides in English, Portuguese and Spanish: getting started, importing from an AI agent, studying, exams and profiles.
- Pasting an AI reply into Import now works with a code block or words around it, and the instructions ask the AI for one code block. Text that is not JSON says where it breaks, and tells you to use the code block's Copy button.
- Save code with several files in a topic, kept as written (Windows line breaks too), and edit it with syntax highlighting. A file with mixed line breaks opens read-only.
- Code files keep their own cursor and undo history when you switch, show which files are unsaved, and switch with Ctrl-PageUp and Ctrl-PageDown.
- Save the scratchpad's script into a topic.
- A Code category in the import instructions asks your AI agent for code files, which import like other content.
- Better editors: Tab indents, brackets and quotes close, and Ctrl/Cmd-F searches. Scripts suggest words and the Lua and JavaScript library names, notes suggest code block languages.
- Development builds show their commit next to the version (for example `v0.1.0+7e5c93f`), and the version now lives in a single `VERSION` file.
- Import instructions for your AI agent for one category only (notes, cards, questions or coding challenges), in the language, topic, amount and difficulty you pick, with the material you want imported written into the instructions and a live preview. Your choices are remembered, and every topic has an Import button.
- AI agents that support MCP can read, search and add notes, cards and questions to a profile. The AI agents tab of Settings shows the settings entry to connect one, for any agent. The app updates when an agent adds content.
- Undo an AI agent's import from the AI agents screen, which keeps anything you reviewed or changed since, and switch agent reading and writing off for each profile. A new profile, the first one of a new install included, starts with writing off.
- A "Welcome" topic on first start: a short tour of topics, notes, drilling, exams, drawings, challenges, import and settings, with cards and questions to try.
- Mark notes, cards and questions as learned. They are dimmed and listed last, can be hidden, and drills and exams leave them out unless you include them.
- A profile from an earlier build is upgraded when opened, after a copy is saved in a `backups` folder beside it.
- Desktop app for studying with notes, quick cards and multiple-choice questions, with formulas.
- Drilling with spaced repetition, explaining wrong answers.
- Exam mode with a score and a review at the end.
- Import by file or paste, checked before saving, with a prompt for your own AI agent.
- Topics inside topics, which you can create, rename, move, merge and delete from the sidebar.
- Markdown note editor with a preview tab, formatting buttons and code highlighting.
- Edit your cards and multiple-choice questions, with a preview. Review progress is kept.
- Drawings in a topic, made offline with the Excalidraw editor, with a preview and `.excalidraw` file import.
- The About page lists the licenses of the packages, libraries and fonts the app uses.
- Turn Mermaid flowcharts and sequence diagrams into editable shapes from the drawing editor's More tools menu.
- The interface is available in English, Brazilian Portuguese and Spanish. It follows your system language, and you can change it in Settings.
- Separate profiles, each with its own topics and progress (no passwords).
- Each profile is a folder with its database and files, kept wherever you choose. Create a profile in a folder you pick, open a folder that already holds one, choose which profile opens at start, and remove a profile from the list without deleting anything. Your existing profiles are copied into this layout on first start, and the old files stay where they were.
- Profiles screen to create, rename and switch profiles, showing what each holds and when it was last studied.
- Lua and JavaScript scratchpad that runs scripts with time and memory limits.
- Example studies: basic math, and Python, JavaScript, Rust and Lua for beginners.
- About page with the version, author and project links.
- Pull request template and a `create-pr` skill, so every contributor opens PRs the same way.
- Coding challenges in Lua or JavaScript, with 31 examples, hidden tests, timing and solved marks.
- A second agent prompt on the import screen, to ask for new coding challenges.
- Manual workflow to build installers for Linux, Windows and macOS.
- Keyboard shortcuts for drilling, shown under each card and question.
- Note editor shortcuts: Cmd or Ctrl + S saves, Esc cancels when you are not typing in a field.
- Color themes: light, dark, black and white, developer and colorful, or follow your system (default).
- New app icon: a white card with an "A" over a stack of study cards.
- The logo now shows next to the app name at the top of the sidebar.
- Contributing guide, code of conduct, and bug report and feature request templates on GitHub.

### Changed

- The note editor’s Preview shows highlights and their notes but no longer changes them: highlight in the topic’s list.
- In the note editor, Edit and Preview are now two small buttons floating at the top right of the text, in sight while you scroll.
- Cards and multiple-choice questions use the same tags field as notes: tags show as labels you add and remove one by one.
- The data formats are settled for 0.1. Profiles and backups made by earlier development builds no longer open; their files are left as they are.
- The app identifier is now `io.github.juanxjk.atlaslearn`, so the window position and settings such as language and theme start again.
- Challenges are now called Coding challenges, so the name is clear.
- The Liberation Sans font in drawings is now version 2.1.5, under the SIL Open Font License, instead of the GPL 1.05 one.
- Leaving the Import screen or closing the window now asks first while pasted text has not been imported.
- Importing now starts with Check: you see where the items go and what would be added or replaced, and what replacing deletes, before anything is saved.
- The Import screen asks your AI first: category, language and difficulty are buttons, and the less used options stay closed until you need them.
- Add example challenges now lets you choose which ones to add. A new database starts without them.
- For contributors: skills moved to `.agents/skills`, which any coding agent can use; `node scripts/link-skills.mjs` links them into a folder of its own.
- For contributors: detailed agent instructions now live in their skills, and AGENTS.md links to them.
- Item cards in a topic look lighter, with a round learned button and a quiet footer for their actions.
- A clearer form for creating topics and subtopics, with a visible label and Create and Cancel buttons.
- Every note has a Copy as Markdown button next to Edit, keeping highlights and colors but not the highlight notes.
- For contributors: once a version is released, any change to its data or APIs needs a tested migration, so releases never break each other.
- Settings has a cleaner look: underlined tabs, settings grouped in rows, and switches for on/off options.
- The Scratchpad, challenges and code items share one editor with a status bar (line, column, size), a wrap switch and text size keys. In a code item the files are tabs you can close and rename in place, the details fold away, new items start as `main.lua` with a title already filled in, and tags are pills.
- Challenges, Scratchpad and Words now sit together on a new Study tools page, grouped by Programming and Languages. Import stays in the sidebar.
- The script and code editors look like a code editor: roomier text, a shaded line-number gutter, a highlighted current line, matching brackets and fold arrows.
- About and AI agents are now tabs of Settings, next to General, instead of separate screens.
- The note editor shows the editor or the preview in two tabs instead of side by side, and remembers your choice.
- For contributors: the technical documentation is now public in `docs/`, and agents and contributors are told to read it first and update it with their code.
- For contributors: finished plans are now digested into technical docs and in-app help articles, and pull requests ask for the help article of a user-visible change.
- The version number now shows next to About in the sidebar.
- The app now shows its name as "Atlas Learn" instead of "atlas-learn" in the menu bar and Dock.
- A cleaner, flat look with vivid colors in light and dark. The light/dark and theme choices still work.
- The interface is now styled with Tailwind CSS instead of one hand-written stylesheet.
- A new Settings screen, opened from the sidebar, holds the color theme, language and profile switcher, which used to sit in the sidebar.
- The app starts even if no profile can be opened, for example when a profile is on a drive that is not connected, and shows the Profiles screen.

### Removed

- The notice about AI-written code, on the About screen and in the README.

### Fixed

- Refusals that still showed in English, such as those about code items, exams, videos and imports, are now shown in Portuguese and Spanish.
- A note typed in a highlight’s panel is now saved when you leave by keyboard, Open under a code block or closing the window.
- Building installers no longer fails after a version bump: every part of the app now gets the new number.
- A slow save or load no longer closes, or takes the place of, an editor or name box you opened meanwhile.
- A code file name you are still typing is no longer lost when you save or quit.
- The message about a copy with an unfinished change now says what to do when it is your only copy; Help has the steps.
- A tag typed but not yet added now counts as unsaved in notes and code items, and Save keeps it, so it is no longer lost.
- An emptied or replaced profile database is refused instead of started over, and a profile with a damaged `profile.json` is found again after the list of profiles is lost.
- A profile folder holding another profile's data is no longer backed up or moved under the wrong name, and adding a copied profile either works or lists nothing.
- Content, databases, profiles and shared studies from a newer version of the app are refused with a message that says so, and left unchanged.
- "Use my earlier code" no longer files the code it replaces under the wrong language.
- A profile whose database writes a column or table name in another letter case now opens, backs up and restores instead of failing.
- If the app's list of profiles is lost, the profiles found again no longer let AI agents read or write them until you allow it.
- Cancelling a restore now stops the copying at once, and quitting no longer waits to clean up old copies.
- Restoring a backup no longer fails as "damaged" when the app's data folder is reached through a link.
- Two zip backups made in the same second no longer make one of them fail.
- A zip backup cut short leaves a visible "zip-unfinished" file, not a hidden one.
- A JavaScript script that runs out of memory and carries on is now reported as an error.

- A JavaScript run whose promise fails, for one by running out of memory, is reported as an error, not a success.
- A challenge solution you typed is kept when the challenge is replaced, and you can take it back.
- Checking an import now warns about code inside quotes and lists, and no longer says you edited an item whose key was only renamed.
- Merging topics that hold a damaged item now shows an error instead of failing without one.
- For users of earlier development builds: the database is copied to `backups/` before the old video table is removed.
- A paragraph selected with a double or triple click can be highlighted, noted and marked again, also next to code, formulas or videos, or at the end of a note.
- A paragraph that ends in a link can be highlighted, and To learn or Known marks every part of a selection that inline code or a link splits.
- Highlighting near a link whose address has brackets no longer writes into the address, and a stray `)` after a link no longer hides a highlight.
- A paragraph with a bare web address, even in brackets or quotes or with parentheses of its own, can be highlighted; long runs of link marks no longer slow a note down.
- Text can also be highlighted when an address is stuck to Chinese or Japanese text or to "**Link:**", follows a "=", or follows a stray "<".
- Changing a highlight never changes the text or formatting of a note: a change that would is refused. A word right before a "=" can be highlighted with a color again.
- A highlight across bold or crossed-out text now always shows whole, one awkward spot no longer refuses a whole selection, and highlighting a very long line of stray marks is faster.
- For contributors: the automatic checks no longer fail on Windows line endings or open test databases, or pass over a failed interface test.
- Leaving the Import screen or closing the window while an import is running now says so, instead of saying the pasted text is simply lost.
- A study imported from GitHub now starts with agent writing off, like every other new profile.
- A new item no longer takes the number of one that was removed, so it cannot inherit that item's card links or unsaved work.
- Pressing Import twice no longer imports twice, and a file that is too big or is not plain UTF-8 text is refused with a message.
- The window no longer jumps to the bottom-right corner when the app opens on a monitor with another resolution.
- A note typed in a highlight's panel is no longer lost when you select or click something else, split the highlight or press Undo.
- Selecting from inside bold text that ends in punctuation, such as "(see this)", to past it is highlighted again.
- A selection that includes a math formula now becomes one highlight that paints the formula too; painting over highlights keeps their note, or asks before notes would be lost.
- A highlight with no color now looks the same in every theme, with dark text, as colored highlights do.
- Challenge examples and results keep repeated spaces, and right-to-left arguments stay in their own order.
- In a topic, the buttons at the bottom of each item reach the card's edge instead of leaving a gap under the learned button.
- Help, Settings and the README now say when the app goes online and which sites it contacts, including the video titles and pictures it fetches by itself.
- A quick run no longer makes the output, Run and Stop flicker, in the code editor or under a note's code.
- Text in a list or quote that also holds a code block can be highlighted again.
- Saving a note no longer deletes a highlight's note or status while its id is still in the text, even if it is not read as a highlight.
- A highlight mark written inside code in a quote or a list, indented code included, shows as written. Highlights after such a block, or after a stray backtick, no longer disappear.
- Importing many large items no longer freezes the app for many seconds.
- Imports larger than 5 MB are refused at once, with a message to split them.

### Security

- A crafted import, agent message, shared study, backup or profile folder can no longer crash the app with deeply nested data.
- A reserved object key in a challenge test, drawing or profile file can no longer leave it unreadable.
- AI agents connected directly (MCP) are refused a profile whose database is not laid out as the app writes it.
- Opening a profile folder now refuses a database the app did not write, and copying a profile follows no links.
- Content is shown without raw HTML, remote images or clickable links.
- Crafted formulas and extreme nesting are shown as text instead of freezing the window.
- Scripts get no file or network functions. This is not a full sandbox.
- Challenges that did not ship with the app ask you to read their code before running it.
- Updated the built-in SQLite, which could show leftover app memory when reading a crafted database from elsewhere.

[Unreleased]: https://github.com/juanxjk/atlas-learn/commits/dev
