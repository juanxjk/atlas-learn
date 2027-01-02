---
name: seed-content
description: Add or change the example studies that ship with Atlas Learn (crates/core/seeds/*.json). Use when asked to add a seed, example study, starter content, sample topic or coding challenge, or to fix content in an existing seed or shipped challenge.
---

# Seed content

Read `docs/import-format.md` first.

Seeds are ordinary import payloads, loaded through the same `Db::import` as any user content. The contract lives in `crates/core/src/content/format.rs` and `prompts/` (see `contract-sync`).

## 1. Write the file

- One file per topic in `crates/core/seeds/<name>.json`, in import format v1: `version`, `topic` path, `items`. Copy the shape of an existing seed such as `python.json`.
- Follow every rule in the agent prompt: 2 to 6 options, exactly one correct, an explanation on every wrong option, no HTML or images, fenced code blocks that name the language, doubled backslashes in LaTeX.
- Put the correct option **first** (stored index 0). `drilling_schedules_and_caps_new_items` in `crates/core/tests/prototype.rs` relies on it.
- Give every item a stable `key`, so later fixes update instead of duplicating.
- Content stays in the language it was written in; the current seeds are English.
- Write it in your own words. Do not copy or closely paraphrase text, exercises or code from books, courses, docs or repositories, even open ones: their licenses (often CC-BY-SA or GPL) could bind the app. If you must reuse something, check its license first and ask the user unless it is permissive, and keep the attribution.

**Coding challenges** (`challenges-*.json`, see `docs/challenges.md`): every shipped challenge needs reference solutions in Lua and JavaScript in `crates/runner/tests/seed_challenges.rs`, never in the shipped files, and original wording.

## 2. Check the facts

- Run every code example and compare the claimed output, line for line, with the real one: `python3`, `node`, or a scratch `cargo` project or `rustc` for Rust. Use the versions pinned in `.tool-versions` where they apply.
- Recompute every number in math content. Check every "wrong" option really is wrong and its explanation says why.
- Render it: import the file into a temporary database (`run-app`) and look at formulas and code in the app.

## 3. Register it

- Add `include_str!("../../seeds/<name>.json")` to `SEEDS` in `crates/core/src/content/seed.rs`, in the order topics should be created.
- Update the counts in `seeds_follow_the_contract` (`crates/core/tests/prototype.rs`): top-level topic names, children per topic, notes and questions. Change the numbers to the new exact values; do not loosen them. Challenges are not seeded, so their total (31) is asserted in `crates/core/tests/examples.rs` and `challenges.rs` instead.
- Run `cargo test --locked` and the rest of the checks in `AGENTS.md`.

## 4. Know when seeds load

- `seed_if_empty` imports them only when the database has no topics. Existing databases never get a new seed. To see it, use a new temporary `ATLAS_LEARN_DB` file.
- Challenges are never seeded. The user adds the ones they want, to any profile, from **Add example challenges** on the Challenges page (`docs/challenges.md`). There is no in-app way to add the other seeds to a database that already has content; say so if a user expects it.
- If users can see the new studies, update "What works today" in `README.md`.
