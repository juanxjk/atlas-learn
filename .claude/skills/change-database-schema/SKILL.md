---
name: change-database-schema
description: Change the Atlas Learn SQLite schema safely. Use when adding or changing a table, column or index in crates/core/src/db.rs, when stored JSON content changes shape, or when planning a migration.
---

# Change the database schema

A schema change needs an approved plan with the "Data and migration" section filled in (`create-plan`). Design notes are in `data-model.md` on the `documentation` branch (skip and say so if missing).

## How it works today

In `crates/core/src/db.rs`:

- `SCHEMA` creates every table; `SCHEMA_VERSION` is `1` and is stored in `PRAGMA user_version`.
- `Db::init` reads `user_version`: `0` (new file) runs `SCHEMA` and sets the version in one transaction; `SCHEMA_VERSION` opens as is; any other value is refused with `Error::Rejected`.

What does **not** exist yet, so the first schema change must build it:

- No migration code: there is no step from version 1 to 2.
- No backup or snapshot before migrating (the design asks for one).
- No MCP program (`atlas-learn-mcp` is planned) to refuse an older or newer schema.
- The refusal message does not yet distinguish an older database from a newer one.

## Steps

1. Change `SCHEMA` so a new database is created directly at the new version, and bump `SCHEMA_VERSION`.
2. Add a migration from each older version, run by `init` before the database is used: one step per version (`1 => 2`, later `2 => 3`), each in a single transaction that also sets `user_version`. Use `ALTER TABLE` where SQLite allows it; otherwise create the new table, copy, drop, rename. Keep `foreign_keys` in mind during table rebuilds.
3. Before migrating a file database, back it up next to it, for example with SQLite's `VACUUM INTO '<file>.v<N>.bak'`, and stop if the backup fails. `Db::in_memory()` has nothing to back up. Decide in the plan how many backups to keep.
4. Only the app migrates. A newer version than the app knows stays refused, with a message telling the user to update the app.
5. If item content (the JSON in `items.content` and `item_revisions.content`) changes shape, that is also an import contract change: see `contract-sync`.

## Tests (in `crates/core/tests/`, see `create-test`)

- Build a database at the previous version with the old `SCHEMA` text (copied into the test as a fixture), fill it with some rows, open it with `Db::open`, and check `user_version`, the new columns and that every old row survived.
- Opening twice migrates once.
- A database with a higher `user_version` is refused and left unchanged.
- The backup file exists and opens at the old version.
- A failed migration leaves the original database and version untouched.

## Check by hand

Run the app (`run-app`) against a copy of a temporary database made by the previous build. Never test a migration on the real database, and never delete user data to "fix" a migration: prototype databases may only be discarded if the plan says so plainly.
