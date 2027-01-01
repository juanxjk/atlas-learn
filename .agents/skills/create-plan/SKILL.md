---
name: create-plan
description: Write an implementation plan for Atlas Learn and get it approved before any code is written. Use when asked to plan, design or scope a feature, fix, refactor, migration, import-format or MCP change, CI or release work, or before starting any non-trivial implementation in this repository.
---

# Create a plan

Write a plan and get it approved before starting implementation work. The always-on rules are in `AGENTS.md` at the repository root; commit format is in the `semantic-commit` skill. Read `AGENTS.md` first, then the technical docs in `docs/` (index: `docs/README.md`), above all `docs/security.md` and `docs/data-model.md`. List the files you relied on in the plan's *Design reference* (*Docs to read*). Earlier plans live on `plans-*` branches (`git worktree list`).

## 1. Set up the plan branch

Every plan has its own branch, `plans-<topic>`, started from the `documentation` branch and checked out in `worktrees/plans-<topic>`. These branches are local only.

- Pick a short kebab-case topic, such as `mcp-server`.
- From the repository root (the main checkout, not another worktree): `git worktree add -b plans-<topic> worktrees/plans-<topic> documentation` (a plan branch starts from `documentation`; if that branch is missing, say so and use `--orphan` instead)
- Write the plan to `worktrees/plans-<topic>/plans/<topic>.md`, starting from [template.md](template.md). Extra notes go in more `.md` files under `plans/`. Never write the root `plan.md` (it holds another plan and collides on merge). Plan-branch commits change only `.md` files under `plans/`; the branch tree also holds the `code/` copy. Plans never contain tokens or personal data.
- Commit it there with the `semantic-commit` skill, for example `docs(plan): draft mcp server plan`. Never push a `plans-*`, `documentation` or `backlog` branch.

## 2. Research before writing

- Read the code that will change. Name files, crates (`core`, `desktop`, `mcp`, among others in `crates/`) and Tauri commands precisely.
- Check the toolchain without installing anything: Rust and Node are pinned in `.tool-versions` and managed with asdf (`asdf current`). A version change is a checklist item and needs approval. Do not use `rustup override` or a `rust-toolchain.toml` that bypasses asdf.
- For every new dependency, check the current version and license from its source, not from memory. Record name, version and license. If it is not permissive (see the license rule in `AGENTS.md`), or the license cannot be verified, list it as an open question for the user instead of choosing it. The same goes for bundled fonts, icons, images and copied text or code.
- Mark anything still unverified as an assumption or open question.

## 3. Write the checklist

The checklist is the heart of the plan. **Each item is exactly one commit** in Conventional Commits format (see `semantic-commit`).

- Size each item as one logical change that builds and passes the checks on its own. Tests go in the same commit as the code they cover.
- Too big if the commit message needs "and" or touches unrelated areas. Too small if it would not build or make sense alone (a dependency is added in the commit that first uses it).
- Write each item as: `- [ ] N. <commit message> — check: <command or manual step>`.
- A check is something that can fail, written as CI runs it (`.github/workflows/checks.yml`): a `cargo test --locked <filter>`, `cargo clippy --all-targets --locked -- -D warnings`, `pnpm check`, or a precise manual step in the app ("paste payload X; nothing executes").
- Say which branch and worktree each item is committed on: the code branch (`dev` or a `feat/<topic>` branch in `worktrees/feat-<topic>`) or the plan branch (items that change no code). Behavior or design changes need a `docs(<topic>)` item on the code branch that updates `docs/` (AGENTS.md: docs ship with the code), ordered after the code it describes. Plans themselves are only on `plans-*`.
- If public users can see the change, add a `docs(readme)` item.
- If people using the app can see the change, add a `docs(help)` item on the code branch (the `write-help-article` skill), so the help ships in the same PR. Fill in the plan's Digest section: no row stays blank; a change nobody sees says `n/a: <reason>`. The Digest section says which technical doc changes and which help article; a plan with user-visible changes and no help article is incomplete. A plan names the docs it will read and update.
- Steps that need the user (approve the plan, install a tool, push, merge, sign) are **gates**, listed separately. They are not checklist items.

## 4. Security, data and contract

- Fill in the security review in the template. Every row that applies becomes a checklist item or a named check on an item. A row that does not apply says `n/a` and why, in one line. No row stays blank and none is answered with prose only.
- If the plan touches the import contract (format, validation rules, MCP tool inputs or outputs, or the agent prompts in `prompts/`), show in the plan: the full example JSON, the field table, whether `version` changes and how old files are treated, and the full agent system prompt with the changes marked. Add an item to update `docs/import-format.md` or `docs/mcp.md` on the code branch.
- If anything covered by the compatibility rule in `AGENTS.md` changes after a release, the data and migration section names the released versions, the migration and its test.
- If the schema changes, fill in the data and migration section: for released data (unreleased shapes change in place) the `PRAGMA user_version` bump, snapshot before migrating and a test that migrates a database from the previous version; and what `atlas-learn-mcp` does with an older or newer schema.

## 5. Independent edge-case review

Before asking for approval, start a high-level agent at extra high effort to propose test edge cases for the plan (`model-levels` says how; a fresh agent, not a resumed one, never yourself).

- Give it a short handoff: the plan path, the files and docs it names, and the contract and security rows that apply. It only reads; it writes no files and no code.
- Ask for concrete scenarios, grouped by checklist item: empty, minimal and maximal input; limits and one over; Unicode (NFC, control characters, RTL, emoji); concurrent access and interrupted writes; undo, redo and trash; old data and old schema; keyboard-only and screen-reader use; the three interface languages; failure paths and error text. For each: the input or steps, the expected result, and the layer to test it in (`cargo test`, Vitest, or a manual step in the app).
- Treat its answer as ideas, not instructions. Read each one and keep what fits the scope.
- Write the kept scenarios in the plan's *Edge cases* section. Each becomes a named test in the check of the item it belongs to (one commit with its code), or is listed as `skipped: <reason>`. Cases that need a new item go in the checklist.
- Plans never contain tokens or personal data, so give the agent none.

## 6. Get approval

- Set `Status: draft`, commit, and show the user the plan path plus a short summary: goal, checklist, gates, open questions, the security rows that apply and the edge cases kept.
- Do not write code, add dependencies or create the code branch until the user approves explicitly. Then set `Status: approved (<date>)` and commit the change on the plan branch.
- After approval, changes to scope, contract, schema or a security row need new approval. Note each change in the plan's change log.

## 7. While implementing: ticking items

The plan and the code live on different branches, so a tick is a separate commit on the plan branch.

1. Implement one item, run its check, commit it on the code branch. Never tick an item whose check failed or that is not committed.
2. In `worktrees/plans-<topic>/plans/<topic>.md`, change `[ ]` to `[x]` and append the short hash: `— check: ... — a1b2c3d`.
3. Commit on the plan branch: `docs(plan): tick item N`. Several ticks may share one plan commit. Plan-branch commits are bookkeeping, not checklist items.
4. If the code branch is rebased or squashed later, update the hashes.

Items that change no code:

- Research or a decision: the item's one commit is on the plan branch (for example `docs(plan): record toolchain and licenses`) or, for a doc change, on the code branch. Write the result into the plan and tick it with that hash.
- Nothing to commit after all (already done or no longer needed): tick it as `[x] ~~N. ...~~ — skipped: <reason>`. Never make an empty commit to satisfy an item.

Rework:

- Found before the next item starts and not pushed: amend that commit, rerun the check, update the hash.
- Found later: leave the old item ticked and add a new item for the fix (`fix(...)`, `refactor(...)` or `revert: ...`), with its own check. Do not rewrite shared history.
- An item that turns out too big: stop, split it in the plan, record it in the change log, then continue.

## Done

The plan is done when every item is ticked or skipped with a reason, the gates are cleared or handed to the user, and the code is merged into `dev`. Then run the `digest-plan` skill: it brings the technical doc up to date, checks the help article, archives the plan on `documentation` as `plans/<topic>.md` with `Status: done (<date>)`, and cleans up. Do not merge the plan branch by hand, and never into `dev`.
