---
name: create-test
description: Write tests for Atlas Learn in the right place and style. Use when adding or changing Rust code in crates/core, TypeScript logic in apps/desktop/src/lib, validation, rendering of untrusted content, or when a plan item's check needs a test.
---

# Create a test

Read `docs/security.md` for the rendering and limits you must test against.

Tests go in the same commit as the code they cover (`create-plan`). Run them with the commands in `AGENTS.md`; CI adds `--locked` to cargo.

## Where tests go

| Code | Tests | Run |
| --- | --- | --- |
| A crate's public behavior | Integration tests in `crates/<crate>/tests/*.rs`, flat (Cargo runs nothing in a subfolder). For `core`, through the public API (`Db`, `format`, `seed`). One file per area: `prototype.rs` (import, drill, exam, seeds), `notes.rs` (note editing) | `cargo test --locked` |
| Private Rust code, the Tauri app included | `<crate>/tests/unit/<module>.rs`, in the same folders as `src` (see below) | `cargo test --locked` |
| `apps/desktop/src/lib/<folder>/*.ts` | `apps/desktop/tests/<folder>/<name>.test.ts`, with Vitest. Name the code as `$lib/<folder>/<name>`, in `vi.mock` too. Add `// @vitest-environment jsdom` as the first line when the test needs `document` | `pnpm test` in `apps/desktop` |
| Svelte components | `apps/desktop/tests/<folder>/<Name>.svelte.test.ts`, mounting with Svelte's own `mount` in jsdom (no testing library is installed). Prefer moving logic into a `.ts` module and testing that; check the component with `verify-ui` | `pnpm test` |
| The Vite plugins | `apps/desktop/tests/vite/`. Not type-checked: they use Node | `pnpm test` |
| Cases shared by Rust and TypeScript | A JSON file in `testdata/`, read by both | both |
| `apps/desktop/src-tauri/src/commands/` | Keep commands thin so the logic is tested in `core` | |

No test sits beside the code. A Rust file with private tests ends with these lines, which keep the tests inside the module, so nothing is made public for them:

```rust
#[cfg(test)]
#[path = "../tests/unit/undo.rs"]
mod tests;
```

- Put them last: the tests that read the source (`no_source_file_inserts_an_item_without_choosing_its_id`, `items_are_read_through_the_view`) stop at the first `#[cfg(test)]`.
- The path starts at the folder of the source file (`../../tests/unit/notes/highlights.rs` from `src/notes/`). Without the lines the test file is never compiled, with no warning: see that the new tests are in the output.
- `include_str!` in a test file starts from the test file.
- Never name a file `tests/unit/main.rs`: Cargo would build it as a test program of its own.
- Several test modules for one file go in a folder: `tests/unit/trash/purge_tests.rs`.

## Patterns used here

- Rust: `Db::in_memory()` for a fresh database; a fixed `const NOW: i64 = 1_800_000_000;` instead of the clock; move time forward by adding seconds (`NOW + 3_600`).
- Small helpers at the top of the file build payloads (`question`, `setup`, `seeded`, `errors`). Reuse them.
- Match errors by variant: `matches!(result, Err(Error::Invalid(_)))`, then check the message text where it matters.
- Table tests: a list of `(input, expected)` pairs in one loop, with the input in the assert message (`rejects_each_broken_rule`, `keeps_the_key_and_refuses_bad_saves`).
- Exact values over loose ones: `assert_eq!(queue.len(), NEW_PER_DAY as usize)`, not `> 0`.
- Name tests as sentences of behavior: `import_is_all_or_nothing_and_guards_topics_and_keys`.
- Interface text is tested by `no-literal-text.test.ts` and `i18n.test.ts`; do not assert on English strings in component tests where a key will do. A new language or plural rule needs a case in `i18n.test.ts`.
- Vitest: `describe` and `it` with a sentence, a small `dom(source)` helper that renders into a detached `div`.

## A test must be able to fail

- Write it so it fails before the change (or break the code on purpose once) and passes after. A test that never failed proves nothing.
- Assert the outcome, not just "no panic": stored counts, the database left unchanged after a refused import (`db.is_empty()`), the exact error.
- Avoid conditions that can never be false, such as `>= 0` or asserting on a value the test itself just set.

## Hostile input

Content may come from an agent that read untrusted pages. For anything that parses, stores or renders it, cover:

- Each validation rule broken once, and limits at and one past the maximum (`MAX_TEXT`, `MAX_ITEMS`, `MAX_DEPTH`, 2 and 6 options).
- Empty and whitespace-only strings, control characters (`\u{7}`), unnormalized Unicode, unknown fields, wrong `type`, duplicate keys.
- In rendering: `<script>`, `<img onerror>`, `<iframe>`, Markdown images and `javascript:` links, `\href{javascript:...}` in formulas, hostile code-block language names. Assert with a selector that nothing active exists (`markdown.test.ts`, `highlight.test.ts`).
- Imports are all-or-nothing: one bad item leaves nothing stored.
