# Note editor

Notes can be created and edited in the app.

- CodeMirror 6 editor for Markdown with a formatting toolbar. The editor and the rendered preview are two tabs (`role="tablist"`, arrow keys move between them), not side by side. The choice is remembered on the device in `localStorage` (`atlas-learn.noteView`, see `noteView.ts`), never in study data. The editor stays mounted while the preview shows, so text, cursor and undo history survive a switch; the preview renders only while shown.
- Fenced code blocks are highlighted for the languages in `@codemirror/language-data`, in the editor and wherever content is shown. Others stay plain.
- Code in notes is only displayed. Running code is a separate, explicit action in the [scratchpad](code-runner.md). Blocks over 20,000 characters are shown without highlighting.
- Language support is loaded on demand from files inside the app.
- A note needs a title to be stored, so the interface fills in an empty one before saving (`noteTitle.ts`): a title that was typed is only trimmed and NFC-normalized, never shortened (core sets no length limit on note titles beyond the general text limit). Otherwise the first line of the body with text, with Markdown marks, code fences, formula fences and rules removed, control characters replaced and cut to 120 characters, else "Untitled note" in the interface language. The title field shows that text as its placeholder. The import format and MCP still require a title: the fallback is made in the app, before the call, and `core` validation is unchanged.
- Tags are shown as chips (`Tag.svelte`, `TagList.svelte`) in Browse for notes, cards and questions, and in the challenge list. Chips are plain text, escaped by Svelte.
- A save goes through import validation, adds a revision and keeps the `key`. A stale save is refused.
- Leaving with unsaved text asks first. Closing the window does not yet ask.

## Editor setup (notes and scripts)

`editorSetup.ts` is the one CodeMirror setup shared by the note editor (`CodeEditor.svelte`) and the script editor (`ScriptEditor.svelte`, used by the scratchpad and the challenge runner).

- Tab and Shift-Tab indent and dedent. Brackets and quotes close, matching brackets show, Mod-F searches. Esc then Tab leaves the editor; the hint names Ctrl-M, or Shift-Alt-M on a Mac, for turning Tab focus on and off.
- Suggestions: Tab takes the highlighted one, Enter always inserts a new line (the completion's own keymap is off, because typing `end` then Enter must not take a suggestion).
- Scripts also suggest words already in the file and the names a script can use. The names come from `src/lib/sandboxGlobals.json`, written from the real sandbox by `crates/runner/tests/sandbox_globals.rs`; the test fails when the file is stale (`UPDATE_SANDBOX_GLOBALS=1 cargo test sandbox_globals` refreshes it). Removed functions (`load`, `require`, `io`...) are never offered, and nothing is run to compute them. JavaScript never suggests webview globals.
- Notes suggest the language after an opening code fence, from the same list as the code block picker, but not on closing fences. Notes do not suggest prose words or HTML tags.
- CodeMirror's own texts (search panel, suggestion list) go through `EditorState.phrases` with `editor.*` keys in en, pt-BR and es, in the editor's language compartment, so a language change reaches open editors.

## Cards and questions

Existing cards and multiple-choice questions can be edited from the topic view, with plain text fields and a live preview. Front, back, question, options, the correct option, explanations and tags can change; options can be added or removed.

- A save follows the same rules as a note: import validation, a new revision, the same `key`, and a stale save is refused. An unchanged save adds nothing.
- The schedule and review log are untouched, even when the correct option changes. Past exams keep the revision they showed.
- Tags left untouched are saved as stored, so a tag containing a comma is not split.
- The command is `update_item`. It takes a card, question or [code item](code-files.md); notes use `update_note`.

Not included: creating cards or questions in the app, deleting, images, autosave.
