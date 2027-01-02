---
name: change-database-schema
description: Change the Atlas Learn SQLite schema safely. Use when adding or changing a table, column or index in crates/core/src/db.rs, when stored JSON content changes shape, or when planning a migration.
---

# Change the database schema

A schema change needs an approved plan with the "Data and migration" section filled in (`create-plan`). Read `docs/data-model.md` first and update it in the same branch.

## How it works today

In `crates/core/src/db.rs`:

- `SCHEMA` creates every table; `SCHEMA_VERSION` (now `4`, the first released one) is stored in `PRAGMA user_version`.
- `Db::init` runs `SCHEMA` on a new file and refuses any other version before writing (`refuse_version`); 1 to 3 are development builds' and are never migrated. `Db::open_shared` (the MCP server) accepts only the current version.
- There is no migration yet: the first one adds its step to `init`, takes a `snapshot` first, lets `OLDEST_SCHEMA_VERSION` stay at 4 and widens `profiles/schema_check.rs` to the older shape it accepts. The frozen schema is `crates/core/tests/fixtures/schema_v4.sql`.
- The app database (`profiles/app_db.rs`, its own `VERSION`) has no migration or backup yet: its first change must build both.

## Migration files and confirmation

- Keep migrations as SQL files in `crates/core/migrations/<release>/`, one folder per app release that ships them, named with the full version (`v0.1.1/`, `v0.2.0/`). A folder may hold several files, numbered in the order they run (`01_<what>.sql`, `02_<what>.sql`), so all changes a profile receives can be read in order. Build them into the app. Folders of released versions never change. What SQL cannot do stays in Rust, named in a comment in that folder's files. 0.1.0 is the starting schema and has no folder.
- When the upgrade stops older versions from opening the data, ask before migrating, for each profile: say so, say where the copy goes and offer a full profile backup first. Declining changes nothing. The MCP program never migrates.

## Steps

Whether a migration is needed follows the compatibility rule in `AGENTS.md` ("Released versions"): only released versions are migrated from; unreleased shapes change in place. A patch from a `release/*` branch does not change the schema (`release`).

1. Change `SCHEMA` so a new database is created directly at the new version. After a release, bump `SCHEMA_VERSION`, for a change of stored JSON shape too.
2. Add one step per version, run by `init` before the database is used, in a transaction that reads `user_version` again after taking the write lock and sets the new one. Use `ALTER TABLE` where SQLite allows it; otherwise create the new table, copy, drop, rename. Keep `foreign_keys` in mind during table rebuilds. Do not add unversioned repairs for released shapes.
3. Keep the snapshot before migrating, and stop if it fails.
4. Only the app migrates. A newer version than the app knows stays refused, with a message telling the user to update the app.
5. If item content (the JSON in `items.content` and `item_revisions.content`) changes shape, that is also an import contract change: see `contract-sync`.

## Tests (in `crates/core/tests/`, see `create-test`)

- Build a database at each released version from a frozen copy of that release's `SCHEMA` (a fixture in the test, never cut from the current text), fill it with some rows, open it with `Db::open`, and check `user_version`, the new columns and that every old row survived.
- Opening twice migrates once.
- A database with a higher `user_version` is refused and left unchanged.
- The backup file exists and opens at the old version.
- A failed migration leaves the original database and version untouched.

## Check by hand

Run the app (`run-app`) against a copy of a temporary database made by the previous build. Never test a migration on the real database, and never delete user data to "fix" a migration: only databases of unreleased builds may be discarded, and only if the plan says so plainly.
