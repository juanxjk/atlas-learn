# Contributing to Atlas Learn

Thanks for your interest. Atlas Learn is in beta and changes fast; released data must keep working (see `AGENTS.md`, "Released versions"). Please be kind: see the [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting bugs and suggesting ideas

Open an issue and pick a template. Search first, and check the [roadmap](ROADMAP.md). Do not post private study material or secrets.

## Setting up

Rust and Node versions are pinned in `.tool-versions` (use [asdf](https://asdf-vm.com)). You also need [pnpm](https://pnpm.io) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
cd apps/desktop
pnpm install
pnpm tauri dev
```

A development run keeps its data in `.dev-data/` in your copy of the project, apart from the installed app ([details](docs/development.md#released-and-development-builds)).

## Project layout

- `crates/core`: import format, storage, scheduling, exams and seeds
- `crates/github`: sharing a study through a public GitHub repository (network code)
- `crates/video`: videos in notes: links, previews and transcripts (network code)
- `crates/archive`: zip files, their checks and the zip form of a backup
- `crates/runner`: restricted Lua and JavaScript, run in a child process
- `crates/mcp`: the MCP server AI agents connect to (no network code)
- `apps/desktop`: Svelte interface (`src/lib`, a folder per feature) and the Tauri app in `src-tauri`
- `tests/` in each of these holds its tests (`tests/unit` for private Rust code); `testdata/` holds cases that Rust and TypeScript share
- `prompts/`: system prompts for AI agents, kept in step with the import format

[Where to find each feature](docs/architecture.md#folders) is in the technical documentation.

Using a coding agent? Any one works: the rules are in [`AGENTS.md`](AGENTS.md), and [`docs/development.md`](docs/development.md#coding-agents) says what each needs.

## Making a change

1. Branch from `dev`, named `feat/*`, `fix/*`, `docs/*` or `chore/*`.
2. Keep each commit to one logical change, in [Conventional Commits](https://www.conventionalcommits.org) format, for example `feat(core): validate multiple-choice questions`. Write the description in the imperative, lowercase, with no final period.
3. Run the checks before opening a pull request:
   - In `apps/desktop`: `pnpm format:check` (`pnpm format` fixes), `pnpm lint`, `pnpm knip`, `pnpm check`, `pnpm test`, `pnpm build`
   - At the root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
   - After changing dependencies, the audits (see [code checks](docs/development.md#code-checks))
4. Open a pull request **against `dev`** and fill in the template. If a patch release needs your fix sooner, a maintainer copies it to the `release/*` branch.

## Things to keep in mind

- **Changelog:** add a 1 to 2 line entry under `[Unreleased]` in `CHANGELOG.md` for anything users or contributors would notice.
- **Interface text:** every label or message needs a key in all three dictionaries (`en.ts`, `pt-BR.ts`, `es.ts` in `apps/desktop/src/lib/i18n/`) and is shown through `t(...)`. Study content stays in the language the user wrote.
- **Docs:** the technical documentation is in [`docs/`](docs/README.md). Read it before changing something, and update it in the same pull request as the code. A change people using the app can see also gets a help article in all three languages (`apps/desktop/src/lib/help/`).
- **Import format:** if you change it, update the prompts in `prompts/` and `docs/import-format.md` together.
- **Privacy:** user data stays on the user's machine. No accounts, no remote servers, and the app calls no AI provider.
- **Scripts:** code only runs when the user asks, through `crates/runner`, with no file, network, process or database access.
- **Sensitive changes** (anything that runs code, handles secrets or network traffic, can lose or mix user data, or changes the database schema) need a careful security and performance review before merging.
- **No secrets, personal data or AI attribution lines** in commits or pull request descriptions.

## Licensing

Atlas Learn is licensed under the GNU Affero General Public License, version 3 or any later version (`AGPL-3.0-or-later`); see [LICENSE](LICENSE) and [NOTICE](NOTICE). By contributing, you agree that your contribution is shared under the same license.
