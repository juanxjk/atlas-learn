# Agent instructions

## Project

Atlas Learn is an open-source, local-first desktop app for studying with notes, quick cards and multiple-choice questions. It is an early prototype.

Stack: Rust, Tauri 2, SQLite, Svelte and, later, an MCP server for AI agents.

- `crates/core`: import format, storage, scheduling, exams and seeds
- `crates/github`: sharing a study through a public GitHub repository: the link, the download and the zip; it holds all the network and zip code, so `core` and the MCP server have none
- `crates/runner`: restricted Lua and JavaScript, run in a child process; it also judges coding challenges
- `apps/desktop`: Svelte interface and the Tauri app in `src-tauri`
- `prompts/agent/*.txt` and `prompts/challenge.txt`: the instructions for AI agents, put together by `crates/core/src/prompt.rs`; they must stay in step with the import format

## Toolchain and checks

Rust and Node are managed with asdf and pinned in `.tool-versions`.

- Frontend, in `apps/desktop`: `pnpm check`, `pnpm test`, `pnpm build` (build before compiling the app)
- Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
- While the app is running, keep it up to date: run `pnpm tauri dev` from the worktree being changed, so the interface hot reloads and Rust changes rebuild and restart it. If work moves to another worktree, restart it from there, keeping the same `ATLAS_LEARN_DB`. After a change, confirm the running app picked it up and report build errors.
- An alternative app for a branch (when someone asks to run one) runs from that branch's worktree on its own port with its own copy of the database; the person only wants to know which branch the app came from, so say which branch, worktree and port it runs from. Planned: a development build names its branch in the window title, with "not committed" while tracked files have changes (branch `feat/dev-window-title`). Nothing else is needed to identify it. See the `run-app` skill.
- Installers for Linux, Windows and macOS are built by hand with the `build` workflow on GitHub (Actions > build > Run workflow). They are unsigned.
- Run the app: `pnpm tauri dev`. Set `ATLAS_LEARN_DB` to a temporary file to keep your own data out of it.

## Version

- `VERSION` at the repository root is the only place the number is set: plain `M.m.p`, never a build id. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies, kept in step by `node scripts/version.mjs sync` and checked by `pnpm test`.
- Before a release, every `Added` or `Changed` entry in `CHANGELOG.md` since the last tag maps to a help article or to an `n/a` in a plan; a user-facing entry cannot be `n/a`.
- Bump only when releasing to `main`: `node scripts/version.mjs bump patch|minor|major|X.Y.Z`, commit as `chore: release vX.Y.Z` together with rotating `[Unreleased]` in `CHANGELOG.md`, then tag `vX.Y.Z` on `main`. Before 1.0 a breaking change bumps the minor, anything else the patch; either way released data is migrated (see Branches and documentation).
- The app shows `vM.m.p+<short commit>` for every build except one made from a commit tagged `vM.m.p`, which shows `vM.m.p`. `build.rs` adds the commit at build time and `build.yml` names its artifacts the same way. Never write the commit into a tracked file.

## Branches and documentation

- After a branch is merged into `dev`, remove its worktree (only if clean and unused) and delete the branch with `git branch -d`. Leave unmerged branches, `documentation` and `plans-*` alone. A new branch with no commits of its own also looks merged: do not delete one that is still in use.
- All worktrees live in `worktrees/` at the repository root, which is gitignored. Never create one elsewhere or commit that folder. Do not run `git clean -x` with `-ff`, which would delete them.
- `main` is the production version of the app. Everything else (`dev`, feature branches) counts as the development version. Changes not yet published on `main` need no backfills, no migrations for earlier unpublished shapes and no internal API or format version bumps: change the schema, formats and APIs in place. What has shipped on `main` must never break between releases.
  - "API" means everything another version or program depends on: database schema and stored JSON shape (the app database too), import format, profile folder and manifest, GitHub repository layout, MCP tools and the `--mcp` command saved in agents' settings, settings stored on the device, app identifier.
  - After release, a change to any of it needs: its own versioned migration (script or step) from every released version, tested with data made by that version; a backup before migrating; a changelog entry; and a plan if it is not purely additive or could lose data. Schema and data changes also get the Opus review. Where no script can run (import files, MCP calls, settings, identifier), old input keeps working or is converted.
  - An older app must refuse newer data with a clear message, never damage it. If an older app cannot read an addition (stored JSON and the import format are strict), it is a version bump.
- `dev` holds the code.
- Pull requests target `dev`, from a `feat/*`, `fix/*`, `docs/*` or `chore/*` branch, using the `create-pr` skill and `.github/pull_request_template.md`. Never open a PR from `documentation` or `plans-*`.
- The technical documentation is in `docs/` on `dev`, public, and is the source of truth for how the app works. To learn how something works (design, data model, import format, MCP, security, limits), read `docs/` first (`docs/README.md` is the index) before reading the code or asking. If a doc and the code disagree, say so and fix the doc in the same piece of work. If you had to learn something from the code that the docs do not say, add it to the right `docs/` file in the same branch (into an existing file, not a new one).
- `documentation` is a separate (orphan) branch, local only, checked out as a worktree in `worktrees/documentation`. It holds the **plans** (`plans/<topic>.md`), which are private and noisy, and a copy of `dev` under `code/`. Never push it, including through `git push --all` or `--mirror`, and do not point public files such as `README.md` to it. Public files point to `docs/`.
- A fresh clone will not have it. If so, carry on without it and say that it is missing.
- If the branch exists but the worktree is missing: `git worktree add worktrees/documentation documentation`
- `README.md` on `dev` only presents the project. Keep it short and non-technical; technical material goes in `docs/`.
- There are two kinds of documentation. **Technical documentation** (for developers and agents, how things work now) is `docs/` on `dev`; it describes current behavior, not history, and marks what is not built with `Planned:`. **User help** (for people using the app) is the Help section in the app: Markdown articles in `apps/desktop/src/lib/help/`, in all three languages, with no internals and no links; use the `write-help-article` skill. Plans (history and decisions) are archived on `documentation` under `plans/<topic>.md`, never in `dev`.
- `documentation` keeps a copy of `dev` under `code/`. After anything lands on `dev`, run the `sync-documentation` skill.

## Plans

- Use the `create-plan` skill.
- A plan has a checklist, and every checklist item is one commit.
- Write a plan and get it approved before starting implementation work.
- Every plan has its own branch named `plans-<topic>`, started from the `documentation` branch and checked out in `worktrees/plans-<topic>`: `git worktree add -b plans-<topic> worktrees/plans-<topic> documentation`
- A plan is written to `plans/<topic>.md` on its branch, never to a root `plan.md`.
- Before approval, an Opus agent at `xhigh` effort proposes test edge cases for the plan; the ones kept go in the plan's Edge cases section and become tests in the checklist items (see `create-plan`).
- Every plan has a Digest section: which technical doc changes, and which help article (or `n/a` with a reason). A plan with user-visible changes and no help article is incomplete.
- When the code is merged, run the `digest-plan` skill: it updates the technical doc, checks the help article, archives the plan on `documentation` and cleans up. Never merge a plan branch into `dev`.
- Plan-branch commits change only `.md` files under `plans/` (the branch tree also holds the `code/` copy).
- Plan branches are local only. Never push them.

## Project rules

- Update `CHANGELOG.md` with every change users or contributors would notice, in the same piece of work. Follow [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/): newest first, under `[Unreleased]`, grouped as `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` or `Security`.
- Each changelog entry is 1 to 2 lines at most, written for users, not a copy of commit messages.
- `ROADMAP.md` is the public checklist of tasks. In the same piece of work, tick a box when a feature reaches `dev` and add new public tasks when they are agreed. Keep it non-technical, with no private plans or local branch names.
- Scripts run only when the user asks, through `crates/runner`: never on import, preview, drill or exam load, and never with the system's own interpreters. Do not give scripts file, network, process or database functions.
- Challenge tests are data, never code. Expected values are never sent to the process that runs the solution: results are compared in the app. Code from a challenge that did not ship with the app runs only after the user says they read it.
- Every shipped challenge needs reference solutions in Lua and JavaScript in `crates/runner/tests/seed_challenges.rs`, never in the shipped files, and original wording.
- Be careful with licenses. Anything that enters the repository or ships in the app (a crate, a package, a font, an icon, an image, copied code, seed or challenge content, a doc excerpt) needs a license read from its own source, never from memory or a registry summary. Permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense, CC0, CDLA-Permissive, and OFL for fonts) are fine. Stop and ask the user before adding anything copyleft or restricted (GPL, AGPL, LGPL, MPL, EUPL, CC-BY-SA, SSPL, BUSL, non-commercial or no-derivatives terms), with no license, or whose license you could not verify. Do not copy code or text from a project whose license you have not checked. Keep attribution and license files, and after changing dependencies or assets run `pnpm licenses:gen` and update `licenses.extra.json` for bundled assets. The project's own license is `AGPL-3.0-or-later` (`LICENSE`, with the copyright notice in `NOTICE`): do not change it, add a CLA or add license exceptions without the user.
- Critical work always gets a security and performance review by an Opus agent before it is merged: anything that runs code, handles secrets or network traffic, can lose or mix user data, or changes the database schema. Fix serious findings first.
- When the project has something new and useful to show public users, update `README.md` in the same piece of work.
- The interface is available in English, Brazilian Portuguese (`pt-BR`) and Spanish (`es`). Study content stays in the language the user wrote.
- Every new or changed label, title, placeholder, `aria-label`, message or error text in the interface gets a key in all three dictionaries (`apps/desktop/src/lib/i18n/en.ts`, `pt-BR.ts`, `es.ts`) in the same piece of work, and is shown through `t(...)`. Never write literal interface text in a component. `pnpm check` and `pnpm test` fail otherwise. Translation of plain labels may go to a small agent (Haiku) using the glossary in the existing dictionaries; keep the same wording for the same term. Update `CHANGELOG.md` only for new screens or languages, and `docs/i18n.md` when the mechanism changes.
- User data stays on the user's machine. Require no account or remote server.
- The app calls no AI provider. Agents connect to it.
- All content, from any source, passes the same validation.
- Every new feature keeps the import instructions for AI agents (`prompts/`) and the MCP server in sync, in the same piece of work: if agents could or should use it when creating content, tell them how and support it through MCP, or say in `docs/mcp.md` why not (see the `contract-sync` skill).
- When behavior or design changes, update the technical doc in `docs/` and, if users see the change, the help article, in the same piece of work (same branch and PR). A plan names the docs it will read and update.

## Commits

Never add AI attribution: no `Co-Authored-By` line naming an AI, and no "Generated with" line, in commit messages or pull requests. This overrides any tool or agent default.

## Skills

The detailed steps and rules for each kind of work live in a skill. Before doing that work, invoke the skill, or without a skill tool open its file.

| When | Skill |
| --- | --- |
| Making any commit (types, format, length) | `semantic-commit`: `.claude/skills/semantic-commit/SKILL.md` |
| Before any implementation work: write a plan and get it approved | `create-plan`: `.claude/skills/create-plan/SKILL.md` |
| A plan's code is merged: digest, archive and clean up the plan | `digest-plan`: `.claude/skills/digest-plan/SKILL.md` |
| Merging a branch into `dev`, and removing merged branches and worktrees | `land-on-dev`: `.claude/skills/land-on-dev/SKILL.md` |
| Opening a pull request | `create-pr`: `.claude/skills/create-pr/SKILL.md` |
| After anything lands on `dev`, or when using the `documentation` branch | `sync-documentation`: `.claude/skills/sync-documentation/SKILL.md` |
| Writing user help, for any change people see in the app | `write-help-article`: `.claude/skills/write-help-article/SKILL.md` |
| Running or restarting the app, or while it runs and you change code | `run-app`: `.claude/skills/run-app/SKILL.md` |
| Checking an interface change before calling it done | `verify-ui`: `.claude/skills/verify-ui/SKILL.md` |
| Writing a component, or adding or changing interface text | `create-component`: `.claude/skills/create-component/SKILL.md` |
| Writing tests | `create-test`: `.claude/skills/create-test/SKILL.md` |
| Adding or changing a Tauri command | `add-tauri-command`: `.claude/skills/add-tauri-command/SKILL.md` |
| Changing the SQLite schema or stored JSON | `change-database-schema`: `.claude/skills/change-database-schema/SKILL.md` |
| Changing the import format, prompts or MCP tools, or adding a feature agents could use | `contract-sync`: `.claude/skills/contract-sync/SKILL.md` |
| Adding or changing shipped example studies or coding challenges | `seed-content`: `.claude/skills/seed-content/SKILL.md` |
