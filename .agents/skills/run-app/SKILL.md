---
name: run-app
description: Start, restart or move the running Atlas Learn desktop app during development. Use when asked to run, launch, restart or show the app, when work moves to another worktree, when asked for an alternative app for a branch, while the app is running and code changes, or when a change must be seen in the running app.
---

# Run the app

While the app is running, keep it up to date: run `pnpm tauri dev` from the worktree being changed, so the interface hot reloads and Rust changes rebuild and restart it. If work moves to another worktree, restart it from there. After a change, confirm the running app picked it up and report build errors.

## 1. Find what is already running

Only one dev server fits: Vite uses port 1420 with `strictPort`, so a second `pnpm tauri dev` fails.

- `lsof -nP -iTCP:1420 -sTCP:LISTEN` shows the Vite process; `ps -axo pid,command | grep -E 'tauri dev|vite|target/debug/Atlas Learn'` shows which worktree it runs from (the path in the command).
- The database in use: `ps -wwE -p <app pid> | tr ' ' '\n' | grep ATLAS_LEARN_DB` (macOS) or `lsof -p <app pid> | grep '\.db'`.
- If it belongs to another agent or the user and is not from your worktree, do not stop it. Ask first.

## 2. Know which data it uses

- A development run keeps its data in `.dev-data/` at the root of the checkout or worktree it runs from, laid out like a home folder, and never in the released app's folders (`docs/development.md`, "Released and development builds"). Each worktree has its own, deleted with the worktree.
- To take test data along to another worktree, point both at one file with `ATLAS_LEARN_DB=<temp dir>/atlas-dev.db`, or copy `.dev-data/` while neither app runs. If a running app already uses `ATLAS_LEARN_DB`, keep it.
- A checkout from before this layout opens the released app's data without `ATLAS_LEARN_DB`: check that `crates/core/src/location.rs` is there, and set the variable if it is not.
- A new database is seeded with the example studies on first start.
- Never share a target directory between checkouts (no `CARGO_TARGET_DIR` pointing at another's `target/`): the build can run the other checkout's code and paths.
- A database from a newer schema is refused at start (see `change-database-schema`).

## 3. Start it

From `apps/desktop` of the worktree being changed, after `pnpm install` if `node_modules` is missing:

```sh
pnpm tauri dev > <temp dir>/tauri-dev.log 2>&1
```

Run it in the background. Svelte and CSS changes hot reload; Rust changes rebuild and restart the app (in-memory state such as the current screen is lost, data stays).

**An alternative app for a branch.** When asked to run an alternative app for a specific branch, the person only wants to know which branch the app came from, and to run it beside the others. Start it from that branch's worktree, on its own port (its worktree already has its own data), and leave every other running app alone:

```sh
pnpm tauri dev --config '{"build":{"devUrl":"http://localhost:<free port>","beforeDevCommand":"pnpm exec vite --port <free port>"}}'
```

Check the port is free first (`lsof -nP -iTCP:<port> -sTCP:LISTEN`). Say in the reply which branch, worktree and port it runs from. A development build also names its branch in the window title, with "not committed" while tracked files have changes (`docs/development.md`); nothing else is needed to identify it.

To move to another worktree: stop the old one (only if it is yours or you were told to), then start from the new worktree.

## 4. Check the log

The app writes no log file of its own; the output of `pnpm tauri dev` is the log. Read it after starting and after each change:

- Vite: `hmr update` lines, or Svelte compile errors.
- Cargo: `error[E...]` lines mean the old binary is still running.
- Start failures: `could not open the database`, `Port 1420 is already in use`.

Report build errors, and confirm the running app picked up the change before saying it works. To verify it properly, use the `verify-ui` skill.
