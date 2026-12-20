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

- An import batch whose source starts with `mcp:` can be undone (`Db::undo_batch`, `undo.rs`): items it added are removed, items it replaced go back to the previous revision, in one `BEGIN IMMEDIATE` transaction. An item with a review, an exam answer, a learned mark, a highlight note, a later revision, or that the user moved to another topic is kept (highlights count as a change, like any edit, and a highlight note counts like a learned mark: the person's work is never undone with the import), and the batch stays listed while anything is kept. Topics it created stay. App imports and edits are not undone this way.
- Planned: deleting moves items to a trash, including deleting through a topic.

## Editing

Items can be edited in the app, through the same validation as imports. Notes have a Markdown editor with a live preview. An edit, or an update by `key`, keeps the schedule. Planned: a "reset progress" action.

## Highlights

A highlight is part of a note's `body`: a `==text==` marker with an optional attribute block that holds only a color and an opaque id, `{blue}`, `{id=k7f2m9qa}` or `{blue id=k7f2m9qa}` (syntax in [editor](editor.md#highlights)). The id is `[a-z0-9]{4,16}`. A highlight change is a note edit, so it creates an item revision and changes the content hash like any other edit, and the marker (with its color and id) is part of the body in an export. Core ignores the markers where they must not matter (`highlights.rs`): comparing and fingerprinting a note's body for re-import and update, and `search_items`. `undo_batch` keeps a note that was changed after the batch, highlights included, as for any edit.

The note a person writes on a highlight is never in the text. It is kept in the `highlight_notes` table (`highlight_notes.rs`), under the highlight's id:

- Columns: `item_id` (references `items`, `ON DELETE CASCADE`), `hid` (the id, 4 to 16 characters), `note`; the primary key is `(item_id, hid)`.
- Like the learned mark, it is the user's own work: writing one creates no item revision, is not part of the content hash, and never reaches an export, the [import format](import-format.md), the MCP server or search. `update_note`, an update by `key` and a re-import never touch the table; a note whose id is no longer in the text is simply not shown. Deleting the item deletes its highlight notes, and `undo_batch` keeps an item that has any.
- `Db::highlight_notes(item_id)` lists them ordered by id. `Db::set_highlight_notes(item_id, notes)` writes them in one `BEGIN IMMEDIATE` transaction, all or nothing: the item must be a note, each id must match `[a-z0-9]{4,16}`, and each note is stored NFC and trimmed, on one line, with no control or invisible characters and at most 500 characters. An empty note removes the row; otherwise it is written or replaced. At most 500 entries per call and 2000 per note. Saving the text of a note (`update_note`, or an import that replaces it) deletes, in the same transaction, the rows whose id the new text no longer names (`highlight_notes::prune`), so a removed highlight's note is really gone; the interface writes it back if the removal is undone.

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
- The schema version is kept in `PRAGMA user_version` (now 3). Only the app migrates, from version 1 or 2: it first copies the database to a `backups/` folder beside it (`VACUUM INTO`, newest three kept per database), then adds what the older schema lacked (version 2: `learned`; version 3: `highlight_notes`) and bumps the version to 3 in one `BEGIN IMMEDIATE` transaction, so a version 1 database goes straight to 3. The migration can safely run twice. If the copy fails, nothing is changed. Listing or adding a profile still at version 1 or 2 reads it as it is and never migrates it. The MCP program opens a profile with `Db::open_shared` (existing file only, never creates, migrates or seeds) and refuses any schema other than 3, saying what to do. A profile moved to another folder leaves its old database with `PRAGMA application_id` 0x4d4f5645 (`user_version` unchanged, so the kept copy still opens in the app), and a program still connected to it stops. `Db::data_version()` (`PRAGMA data_version`) tells a connection that another one has committed. Every write transaction starts `IMMEDIATE`, because a deferred read-then-write fails with a snapshot error beside a second writer.
- The app detects outside writes (for example with `PRAGMA data_version`) and refreshes.
- The file must not live in a network or cloud-synced folder.

## Backup and export

- The database is copied before every migration (see Sharing the database), keeping the newest three. Planned: copies on a schedule. Moving a profile does not move its `backups/` folder yet.
- Planned: export a topic or the whole library in the [import format](import-format.md), including keys; a full export may also include the review log.
- A file with a newer format `version` than the app supports is rejected with a clear message.

Where a profile's folder lives is recorded in the app database, not in the profile: see [The app database](profiles.md#the-app-database) for its schema. The schema of each profile database is unchanged.
