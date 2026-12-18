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

- An import batch whose source starts with `mcp:` can be undone (`Db::undo_batch`, `undo.rs`): items it added are removed, items it replaced go back to the previous revision, in one `BEGIN IMMEDIATE` transaction. An item with a review, an exam answer, a learned mark, a later revision, or that the user moved to another topic is kept, and the batch stays listed while anything is kept. Topics it created stay. App imports and edits are not undone this way.
- Planned: deleting moves items to a trash, including deleting through a topic.

## Editing

Items can be edited in the app, through the same validation as imports. Notes have a Markdown editor with a live preview. An edit, or an update by `key`, keeps the schedule. Planned: a "reset progress" action.

## Marked phrases and note highlights

Schema 3 adds three tables for the highlights of notes. All reference `items` (the places through `note_phrases`) with `ON DELETE CASCADE`, so deleting a note removes them.

- `note_phrases(item_id, norm, shown, at, meaning, color)`, primary key `(item_id, norm)`: a phrase the user highlighted in a note. `norm` is the matching key (NFKC-folded, lowercased, apostrophe and hyphen variants unified, invisible characters dropped); `shown` is the NFC text as selected; `at` is the time it was first highlighted, which stays when it is marked again; `meaning` (called the note in the interface) is what the user wrote about it (NFC, trimmed, one line, up to 500 characters, empty when none; control and invisible characters refused), set with `set_phrase_meaning` (or `set_phrase_meanings`, up to 500 at once, all or none) only for a phrase marked in that note, and removed with the phrase. `color` is empty (the default look) or one of `yellow`, `green`, `blue`, `pink`, `orange`, `purple`, enforced by a `CHECK` and by `set_phrase_color` (or `set_phrase_colors`, up to 500 at once, all or none), which also refuse a phrase that is not marked. `rename_phrase` changes `norm` and `shown` and keeps the rest; a text that is already another highlight of the note is refused. Phrases are stored by text, never by position, so editing a note keeps them, and a phrase no longer in the text matches nothing.
- `note_phrase_places(item_id, norm, nth, before, after)`, primary key all five columns, a foreign key `(item_id, norm)` to `note_phrases` with `ON DELETE CASCADE ON UPDATE CASCADE`: the places of a phrase that is highlighted in some places only. A phrase with no rows here is highlighted everywhere it appears; one with rows only at those places. `nth` is which match of the phrase it is (from 0, in reading order), `before` and `after` the folded text around it (at most 64 characters each, no control characters), so it can be found again after the note was edited. At most 200 places per phrase and 2000 per note. `add_phrase_place` (refuses a phrase highlighted everywhere), `remove_phrase_place` (the phrase goes with its last place), `set_phrase_scope` (everywhere, or one place) and `reanchor_places` (brings a place's number and surroundings up to date; it never adds or removes one) write it, and `rename_phrase` moves its rows to the new key by the foreign key's cascade; unmarking a phrase removes its places. `remove_highlights(item_id, [{norm, place?}])` removes many at once (a phrase whole, or one place, the phrase going with its last place; 500 at most; a place of an everywhere phrase, and one phrase whole and by place in one call, are refused) and returns exactly what went; `restore_phrases` puts that back (first time, note, color, places), leaves a phrase that was marked again meanwhile as it is, skips places of a phrase that is gone or now applies everywhere, and checks the limits again.
- `note_highlights(item_id, lang)`: a row means the highlights are switched on for that note. `lang` is a language tag (letters, digits and `-`, up to 20 characters) used to match text, or empty.
- A note with a `note_highlights` row shows its highlights; without one, the interface treats it as an ordinary note (see [editor](editor.md#highlights)). Switching it off keeps the highlights.
- Only notes can have any of them. Limits: a phrase has 1 to 200 characters (any number of words, so a sentence can be highlighted); at most 2,000 phrases per note and 500 per call; control and invisible characters are refused. A call changes everything or nothing, in one `BEGIN IMMEDIATE` transaction.
- None of these tables is reachable through MCP, search or export. `undo_batch` keeps a note that has a row in any of them.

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
- The schema version is kept in `PRAGMA user_version` (now 3). Only the app migrates, from version 1 or 2: it first copies the database to a `backups/` folder beside it (`VACUUM INTO`, newest three kept per database), then adds what the older schema lacked (version 2: `learned`; version 3: `note_phrases` and `note_highlights`) and bumps the version to 3 in one `BEGIN IMMEDIATE` transaction. The migration can safely run twice. If the copy fails, nothing is changed. Listing or adding a profile still at version 1 or 2 reads it as it is and never migrates it. The MCP program opens a profile with `Db::open_shared` (existing file only, never creates, migrates or seeds) and refuses any schema other than 3, saying what to do. A profile moved to another folder leaves its old database with `PRAGMA application_id` 0x4d4f5645 (`user_version` unchanged, so the kept copy still opens in the app), and a program still connected to it stops. `Db::data_version()` (`PRAGMA data_version`) tells a connection that another one has committed. Every write transaction starts `IMMEDIATE`, because a deferred read-then-write fails with a snapshot error beside a second writer.
- The app detects outside writes (for example with `PRAGMA data_version`) and refreshes.
- The file must not live in a network or cloud-synced folder.

## Backup and export

- The database is copied before every migration (see Sharing the database), keeping the newest three. Planned: copies on a schedule. Moving a profile does not move its `backups/` folder yet.
- Planned: export a topic or the whole library in the [import format](import-format.md), including keys; a full export may also include the review log.
- A file with a newer format `version` than the app supports is rejected with a clear message.

Where a profile's folder lives is recorded in the app database, not in the profile: see [The app database](profiles.md#the-app-database) for its schema. The schema of each profile database is unchanged.
