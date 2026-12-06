---
name: verify-ui
description: Check an Atlas Learn interface change in a real build before calling it done. Use after changing anything in apps/desktop (Svelte, CSS, api.ts, tauri.conf.json) and before reporting a UI change as working, tested or verified.
---

# Verify a UI change

Checks and commands are in `AGENTS.md`. This skill covers what those checks miss. To start or restart the app, use the `run-app` skill.

## 1. Build fresh

- `pnpm check`, `pnpm test` and `pnpm build` in `apps/desktop` before looking at anything. `dist/` is only what the last `pnpm build` produced; never test an old `dist/`.
- After `pnpm install` or a dependency change, if the dev server shows two copies of a package (for example CodeMirror's "Unrecognized extension value ... multiple instances of @codemirror/state", an "Outdated Optimize Dep" error, or a blank window), stop the dev server you started, delete `apps/desktop/node_modules/.vite` and start it again. Do not stop an instance someone else is using (see `run-app`).

## 2. Run whole flows to the end

A screen that opens is not a flow that works. Follow each changed path to its last step:

- Drill: answer every item in the queue, both right and wrong, until it is empty. Check the "N of M" counter never skips or repeats and the topic counts in the sidebar update.
- Exam: answer, leave one blank, submit, read the review.
- Import: a valid payload, an invalid one (errors listed), a missing topic, an existing key.
- Notes: create, edit, save, cancel with changes (the "Discard unsaved changes?" guard), switch topic with changes.
- Content: Markdown, `$...$` and `$$...$$` formulas, fenced code, and hostile text (`<script>`, `<img onerror>`, `javascript:` links). Nothing may execute or load.

## 3. Use the engine the app ships with

Tauri uses the system webview: WebKit (WKWebView) on macOS, WebKitGTK on Linux, WebView2 (Chromium) on Windows. A check in Chrome alone does not cover the Mac.

- Best: the real app from `pnpm tauri dev`.
- Browser-only checks: run them in a WebKit browser too (Safari, or Playwright's WebKit if you have it; the project does not install Playwright).

## 4. Know what the dev setup hides

- `devCsp` in `apps/desktop/src-tauri/tauri.conf.json` is looser than `csp`: it allows inline scripts and the Vite websocket. Something that works in `tauri dev` can be blocked in a built app. If the change touches CSP, fonts, styles, workers or anything inline, also check a build (`pnpm tauri build`, done by hand only when needed).
- Vite on `http://localhost:1420` in a plain browser has no Tauri backend: every `invoke` fails. A page with a mocked `invoke` tests layout only, not command names, argument names or errors. Command wiring is checked only in the real app.

## 5. Report

Always end with what was verified and how (app, browser, engine, build or dev), and a plain list of what was **not** verified: engines not tried, flows not finished, a build not made, platforms not run (Linux and Windows have not been tried).
