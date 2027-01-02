# Agent instructions

## Project

Atlas Learn is an open-source, local-first desktop app for studying with notes, quick cards and multiple-choice questions. Released versions are beta.

Stack: Rust, Tauri 2, SQLite, Svelte and an MCP server for AI agents.

- `crates/core`: import format, storage, scheduling, exams and seeds
- `crates/github`: sharing a study through a public GitHub repository: the link, the download and the zip
- `crates/video`: videos in notes: the pasted link, the preview and the transcript
- `crates/mcp`: the MCP server AI agents connect to, over stdio; it has no network code
- Network code lives only in `github` and `video`, so `core` and the MCP server have none
- `crates/archive`: zip files (the checks every zip passes, and the zip form of a profile backup); no network code, and not used by `core` or the MCP server
- `crates/runner`: restricted Lua and JavaScript, run in a child process; it also judges coding challenges
- `apps/desktop`: Svelte interface (`src/lib`, a folder per feature) and the Tauri app in `src-tauri` (`src/commands`, a file per area)
- Tests are never beside the code: `apps/desktop/tests`, `crates/<crate>/tests`, with tests of private Rust code in `tests/unit`, and cases both languages share in `testdata` (`create-test`)
- Where to find what: `docs/architecture.md`, "Folders"
- `prompts/agent/*.txt` and `prompts/challenge.txt`: the instructions for AI agents, put together by `crates/core/src/content/prompt.rs`; they must stay in step with the import format

## Toolchain and checks

Rust and Node are managed with asdf and pinned in `.tool-versions`.

- Frontend, in `apps/desktop`: `pnpm format:check` (`pnpm format` fixes), `pnpm lint`, `pnpm knip`, `pnpm check`, `pnpm test`, `pnpm build` (build before compiling the app)
- Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
- Dependencies: `cargo audit` and, in `apps/desktop`, `pnpm audit`; `cargo machete` by hand after removing code or changing dependencies (`docs/development.md`, "Code checks")
- Run the app: `pnpm tauri dev`. It keeps its data in the checkout's `.dev-data/` (see `run-app` below).
- Development builds must never share a default location with the released app: anything new that is kept per user goes through `crates/core/src/location.rs` (`docs/development.md`).

## Version

`VERSION` at the repository root is the only place the number is set (the other files are copies); never write the commit into a tracked file, and bump only when releasing (`release`).

## Git and branches

- `dev` holds the code; work happens on a `feat/*`, `fix/*`, `docs/*` or `chore/*` branch and pull requests target `dev` (except release ones and fixes on a release branch, see `release`). `main` is the production version of the app; everything else (`dev`, feature branches) counts as the development version.
- Releases, patches included, go from `dev`. Only once `dev` holds work for the next minor does a patch go from `release/vMAJOR.MINOR` (`release/v0.1`), cut from the released tag. Ask the user before creating one, never delete one, and copy its fixes back into `dev` (`release`).
- Start a coding agent in the main checkout or a code worktree: `plans-*` and `documentation` worktrees hold the rules and skills only under `code/`. Never start code work in the `backlog` worktree or branch from `backlog`.
- All worktrees live in `worktrees/` at the repository root, which is gitignored. Never create one elsewhere or commit that folder. Do not run `git clean -x` with `-ff`, which would delete them.
- `documentation` (an orphan branch with the private plans), `plans-*` and `backlog` (internal tasks) are local only. Never push them, including through `git push --all` or `--mirror`, never open a PR from them, and never merge a plan branch or `backlog` into `dev`. Do not point public files such as `README.md` to `documentation` or `backlog`; public files point to `docs/`. A fresh clone does not have `documentation` or `backlog`: carry on without them and say which is missing.
- `backlog` starts from `dev` and keeps its files in `backlog/`, which never appears on `dev`. After anything lands on `dev`, merge `dev` into it (`sync-documentation`). Never delete it.
- After a branch is merged into `dev`, you may clean it up (remove its worktree and delete the branch) when that is useful and it is no longer used.
- When cleaning up after a merge, leave unmerged branches, `release/*`, `documentation`, `plans-*`, `backlog` and anything in use alone (`land-on-dev`). Only `digest-plan` removes a plan branch.

## Released versions

- A released version is Beta, never alpha: expect bugs, but the user's data is kept, and every new release migrates data from older released versions. Only development builds (unpublished changes, version with `+<commit>`) are alpha and may change or break data.
- Changes not yet published on `main` need no backfills, no migrations for earlier unpublished shapes and no internal API or format version bumps: change the schema, formats and APIs in place. What has shipped, on `main` or in a patch tagged on a `release/*` branch, must never break between releases.
  - "API" means everything another version or program depends on: database schema and stored JSON shape (the app database too), import format, profile folder and manifest, backup folder and zip with `backup.json`, GitHub repository layout, MCP tools and the `--mcp` command saved in agents' settings, settings stored on the device, app identifier.
  - After release, a change to any of it needs: its own versioned migration (script or step) from every released version, tested with data made by that version; a backup before migrating; a changelog entry; and a plan if it is not purely additive or could lose data. Schema and data changes also get the independent review (`model-levels`: a fresh high-level agent, never yourself). Where no script can run (import files, MCP calls, settings, identifier), old input keeps working or is converted.
  - An older app must refuse newer data with a clear message, never damage it. If an older app cannot read an addition (stored JSON and the import format are strict), it is a version bump.

## Documentation

- The technical documentation is in `docs/` on `dev`, public, and is the source of truth for how the app works. To learn how something works (design, data model, import format, MCP, security, limits), read `docs/` first (`docs/README.md` is the index) before reading the code or asking. If a doc and the code disagree, say so and fix the doc in the same piece of work. If you had to learn something from the code that the docs do not say, add it to the right `docs/` file in the same branch (into an existing file, not a new one).
- Technical docs are for developers and agents: they describe current behavior, not history, and mark what is not built with `Planned:`. User help is for people using the app (`write-help-article`).
- When behavior or design changes, update the technical doc in `docs/` and, if users see the change, the help article, in the same piece of work (same branch and PR).
- `README.md` on `dev` only presents the project. Keep it short and non-technical; technical material goes in `docs/`. When the project has something new and useful to show public users, update it in the same piece of work.

## Project rules

- Update `CHANGELOG.md` with every change users or contributors would notice, in the same piece of work. Follow [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/): newest first, under `[Unreleased]`, grouped as `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` or `Security`.
- Each changelog entry is 1 to 2 lines at most, written for users, not a copy of commit messages.
- `ROADMAP.md` is the public checklist of important features, the ones that matter to people using the app: no cleanup, sweeps, chores, CI, tooling or refactors. In the same piece of work, tick a box when a feature reaches `dev` and add new feature tasks when they are agreed. After a release is published, remove the completed items it contains (`CHANGELOG.md` records them; `release`). Keep it non-technical, with no private plans or local branch names. Internal tasks are filed on the `backlog` branch (`worktrees/backlog/backlog/`), not there.
- Scripts run only when the user asks, through `crates/runner`: never on import, preview, drill or exam load, and never with the system's own interpreters. Do not give scripts file, network, process or database functions.
- Challenge tests are data, never code. Expected values are never sent to the process that runs the solution: results are compared in the app. Code from a challenge that did not ship with the app runs only after the user says they read it. The one exception, decided by the user: a restored backup or added profile folder is trusted like the user's own, with a warning.
- Be careful with licenses. Anything that enters the repository or ships in the app (a crate, a package, a font, an icon, an image, copied code, seed or challenge content, a doc excerpt) needs a license read from its own source, never from memory or a registry summary. Permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense, CC0, CDLA-Permissive, and OFL for fonts) are fine. Stop and ask the user before adding anything copyleft or restricted (GPL, AGPL, LGPL, MPL, EUPL, CC-BY-SA, SSPL, BUSL, non-commercial or no-derivatives terms), with no license, or whose license you could not verify. One case needs no prior approval: copyleft whose copyright holders' official linking exception, read at its source, removes the copyleft duties for the way we use it. Record it under "Accepted copyleft" in `docs/licenses.md` and say so in your report. An exception for compiled or linked output does not cover copying source into the repository. Do not copy code or text from a project whose license you have not checked. Keep attribution and license files, and after changing dependencies or assets run `pnpm licenses:gen` and update `licenses.extra.json` for bundled assets. The project's own license is `AGPL-3.0-or-later` (`LICENSE`, with the copyright notice in `NOTICE`): do not change it, add a CLA or add license exceptions without the user.
- Critical work always gets a security and performance review by a fresh high-level agent that did not do the work, never by yourself (`model-levels`), before it is merged: anything that runs code, handles secrets or network traffic, can lose or mix user data, or changes the database schema. Fix serious findings first.
- The interface is available in English, Brazilian Portuguese (`pt-BR`) and Spanish (`es`). Study content stays in the language the user wrote.
- Every new or changed label, title, placeholder, `aria-label`, message or error text in the interface gets a key in all three dictionaries (`apps/desktop/src/lib/i18n/en.ts`, `pt-BR.ts`, `es.ts`) in the same piece of work, and is shown through `t(...)`. Never write literal interface text in a component. `pnpm check` and `pnpm test` fail otherwise. Details: `create-component`.
- User data stays on the user's machine. Require no account or remote server.
- The app calls no AI provider. Agents connect to it.
- All content, from any source, passes the same validation.
- Every new feature keeps the import instructions for AI agents (`prompts/`) and the MCP server in sync, in the same piece of work: if agents could or should use it when creating content, tell them how and support it through MCP, or say in `docs/mcp.md` why not (see the `contract-sync` skill).

## Comments

- Comment what the code cannot say: why, a limit or unit, a guarantee, a security reason, a trap. Do not restate the code, and leave no commented-out code.
- Describe how things are now: no history ("no longer", "any more"), and nothing a reader of `dev` cannot open, such as a plan, its case numbers or a task.
- A stale comment is a bug. A change in behavior includes searching for the comments elsewhere that describe it. Avoid counts and lists that will grow; name the constant, function or doc instead. If a comment and the code disagree, find out which is right before editing either.
- Rust: `//!` says what a file is for and what it guarantees; `///` where the name and signature are not enough; `SAFETY:` on every `unsafe`.
- TypeScript: `/** */` on an export under the same test, without repeating its types.
- Svelte: the component's purpose at the top of the script, notes on props in the props type, and comments in markup only to say why.

## Commits

Never add AI attribution: no `Co-Authored-By` line naming an AI, and no "Generated with" line, in commit messages or pull requests. This overrides any tool or agent default.

## Skills

The detailed steps and rules for each kind of work live in a skill. Before doing that work, invoke the skill, or without a skill tool open its file.

The project works with any coding agent. Skills live in `.agents/skills`: edit and stage them there. If your agent looks for skills only in a folder of its own, make sure `<that folder>/skills` exists in the checkout you are working in: each clone and each worktree needs its own, and an agent may list another checkout's skills instead. Run `node scripts/link-skills.mjs .<that folder>` to link it (never commit the link). `.agents/linked` lists the folders already set up; if one of them lost its link, run the script with no argument. Until the session restarts, open the skill files by path. In rules and skills, name no model or tool of one vendor outside `model-levels`, and use only `name` and `description` in skill frontmatter. Everywhere else too (app, help, README, docs, changelog): name several agents or vendors, or none, never just one.

| When | Skill |
| --- | --- |
| Making any commit (types, format, length) | `semantic-commit`: `.agents/skills/semantic-commit/SKILL.md` |
| Before any implementation work: write a plan and get it approved | `create-plan`: `.agents/skills/create-plan/SKILL.md` |
| A plan's code is merged: digest, archive and clean up the plan | `digest-plan`: `.agents/skills/digest-plan/SKILL.md` |
| Merging a branch into `dev`, and removing merged branches and worktrees | `land-on-dev`: `.agents/skills/land-on-dev/SKILL.md` |
| Opening a pull request | `create-pr`: `.agents/skills/create-pr/SKILL.md` |
| After anything lands on `dev`, or when using the `documentation` or `backlog` branch | `sync-documentation`: `.agents/skills/sync-documentation/SKILL.md` |
| Writing user help, for any change people see in the app | `write-help-article`: `.agents/skills/write-help-article/SKILL.md` |
| Releasing to `main`, changing the version or building installers | `release`: `.agents/skills/release/SKILL.md` |
| Running or restarting the app, or while it runs and you change code | `run-app`: `.agents/skills/run-app/SKILL.md` |
| Checking an interface change before calling it done | `verify-ui`: `.agents/skills/verify-ui/SKILL.md` |
| Writing a component, or adding or changing interface text | `create-component`: `.agents/skills/create-component/SKILL.md` |
| Writing tests | `create-test`: `.agents/skills/create-test/SKILL.md` |
| Adding or changing a Tauri command | `add-tauri-command`: `.agents/skills/add-tauri-command/SKILL.md` |
| Changing the SQLite schema or stored JSON | `change-database-schema`: `.agents/skills/change-database-schema/SKILL.md` |
| Changing the import format, prompts or MCP tools, or adding a feature agents could use | `contract-sync`: `.agents/skills/contract-sync/SKILL.md` |
| Adding or changing shipped example studies or coding challenges | `seed-content`: `.agents/skills/seed-content/SKILL.md` |
| Starting another agent, or when a rule names a model level | `model-levels`: `.agents/skills/model-levels/SKILL.md` |
