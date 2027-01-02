# Saved code

A `code` item (`kind = 'code'`) keeps several source files in a [topic](topics.md), to read, edit and run. It is keyed, revised, moved and merged like other items, with no schema change. It is never drilled or examined. Running is an explicit action in the editor, see [Running](#running).

## Rules

- Title (120 characters), optional Markdown description (20,000), tags and 1 to 20 files of `name` and `content`.
- A name is a label, never a path, and nothing is written to disk under it. 100 characters at most; no `/` or `\`, not `.` or `..`, no outer spaces, no control, text-direction or other invisible formatting characters (Unicode category Cf, such as zero-width spaces and the byte order mark). This also refuses zero-width joiners, so emoji sequences and some Persian or Indic names are not accepted as file names; names are labels only. Other look-alikes (Hangul fillers, odd spaces) are not covered. Unique within the item, ignoring case, after NFC.
- Content may be empty. 100,000 bytes per file and 500,000 per item, counted as UTF-8. Control characters other than line breaks, tabs and form feeds are refused.
- Content is stored as written, not converted to NFC like other text.

## App

- Browsing lists the title, description and file names. `code_item` returns the contents when one is opened.
- `create_code` and `update_item` save, through import validation. A stale save is refused.
- Highlighting is chosen by file name, among the languages in `@codemirror/language-data`.
- The scratchpad can save its script as a new item in a topic.
- Each file opened keeps its own editor, hidden while another file shows, so cursor, scroll and undo history survive switching files and renaming one (a rename only changes the highlighting). Deleting a file drops its editor.
- The file list is an accessible horizontal tab strip above the editor, with an add-file button at its end (Left and Right arrow keys, `aria-selected`). Each tab has a close button beside it (a sibling, not inside the tab; none when one file is left). Closing any tab asks first and names that file; Escape keeps it. F2 or a double-click renames in place, Delete asks to close. A rename commits on Enter or blur, reverts on Escape, and an invalid name shows an inline error and keeps the old one. `checkFileName` (in `codeDraft.ts`) mirrors the core's rules (NFC, 100 characters counted as code points, no path characters, no control or invisible characters, unique ignoring case) only to help early; the save still goes through core validation. Adding a file starts a rename of the new tab. Nothing is saved until Save. A file that is new or differs from the opened one shows a dot with a text equivalent. Ctrl-PageUp and Ctrl-PageDown switch file, and the focus follows to the new file's editor or tab. The unsaved check compares files one by one, not the whole draft as text.
- A file whose line breaks are mixed, or are lone CR, opens read-only with a notice and is saved unchanged. A file with only CRLF or only LF is edited and saved with the same break. The scratchpad and challenge editors are not locked.
- Duplicates on import are found by hashing JSON with every object's keys sorted, so field order in stored rows does not matter.
- Suggestions are words in the file plus, for a file the runner can run (see `runLanguage`), the names the sandbox really has. The list follows a renamed file without reopening the editor.

Each save stores a full copy of the item, all files included, as a revision. Up to 500 KB per save, with no pruning yet, so the database grows with repeated edits of large items.

## Running

- A new item starts as `main.lua` (a picker offers `main.js`); a new file is named after the first file's extension (`untitled.lua`). Opened from a code block of a note in another language, it starts with that block's text in one file (`example.py`, `snippet.txt`) and no language picker ([code blocks in notes](editor.md#code-blocks-in-notes)).
- Run runs **only the open file**, with the text in the editor, saved or not, in the language of its extension (`.lua`; `.js`, `.mjs`, `.cjs`). Any other name has Run disabled with the reason. Other files are not loaded: the sandbox has no `require` or modules.
- Run and Mod-Enter exist only on that button and key. Nothing runs on open, save, import, preview or switching tabs. Run never saves or changes the draft.
- Run goes through the scratchpad's runner (`run_script`, same limits, see [code runner](code-runner.md)). It is disabled above the runner's 102,400 bytes; a note shows above the saved-file limit of 100,000 bytes. A script that is already running elsewhere answers `script_busy`, shown translated, and never stops the other run.
- The output panel sits beside the editor (below it in a narrow window) and is labelled with the file name the run started with.
- **Code from outside.** `code_item` returns `own`: true only when the item's first revision came from a batch with source `edit`, the source of `create_code` and of a script saved from the scratchpad. Seeds, GitHub studies, pasted and file imports (`app`), agents and unknown sources are false, and so is a missing or dangling revision. Editing imported code never makes it own. Code that is not own runs only after the user ticks "I have read this code". The tick is the screen's, kept in memory, keyed by profile, item, revision and a hash of the files, so another item, a saved edit or swapped text is not covered. It is never saved, and nothing enforces it below the interface (as for challenges). A draft opened from a note's block is a new item made in the app, so it is own: a note that is not own asks for its own tick before the block is opened ([code in notes](security.md#code-in-notes)).

## Examples

The Scratchpad and code items offer an **Examples** menu (`ExamplePicker.svelte`) of short programs for Lua and JavaScript, from basic values to coroutines, metatables, classes, generators, async and more.

- The text of each example is a plain file in `apps/desktop/src/lib/code/examples/<language>/<id>.lua|.js`, original to this project, with an `<id>.out` sidecar holding the exact output. `examples.ts` is the index (titles and descriptions are dictionary keys in all three interface languages) and loads one text on demand as its own chunk. Folders hold only those two languages.
- `crates/runner/tests/example_files.rs` runs every file through the real runner and compares the output with the sidecar, so an example that stops working in the sandbox fails the build. Examples use no clock or randomness, no timers, modules or `Intl`.
- Picking replaces the whole editor text in one undoable transaction (Undo brings the old text back) and never runs anything, renames the file or changes its language. If the text was changed from its starting text, one confirm step comes first (Escape cancels). The example's line breaks follow the file's.
- In a code item the list follows the open file's extension (`runLanguage`); the menu is off for other file types, for a read-only file and while a script runs. In the Scratchpad it follows the language select.

## Layout and the shared editor

The Scratchpad, the challenge page and code items use one `CodeWorkbench`: the editor, a language label, a status bar (line and column in characters, UTF-8 size, LF/CRLF/mixed, a wrap switch), Run and Stop, and the consent gate. They share one run session (`runSession.svelte.ts`: one run at a time, refusals as text, stop on leaving, late results dropped, the runner's own messages translated). A run shows as running (Stop, disabled controls, old output cleared) only after 200 ms, so a quick one does not flicker; this covers the buttons under a note's code too. Wrap and font size (Mod-plus, Mod-minus, Mod-0 inside an editor) are stored per device. The title, description and tags of a code item fold away under a button; a save error about them opens them again.

Not included: running several files together, folders, reading from or writing to disk, search across files.
