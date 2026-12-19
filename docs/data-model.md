# Data model

## Identity and re-import

- The app gives every stored item its own ID.
- An item may carry an optional `key`, chosen by its author and unique within its topic.
- Importing a key that already exists in the topic updates that item and keeps its schedule. A new key adds an item.
- A content hash is stored, to warn about exact duplicates, with or without a key.

## History

| Record | Holds |
| --- | --- |
| Review log (append-only) | Item, revision, time, rating, response time, chosen option |
| Item revision | The content after each change, so a review traces to what was shown |
| Import batch | Source (`app` for the app's file and paste imports, `mcp:<client name>` for the MCP server), time, format version |
| Exam attempt | Settings, item revisions shown, answers, result ([exam mode](exam-mode.md)) |

- An import batch whose source starts with `mcp:` can be undone (`Db::undo_batch`, `undo.rs`): items it added are removed, items it replaced go back to the previous revision, in one `BEGIN IMMEDIATE` transaction. An item with a review, an exam answer, a learned mark, a later revision, or that the user moved to another topic is kept (a note whose later revisions differ from the batch's only by highlights counts as unchanged and is undone, dropping those highlights), and the batch stays listed while anything is kept. Topics it created stay. App imports and edits are not undone this way.
- Planned: deleting moves items to a trash, including deleting through a topic.

## Editing

Items can be edited in the app, through the same validation as imports. Notes have a Markdown editor with a live preview. An edit, or an update by `key`, keeps the schedule. Planned: a "reset progress" action.

## Highlights

Highlights are not stored in a table: they are part of a note's `body` as `==text==` markers with an optional `{color note="…"}` block (syntax in [editor](editor.md#highlights)). A highlight change is a note edit, so it creates an item revision and changes the content hash like any other edit, and it is part of the body in a Markdown export. Core ignores the markers where they must not matter (`highlights.rs`): comparing and fingerprinting a note's body for re-import and update, and `search_items`. `undo_batch` keeps a note that was changed after the batch, highlights included, as for any edit.

## Learned state

A note, a quick card or a multiple-choice question can be marked as **learned**. This is the user's own progress, not content.

- Stored in the `learned` table: `item_id` (primary key, references `items`, `ON DELETE CASCADE`) and `at`, the time it was first marked. A row means learned; no row means active.
- It is a separate table, so marking creates no item revision, is not part of the content hash, and never reaches an export or the [import format](import-format.md). Importing never sets it, and an update by `key` or an edit in the app keeps it.
- It does not touch the schedule or the review log. Drawings and challenges cannot be marked yet.
- `set_learned` changes at most 500 items per call and refuses a missing id or an unsupported kind, all or nothing.

## Coding challenges

A [challenge](challenges.md) is an item (`kind = 'challenge'`), keyed and revised like the others. A submitted attempt is a review log row with `source = 'challenge'`, a rating of 3 (all tests passed) or 1, and the solution's total milliseconds as the response time. No schedule row is made. A challenge is solved when its current revision has a passing row. Solutions are not stored.

## Sharing the database

Each [profile](profiles.md) is a folder whose `profile.db` is a separate SQLite file; what follows applies to each. The app and `atlas-learn-mcp` use the same files.

- `core` decides its location, so both programs agree without depending on Tauri.
- WAL mode with a busy timeout (about 5 s), short write transactions and `BEGIN IMMEDIATE` for imports.
- The schema version is kept in `PRAGMA user_version` (now 2). Only the app migrates, from version 1: it first copies the database to a `backups/` folder beside it (`VACUUM INTO`, newest three kept per database), then adds what the older schema lacked (version 2: `learned`) and bumps the version to 2 in one `BEGIN IMMEDIATE` transaction. The migration can safely run twice. If the copy fails, nothing is changed. Listing or adding a profile still at version 1 reads it as it is and never migrates it. The MCP program opens a profile with `Db::open_shared` (existing file only, never creates, migrates or seeds) and refuses any schema other than 2, saying what to do. A profile moved to another folder leaves its old database with `PRAGMA application_id` 0x4d4f5645 (`user_version` unchanged, so the kept copy still opens in the app), and a program still connected to it stops. `Db::data_version()` (`PRAGMA data_version`) tells a connection that another one has committed. Every write transaction starts `IMMEDIATE`, because a deferred read-then-write fails with a snapshot error beside a second writer.
- The app detects outside writes (for example with `PRAGMA data_version`) and refreshes.
- The file must not live in a network or cloud-synced folder.

## Backup and export

- The database is copied before every migration (see Sharing the database), keeping the newest three. Planned: copies on a schedule. Moving a profile does not move its `backups/` folder yet.
- Planned: export a topic or the whole library in the [import format](import-format.md), including keys; a full export may also include the review log.
- A file with a newer format `version` than the app supports is rejected with a clear message.

Where a profile's folder lives is recorded in the app database, not in the profile: see [The app database](profiles.md#the-app-database) for its schema. The schema of each profile database is unchanged.
