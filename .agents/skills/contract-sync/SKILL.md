---
name: contract-sync
description: Keep every copy of the Atlas Learn import contract in step. Use whenever a change touches the import format, validation rules or limits in crates/core/src/content/format.rs, the agent prompts in prompts/, the MCP tools, the item types, or documentation that describes them, and for any new feature that agents could use when creating content.
---

# Keep the contract in sync

The import format is the one contract every content source follows: files, pasted JSON, seeds, in-app notes (`crates/core/src/items.rs` runs them through `format::parse`) and the MCP server. Any change to it is planned first (`create-plan`, section "Security, data and contract").

## New features

Every new feature keeps `prompts/` and the MCP server in sync, in the same piece of work (rule in `AGENTS.md`): if agents could or should use it when creating content, tell them how and support it through MCP, or say in `docs/mcp.md` why not.

## Where the contract lives

| Place | What it holds |
| --- | --- |
| `crates/core/src/content/format.rs` | The source of truth: types (`deny_unknown_fields`), `version`, limits (`MAX_TEXT`, `MAX_ITEMS`, `MAX_DEPTH`), every rule in `parse` |
| `crates/core/tests/prototype.rs` | `rejects_each_broken_rule`, `seeds_follow_the_contract` and import tests |
| `prompts/agent/*.txt`, `prompts/challenge.txt` | What agents are told: fragments compiled into `crates/core/src/content/prompt.rs` with `include_str!`, put together for the scope chosen on the Import screen. `crates/core/tests/golden/agent-all.txt` pins the text of the scope "All", so change both together |
| `crates/core/seeds/*.json` | Must all still parse (see `seed-content`) |
| `apps/desktop/src/lib/api.ts` | `Content` and `Choice` types the interface reads |
| `docs/import-format.md`, `docs/mcp.md` | The design, public; update them in the same branch as the code |
| `README.md` | Only the user-facing description (Import screen, prompt to copy); no field lists |
| `apps/desktop/src/lib/help/*/import-from-ai.md` | The Help article on importing, in all three languages: a user-facing description only, no field lists and no prompt text. Have a person review it |

## Steps

After a release, the compatibility rule in `AGENTS.md` ("Released versions") applies: released files, payloads and MCP calls must keep working.

1. Change `format.rs`. A breaking change (field removed or renamed, rule made stricter) needs a `version` decision and a plan for stored and older files.
2. Add a failing case for each new or changed rule to `rejects_each_broken_rule`, then make it pass. Add a case at and just over each new limit.
3. Update the fragments in `prompts/` so an agent following it produces only valid payloads: every rule `parse` enforces that an author can break is stated there, and nothing the parser rejects is suggested.
4. Run all seeds through the new rules (`cargo test --locked`); fix seeds, not the test.
5. Update `api.ts` types if the stored shape changed.
6. Update `docs/import-format.md` (and `docs/mcp.md` if the MCP tools changed).

## Do not copy the prompt

Point to `prompts/` instead of pasting its text into docs, README, skills or code comments. The app already reads the file itself. A copy goes stale; a plan that must show the prompt (as `create-plan` asks) shows the diff, not a second source.

## Check

- `cargo test --locked` and `pnpm check` pass.
- Paste a payload that uses each changed field into the Import screen of a running app (`run-app`) with a temporary database: it imports, and a broken one shows the new error.
- `git diff` touches `format.rs`, the tests and the prompt together, or explains why not.
