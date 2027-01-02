---
name: create-component
description: Write or change a Svelte 5 component in the Atlas Learn desktop app (apps/desktop/src). Use when adding a screen, panel, editor or other component, when adding or changing any interface text, label, message or translation, or when changing how a component loads data, renders content or handles unsaved edits.
---

# Create a component

Components live in the folder of their feature in `apps/desktop/src/lib/` (PascalCase `.svelte`; the folders are in `docs/architecture.md`) and are mounted from `App.svelte` or `shell/Workspace.svelte`. A piece several features use goes in `ui/`; neither `ui/` nor the files at the root of `lib/` import from a feature folder, and folders never import each other in a circle. Logic that can be tested without the DOM goes in a plain `.ts` module beside them (as `notes/toolbar.ts` and `notes/languages.ts`), with its test in `apps/desktop/tests/` (see `create-test`).

## Svelte 5 runes only

- Props: `let { topic, done }: { topic: number; done: () => void } = $props();` with an inline type. Callbacks are props (`done`, `close`, `select`), not events.
- State with `$state`, computed values with `$derived`. Event handlers as attributes: `onclick={...}`.
- Shared state goes in a `.svelte.ts` module, as `unsaved.svelte.ts` does.

## Talking to the backend

- Call only through `api` in `src/lib/api.ts`, with its types (`Topic`, `Item`, `Prompt`, `Failure`...). Never call `invoke` from a component. A new command is added there first (see `add-tauri-command`).
- Catch errors with `failure(e)` and show `failure(e).message` (and `details` when there are any) in `<p class="bad">`.
- Guard actions against double clicks with a `busy` flag, as `Drill.svelte` does with `once`.

## Load data once, not in `$effect`

Load in `onMount` (or once at the top of the script), not in an `$effect`. An `$effect` reruns whenever anything it reads changes: in `Drill.svelte` it reloaded the drill queue each time the topic counts refreshed after an answer, which skipped items. `App.svelte` already remounts the screen with `` {#key `${view}:${current.id}`} `` when the view or topic changes. Keep `$effect` for syncing with the DOM or outside state (highlighting in `Markdown.svelte`, `unsaved.dirty` in `NoteEditor.svelte`).

## Render content safely

All study content is untrusted (it may come from an agent that read hostile pages).

- Render Markdown and formulas only with `<Markdown source={...} />`, which uses `render` from `markdown.ts` (raw HTML escaped, links and images shown as text, DOMPurify, KaTeX with its default `trust: false`).
- Everything else as plain text with `{value}`. No `{@html}` anywhere except `Markdown.svelte`; no `innerHTML`.
- Never load remote URLs; the CSP in `tauri.conf.json` blocks them anyway.

## Styling

- Use the classes and tokens in `src/app.css`: `--bg`, `--panel`, `--line`, `--text`, `--muted`, `--accent`, `--good`, `--bad` (they cover light and dark), and classes such as `.panel`, `.actions`, `.muted`, `.bad`, `button.primary`.
- Add new shared rules to `app.css`; no hard-coded colors, no CSS frameworks, no inline `<script>`.
- Interface text is never written in the markup. Add a key to `src/lib/i18n/en.ts`, then the same key to `pt-BR.ts` and `es.ts` (typed `Record<Entry, string>`, so a missing one fails `pnpm check`), and show it with `t("area.name")` from `i18n.svelte.ts`. This covers `title`, `aria-label`, `placeholder`, `alt` and `label` too; `no-literal-text.test.ts` fails on literal text in any `.svelte` file.
- Keep strings short and whole, never built from pieces. Variable parts are `{name}` parameters: `t("key", { name })`. Plurals use `key.one` and `key.other` and a `count` parameter. Dates and numbers go through `formatDate` and `formatNumber`. Code in a text uses backticks and `codeSpans(text)`; never `{@html}`.
- Do not translate study content, code samples or proper names (Atlas Learn, Lua, JavaScript, Markdown, JSON). If one must stay as is, add it to the allowed list in `no-literal-text.test.ts`.
- Keep the same wording for the same term across screens; copy it from the existing keys instead of inventing a new one.
- Translation of plain labels may go to a light-level agent (`model-levels`) using the glossary in the existing dictionaries.
- For interface text, update `CHANGELOG.md` only for new screens or languages, and `docs/i18n.md` when the mechanism changes.

## Accessibility

- Real `<button>`s for actions and `<label>` around inputs. Do not remove the `:focus-visible` outline.
- Give icon-only controls, toolbars and regions an `aria-label` (see `NoteEditor.svelte`). Dialogs get a `role` (`alertdialog` for the unsaved-changes prompt).
- Everything must work with the keyboard alone.

## Docs and help

Read `docs/i18n.md`, `docs/themes.md` and `docs/shortcuts.md` when the component touches them, and update them in the same branch.

A new screen or a feature people use needs a help article in all three languages, in the same branch (`write-help-article`).

## Unsaved changes

A component that edits text sets `unsaved.dirty` while its content differs from what it opened with, and clears `dirty` and `pending` when it closes (see `NoteEditor.svelte`). Navigation that could lose edits goes through `leave(() => ...)` from `unsaved.svelte.ts`; `App.svelte` shows the "Discard unsaved changes?" prompt.

Then run `pnpm format`, `pnpm lint`, `pnpm knip`, `pnpm check`, `pnpm test`, `pnpm build` and the `verify-ui` skill. In `verify-ui`, look at the screen in all three languages (the picker is in the sidebar): longer texts must not break the layout.
