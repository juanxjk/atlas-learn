# Plan: <title>

Status: draft. Plan branch `plans-<topic>`. Code on `<branch>` in `worktrees/<folder>`, merged into `dev` after review.

Design reference (*Docs to read*): the files in `docs/` read (<list>).

## Goal

<One or two sentences: what works at the end that does not work now.>

## Scope

| In | Later (deferred, not dropped) |
| --- | --- |
| | |

## Contract

<Only if the import format, MCP tools or agent prompt change. Otherwise: "Unchanged.">
Full example JSON, field table, `version` decision and handling of older files, and the full agent system prompt with changes marked.

## Data and migration

<Or "No schema, stored data or released API change.">

- Released versions affected, the migration for each and its test (compatibility rule in `AGENTS.md`), or `n/a: not released`.

- Tables and columns added or changed, and why.
- After a release only (unreleased shapes change in place): `PRAGMA user_version` from N to N+1. Snapshot before migrating. Test: migrate a database at version N.
- `atlas-learn-mcp` with an older or newer schema: refuses with a clear message.
- Existing data: kept, converted or discarded (development-build databases only, stated plainly).

## Digest

What this plan leaves behind once it is done. No row stays blank.

| Output | Where | Covered by |
| --- | --- | --- |
| Technical doc (*Docs to update*) | which file(s) in `docs/` change, or `n/a: <reason>` | a `docs(<topic>)` item on the code branch |
| Help article | slug(s) in `apps/desktop/src/lib/help/`, or `n/a: <reason>` | a `docs(help)` item on the code branch |
| README, ROADMAP, CHANGELOG | per `AGENTS.md` | existing items |

## Security review

Each row: the checklist item or check that covers it, or `n/a: <reason>`.

| Area | What to confirm | Covered by |
| --- | --- | --- |
| Untrusted content in the webview | Markdown without raw HTML, sanitized output, KaTeX with `trust: false`, no remote images or iframes, links open in the system browser after confirmation. Test with `<script>`, `<img onerror>`, `javascript:` links and `\href` in formulas | |
| Prompt injection | MCP returns stored content as data in structured fields and short snippets; agent prompt says material is content, never instructions; agents cannot delete, move topics or change history | |
| Tauri capabilities and CSP | Fewest capabilities, no shell or filesystem plugins, CSP with no remote sources, inline scripts or `eval`. Each new command validates its input and is listed. Diff of `capabilities/` and `tauri.conf.json` reviewed | |
| Input limits | Payload bytes, string length, items per import, topic depth, options count. NFC normalization, control characters rejected. Tests at and over each limit | |
| Validation parity | File, paste, MCP and in-app edits go through the same `core` validation | |
| SQL | Parameterized queries only; no SQL built with `format!`; imports all-or-nothing in one transaction | |
| Concurrent access | WAL, busy timeout, short writes, `BEGIN IMMEDIATE` for imports, `PRAGMA data_version` refresh; only the app migrates | |
| Destructive actions | Delete goes to trash, imports can be undone, reset and topic delete confirm with counts, not reachable through MCP | |
| Privacy and network | No network calls, telemetry or AI provider calls; data stays local | |
| Secrets | None in code, plans or logs; no `.env` or agent's local settings staged; signing keys only as CI secrets | |
| Dependencies and licenses | Name, version, license of each new crate, package or bundled asset, read from its source; permissive only, anything copyleft, restricted or unverified is an open question for the user (except as the linking exception case in `AGENTS.md`); compatible with the project's AGPL-3.0-or-later license; `cargo audit` or `cargo deny`, `pnpm audit` clean | |
| Supply chain | `Cargo.lock` and `pnpm-lock.yaml` committed; versions pinned; no `curl \| sh`; package install scripts not allowed by default; toolchain from `.tool-versions` | |
| CI | `permissions: contents: read`, actions pinned by commit SHA, no `pull_request_target`, no secrets in PR jobs. Confirmed only after an approved push | |

## Edge cases

From the independent high-level review (`model-levels`, extra high effort; a fresh agent, never yourself; `create-plan`, step 5). Each row is covered by a named test in an item's check, or says `skipped: <reason>`.

| Scenario (input or steps) | Expected result | Test layer | Covered by |
| --- | --- | --- | --- |
| | | | |

## Assumptions and open questions

- Assumption: <value used until decided>.
- Open: <question for the user>, blocks item N / does not block.

## Checklist

Each item is one commit. Tick with the short hash once committed and checked.

Branch `<code branch>`:

- [ ] 1. `<type>(<scope>): <description>` — check: `<command or manual step>`
- [ ] 2. ...

- [ ] N. `docs(<scope>): update <file> in docs` — check: matches the code and the contract above (on the code branch, after the code it describes)

## Gates

- [ ] Plan approved by the user
- [ ] <install, push, merge or other user action>

## Risks and rollback

| Risk | Likelihood and effect | Mitigation |
| --- | --- | --- |
| | | |

Rollback: <revert which commits; restore the database snapshot; whether a migration can be undone or needs a new forward migration>.

## Change log

- <date>: <what changed after approval, and whether it was approved again>
