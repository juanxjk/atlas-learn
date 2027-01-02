# Development

Rust and Node are managed with asdf (`.tool-versions`).

## Coding agents

The project works with any coding agent. The rules are in `AGENTS.md` and the skills in `.agents/skills/`, one folder per skill. Model names are only in the `model-levels` skill.

An agent that looks for skills only in a folder of its own needs a link there, made once in each clone and each worktree (without it, an agent may load another checkout's skills):

```sh
node scripts/link-skills.mjs .<your agent's folder>
```

The link is not committed, is ignored by git and is always in step with `.agents/skills`. On Windows it is a junction, so no special rights are needed (not tried on Windows yet). Checking out a commit from before the skills moved can replace it: run the script with no argument: the folders already set up are listed in `.agents/linked` (local too, with the date and commit of the last run), and each gets its link back.

| Agent | What it needs |
| --- | --- |
| Codex | Nothing: it reads `AGENTS.md` and `.agents/skills` |
| GitHub Copilot | Its documentation says it reads both, with differences between its products; not tried here |
| Claude Code 2.1.281 or later | Run the script with `.claude`. Reads `AGENTS.md` only when there is no `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` in the folder or above it. The repository has none; if you keep a `CLAUDE.local.md`, the rules are not loaded |
| Gemini CLI (its documentation says Antigravity CLI replaced it) | Reads the skills; add `AGENTS.md` to `context.fileName` in its settings |
| Any other | Open `AGENTS.md`; its table gives the path of each skill |

## Reloading

Run the app with `tauri dev` (`cargo tauri dev` with the Cargo CLI).

| What changes | What happens |
| --- | --- |
| Svelte, HTML, CSS | Updated in the open window through Vite's hot module replacement |
| Rust code | The app is recompiled and restarted |

A restart loses in-memory state, such as the current screen. Data saved in SQLite stays.

We do not plan to swap Rust code into a running app. Tools such as [`hot-lib-reloader`](https://github.com/rksm/hot-lib-reloader-rs) or Dioxus's `subsecond` add setup and restrictions, and we have not verified them with Tauri.

## Fast feedback on Rust

- Keep the logic in the `core` crate and test it without opening the app.
- Use [`bacon`](https://github.com/Canop/bacon) to rerun tests on save.

## Code checks

CI (`.github/workflows/checks.yml`) fails on each of these, except `cargo machete`.

| Command | Where | Finds | Configured in |
| --- | --- | --- | --- |
| `pnpm format:check` (`pnpm format` rewrites) | `apps/desktop` | Formatting of the interface code: Prettier, 120 columns | `.prettierrc.json`, `.prettierignore` |
| `pnpm lint` | `apps/desktop` | Likely bugs only, such as a promise nobody handles or raw HTML: ESLint | `eslint.config.js` |
| `pnpm knip` | `apps/desktop` | Unused files, exports and packages: Knip. A second pass without the tests finds unused files, since one test reads every component | `knip.json` |
| `pnpm check` | `apps/desktop` | Types, Svelte, unused variables and parameters | `tsconfig.json` |
| `cargo fmt --check` | root | Formatting of the Rust code | defaults |
| `cargo clippy --all-targets -- -D warnings` | root | Common Rust mistakes; also `unwrap` and `unsafe` without a `SAFETY:` comment in shipped code | the attribute at the top of each crate root |
| `pnpm audit` | `apps/desktop` | Published flaws in npm packages | |
| `cargo audit` | root | Published flaws in Rust crates | `.cargo/audit.toml` |
| `cargo machete` | root, by hand | Rust dependencies no code names | `package.metadata.cargo-machete` |

The two Rust tools are not part of the toolchain. Install the versions used here:

```sh
cargo install --locked cargo-audit --version 0.23.0
cargo install --locked cargo-machete --version 0.9.1   # 0.10.1 does not build with the pinned Rust
```

- The repository-root `scripts/` are not covered by Prettier, ESLint or Knip.
- A file only tests use is listed with `!` in `knip.json`.
- A new lint rule or `eslint-disable` needs a reason: each disable says it after `--`.
- `void call()` marks a promise that is deliberately not awaited, because the called function handles its own failure.
- A new crate root needs the clippy attribute too; without it the two rules are silently off.
- An advisory that cannot be fixed yet is listed in `.cargo/audit.toml` with its reason and what would remove it. `cargo audit` only warns about unmaintained and yanked crates.
- Commits that only reformat are listed in `.git-blame-ignore-revs`. GitHub reads it; locally run `git config blame.ignoreRevsFile .git-blame-ignore-revs` once.

## Refreshing the example data

In `apps/desktop`, with the app closed and agents that use the [MCP server](mcp.md) stopped:

```bash
pnpm seed:refresh
```

It gives the default profile a new database loaded from `crates/core/seeds/`, so edited seeds can be seen without deleting files by hand. Challenges are not seeded: add them from the Coding challenges page (see [coding challenges](challenges.md#adding-examples)). It acts on this checkout's development data (`.dev-data/`), or on the database named by `ATLAS_LEARN_DB`. The old database is not deleted: it stays beside the new one as `profile.before-refresh-<time>-<n>.db`. Other profiles and the profile list are not touched. The new database is built first, so a seed that does not load changes nothing. It refuses while the app has the default profile open or another program holds its database, and when that profile is in a folder of your own (`crates/core/examples/refresh_seed.rs`).

## Test coverage

From the repository root:

```bash
node scripts/coverage.mjs              # frontend and Rust
node scripts/coverage.mjs --frontend   # only apps/desktop/src
node scripts/coverage.mjs --rust       # only the workspace
```

It prints the coverage of each file and the files with none, and writes `coverage/report.md`, with line-by-line pages in `coverage/frontend/` and `coverage/rust/html/`. `coverage/` is gitignored. Nothing is uploaded, no CI job runs it and low coverage never fails it: it exits 1 only when tests fail or a half could not be measured.

The tools are [Vitest's V8 coverage provider](https://vitest.dev/guide/coverage) (`@vitest/coverage-v8` 5.1.2, MIT) and [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov) (0.9.4 tried here, Apache-2.0 OR MIT). Neither ships in the app.

The script installs nothing, and says what is missing. It needs:

- Frontend: `pnpm install` in `apps/desktop` (`@vitest/coverage-v8`, the same version as Vitest).
- Rust: `cargo install --locked cargo-llvm-cov`, `rustup component add llvm-tools-preview`, and `pnpm build` in `apps/desktop` for the Tauri crate. Instrumented builds go to `llvm-cov-target` inside the Cargo target directory (`CARGO_TARGET_DIR` moves it) and take several gigabytes.

Excluded: tests, type declarations, the three interface dictionaries, everything that is not `.ts`, `.svelte` or `.rs` (so also generated JSON), and code outside `apps/desktop/src` and each crate's `src/`. How to read the numbers:

- `#[cfg(test)]` code inside `src/` counts toward the Rust percentages. The tests are not there but in `tests/unit/`, which does not count.
- Code for other operating systems is not compiled, so not measured.
- A script runner child that is killed records nothing, and the challenge judge kills its child when it is done with it, so code that runs in the child can show less than the tests reach. The child starts with an empty environment, so the script points the temporary folder at one of its own and collects the profiles there.
- The frontend run allows 30 seconds per test, since instrumented code is slower.
- A test may read a component as text with `?raw`: `vite.config.ts` keeps that text apart from the component, which would otherwise be left out of the report.

## MCP program

After changing `atlas-learn-mcp`, rebuild it and reconnect it in your agent. A running process keeps the old code.

## Styling

The interface is styled with [Tailwind CSS](https://tailwindcss.com) v4 (`tailwindcss` and `@tailwindcss/vite`, both MIT, pinned in `apps/desktop/package.json`). Everything is built into one CSS file served from `'self'`, so the content security policy is unchanged.

- `src/tailwind.css` is the entry. Layers, lowest first: `theme`, `base`, `legacy`, `utilities`. Utilities win over `legacy` (the remaining `src/app.css`), which is how screens were converted one rule at a time.
- `@theme inline` maps the tokens of `themes.css` to Tailwind colors (`bg-panel`, `text-ink`, `text-muted`, `border-line`, `text-accent`, `text-good`, `text-bad`, `bg-primary`). Because the utilities read the variables at use time, every theme and light/dark keep working. Components use these utilities, never fixed colors.
- Shared pieces are `@utility` blocks in `tailwind.css`: `btn`, `btn-sm`, `btn-primary`, `tool-btn`, `icon-btn`, `nav-item`, `menu-item`, `menu-box`, `field`, `select-field`, `panel`, `actions`, `option`, `example-list`.
- Only a small base layer is added (box-sizing, font inheritance, the focus ring). Tailwind's full reset is not used.
- `src/editor.css` stays outside the layers on purpose. CodeMirror, the syntax token colors and KaTeX add their own unlayered styles, which would win over layered rules.
- `src/app.css` keeps page widths, global type and the hooks the editor rules need (`.editor`, `.solution`, `.scratch`, `.md`). Do not add new screens there: use utilities.
- Look: flat, no shadows or gradients, thin line borders, solid fills, a vivid accent. `theme.test.ts` keeps every color pair at WCAG AA.

## Released and development builds

Only a released build uses the released app's folders. It needs all three: an optimized (release) build, a plain version, and the released identifier, which only `src-tauri/tauri.released.conf.json` gives:

```sh
pnpm tauri build --config src-tauri/tauri.released.conf.json   # on a clean checkout of the tag vM.m.p
```

`build.yml` passes it by itself for a plain version, and fails on a tag that does not give one. The build stops if the file is used for anything else. Everything else is a development build, whatever is unsure included: `tauri.conf.json` alone makes `Atlas Learn Dev` (`io.github.juanxjk.atlaslearn.dev`), which installs beside the released app. A source archive without git needs `ATLAS_RELEASE=1` with the file. A branch cut before this rule, such as a patch branch from an older tag, still builds with the released folders until the change is copied to it.

| | Released | Development from a checkout (debug build: `pnpm tauri dev`, `cargo run`) | Development elsewhere (release profile: `pnpm tauri build`, workflow builds with `+<commit>`) |
| --- | --- | --- | --- |
| Databases and profiles | `<data>/atlas-learn/` | `<checkout>/.dev-data/<data below home>/atlas-learn/` | `<data>/atlas-learn-dev/` |
| Window position | `<config>/io.github.juanxjk.atlaslearn/` | `<checkout>/.dev-data/<config below home>/…atlaslearn.dev/` | `<config>/io.github.juanxjk.atlaslearn.dev/` |
| Webview storage (device settings), macOS | the system's store of the released identifier | a separate store in `~/Library/WebKit/` (macOS 14 or later) | a separate store (macOS 14 or later), and the development identifier |
| Webview storage, Windows and Linux | `<local data>/io.github.juanxjk.atlaslearn/` | in `<checkout>/.dev-data/` | `<local data>/io.github.juanxjk.atlaslearn.dev/` |
| Agent setup | entry `atlas-learn` | entry `atlas-learn-dev`, flag `--development` | as from a checkout |

`<data>`, `<config>` and `<local data>` are the system's folders (on macOS all `~/Library/Application Support`; on Linux `~/.local/share`, `~/.config`; on Windows `AppData\Roaming` and `AppData\Local`). "Below home" is the same path without the home folder, so `.dev-data/` looks like a home folder: on macOS `.dev-data/Library/Application Support/atlas-learn/`. It is worked out from the real location (`crates/core/src/location.rs`), and git ignores it.

- Each checkout and worktree has its own data. Removing a worktree, or `git clean -x`, deletes it. The exception is macOS webview storage (device settings such as the theme), which all development builds share.
- A debug build looks for its checkout around the package folder `cargo run` names, then around the program, and last at the path compiled into it; with none there, as in a copy elsewhere, it uses `atlas-learn-dev`. Optimized builds carry no path and look for none.
- Never share a target directory between checkouts (`CARGO_TARGET_DIR`): Cargo reuses what it built from another one, so a build can run that checkout's code and compiled paths. To clear one that was shared, run `cargo clean`.
- The system keeps some things itself and does not let the app move them: on macOS the webview's store, caches and preferences, and the folder a file dialog last showed.
- `ATLAS_LEARN_DB` names the database in any build, and so can point at any data; the webview and window position stay where the table says.
- The debug-build webview behaviour was checked on macOS only.

## Version

`VERSION` at the repository root is the single source: plain `M.m.p`. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies kept in step by `node scripts/version.mjs sync`; `pnpm test` fails if one drifts. They stay plain so installer metadata (MSI, macOS bundles) stays valid.

- The app shows `vM.m.p` only for a released build (see [Released and development builds](#released-and-development-builds)) and `vM.m.p+<short commit>` for any other (`+dev` or `+unknown` when there is no commit to name). The version is plain only for a commit tagged `vM.m.p` with no changed or new file. `ATLAS_RELEASE=1` forgives changed files on a tagged commit and stands in for git in a source archive, and does nothing else; `ATLAS_BUILD_VERSION` can set a version with a `+`, never a plain one. `src-tauri/channel_rule.rs` holds the rule and `scripts/version.mjs print` repeats it (the `app_version` command returns the result). `build.yml` uses it and names artifacts `atlas-learn-<platform>-<version>`. Build metadata does not change semver precedence, so `0.1.0+abc` and `0.1.0` rank equal.
- The About tab shows a beta notice for a plain `M.m.p` and an alpha notice when the version has a `+` (none until the version is known). A released version is beta: data is kept and each release migrates data from older released versions. A build with unpublished changes is alpha and may change or break data.
- A development build (`debug_assertions`, `pnpm tauri dev`) puts the branch in the window title: `Atlas Learn — <branch>`, with `· not committed` while tracked files have uncommitted changes (`src-tauri/src/dev_title.rs`: it reads the checkout the app runs from with `git`, every 3 seconds; a detached HEAD shows the short commit, untracked files do not count). A release build has no such code: its title is `Atlas Learn`, or `Atlas Learn Dev` when it is not a released one. It lets several running copies, for example one per branch, be told apart.
- Installers: the `build` workflow (run by hand) puts them in one artifact per system, with spaces in file names turned into dots (GitHub does that to release files) and a `SHA256SUMS-<system>.txt` of them. Only `.deb`, `.rpm`, `.msi`, `-setup.exe` and `.dmg` files are collected, each from its own bundle folder; Linux builds `.deb` and `.rpm` only (`docs/licenses.md`, "Open points"). The README says how to check them. From 0.1.1, a separate `attest` job then signs one build provenance attestation that lists every installer (`actions/attest`; the checksum files are not attested). It alone has `id-token: write` and `attestations: write`, and runs no checkout and no project or dependency code, only the artifact download and the action. It runs only if every selected build succeeded (after a failure, **Re-run failed jobs**), and development builds are attested too, so checking a release needs `--source-ref refs/tags/vX.Y.Z` besides the repository and the workflow (the command is in `.github/RELEASE_NOTES_TEMPLATE.md`). It shows which workflow and commit produced a file, not that the build was clean: the build jobs make the files, and all are trusted alike, so one compromised build job can affect any attested file, not only its own system's. The job has not run on GitHub yet. Nothing is signed with a certificate. macOS builds are signed ad hoc (`signingIdentity: "-"`), which Apple Silicon needs for a downloaded app and which still needs **Open Anyway**. The checksum step was run on made-up files. A local Apple silicon build (`.app` and `.dmg`) is signed ad hoc and passes `codesign --verify --deep --strict`, and Gatekeeper (`spctl`) rejects it, as expected without notarization. The universal macOS build and the Linux and Windows installers were not checked this way, and no downloaded installer has been installed or opened.
- Releasing (from `dev`, or a patch from a `release/vM.m` branch once `dev` holds work for the next minor; the pull request to `main`, bumping, fixtures, tagging, installers and what to attach): the release skill, `.agents/skills/release/SKILL.md`. The text of a GitHub release is written from `.github/RELEASE_NOTES_TEMPLATE.md`.
- Not yet verified: that Tauri's MSI/NSIS bundlers accept the plain version only (they never see the commit).
