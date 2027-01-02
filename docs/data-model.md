# Data model

## Identity and re-import

- The app gives every stored item its own ID, and never gives it again: a new item takes one more than the highest there is or ever was (`item_ids.last` records the highest removed one, `trash::next_item_id`). Things kept by id outside the database, such as the "I have read this code" tick, can therefore not pass to another item.
- An item may carry an optional `key`, chosen by its author and unique within its topic.
- Importing a key that already exists in the topic updates that item and keeps its schedule. A new key adds an item.
- Replacing an item overwrites edits made in the app. In a note it also deletes the highlight notes, learning statuses and card links of highlights the new text no longer names; a replaced challenge loses its solved mark, and a replaced note of the person's own asks for consent again before its code runs. An app import cannot be undone, so the [check](import-format.md#checking-before-importing) lists all of this first.
- Exact duplicates are counted at import, with or without a key, by comparing content fingerprints computed then; no hash is stored.

## History

| Record | Holds |
| --- | --- |
| Review log (append-only) | Item, revision, time, rating, response time, chosen option |
| Item revision | The content after each change, so a review traces to what was shown |
| Import batch | Source (`app` for the app's file and paste imports, `mcp:<client name>` for the MCP server), time, format version |
| Exam attempt | [Settings](#exams), item revisions shown, answers, result ([exam mode](exam-mode.md)) |

- An import batch whose source starts with `mcp:` can be undone (`Db::undo_batch`, `undo.rs`): items it added are removed, items it replaced go back to the previous revision, in one `BEGIN IMMEDIATE` transaction. An item with a review, an exam answer, a learned mark, a highlight note, a later revision, or that the user moved to another topic is kept (highlights count as a change, like any edit, and a highlight note counts like a learned mark: the person's work is never undone with the import), and the batch stays listed while anything is kept. Topics it created stay. App imports and edits are not undone this way.
- Deleting moves to the [Trash](#trash) and keeps all of this; only deleting permanently removes it. An undone import is not a delete: what it removes does not go to the Trash.

### Exams

- `exams` holds `requested` (the number of questions asked for), `include_learned` and `total` (the number drawn, kept because a permanent delete removes rows of `exam_questions`), beside the times and `correct`. All three are NULL for an exam started before they existed.
- `exam_topics` (`exam_id`, `topic_id`) lists the topics chosen, not their subtopics; both columns cascade. Merging a topic moves its rows to the destination (once, if the exam had both). A topic in the Trash keeps them; one removed for good leaves the list, so a reused topic id never takes over an old exam.

## Editing

Items can be edited in the app, through the same validation as imports. Notes have a Markdown editor with Edit and Preview tabs. An edit, or an update by `key`, keeps the schedule. Planned: a "reset progress" action.

## Highlights

A highlight is part of a note's `body`: a `==text==` marker with an optional attribute block that holds only a color and an opaque id, `{blue}`, `{id=k7f2m9qa}` or `{blue id=k7f2m9qa}` (syntax in [editor](editor.md#highlights)). The id is `[a-z0-9]{4,16}`. A highlight change is a note edit, so it creates an item revision like any other edit, and the marker (with its color and id) is part of the body in an export. An id names one highlight: whenever a note's body is stored (`create_note`, `update_note`, an import that adds or replaces a note, and its preview), core keeps each id on its first marker only (`highlights::dedupe_ids`, through `db::stored_content`, before the comparison with the stored note, so the same payload imports again as unchanged, and before `prune`). A later marker with the same id, such as a highlighted passage copied in the editor, loses its `id=` and keeps its color, or loses its block; if taking the block out would change how the text reads (a letter right after it, or a literal `{blue}` that would become the block) it keeps an empty `{}`, and the visible text never changes. Core ignores the markers where they must not matter (`highlights.rs`): comparing and fingerprinting a note's body for re-import and update, and `search_items`. `undo_batch` keeps a note that was changed after the batch, highlights included, as for any edit.

The note a person writes on a highlight, its learning status and the key of the card made from it are never in the text. They are kept in the `highlight_notes` table (`highlight_notes.rs`), under the highlight's id:

- Columns: `item_id` (references `items`, `ON DELETE CASCADE`), `hid` (the id, 4 to 16 characters), `note` (empty when none), `status` (`''`, `study` or `known`, by a `CHECK` and `STATUSES`), `card_key` (empty, or the folded text the highlight's card was made under, written only by core); the primary key is `(item_id, hid)`. A row exists only while it has a note, a status or a card key. The MCP server only takes rows by `(item_id, hid)` when an import replaces a note.
- Like the learned mark, it is the user's own work: writing one creates no item revision, is not part of the content fingerprint, and never reaches an export, the [import format](import-format.md), the MCP server or search. `update_note`, an update by `key` and a re-import never write to the table, apart from `prune` below; `prune` removes a row only when the body no longer holds its id as a whole `id=` token; a note whose id is not on a highlight (inside code, say) is kept and not shown. Deleting the item deletes its highlight notes, and `undo_batch` keeps an item that has any.
- `Db::highlight_notes(item_id)` lists them ordered by id, as `{id, note, status, card}` (`card` says a card key is kept; the key itself is not returned). `Db::set_highlight_notes(item_id, changes)` writes `{id, note?, status?}` in one `BEGIN IMMEDIATE` transaction, all or nothing: the item must be a note, each id must match `[a-z0-9]{4,16}`, each note is stored NFC and trimmed, on one line, with no control or invisible characters and at most 500 characters, and a status must be one of the three. A field that is given replaces the stored one (empty clears it) and one that is left out stays; a row left with no note, no status and no card key is deleted. At most 500 entries per call and 2000 per note. Saving the text of a note (`update_note`, or an import that replaces it) deletes, in the same transaction, the rows whose id the new text no longer names (`highlight_notes::prune`), so a removed highlight's note is really gone; the interface writes it back if the removal is undone.

Cards from highlights (`highlight_cards.rs`):

- `create_highlight_cards(item_id, [{id, front, back}])` (at most 500 per call, one `BEGIN IMMEDIATE` transaction, all or none) finds each highlight by its id in the note's stored body (an id the text does not name is refused), folds its text (`fold_text`: without `*`, `~` and escapes, NFKC, lowercase, one kind of apostrophe and hyphen, no invisible characters, one space; inline formulas are kept as written, so `$X$` and `$x$` are two words) and makes an ordinary card in the note's topic, tagged `phrase`, keyed `ph-<note id>-<16 hex digits of the FNV-1a 64 hash of the folded text>`, through the same validation as any card. The folded text is kept in the row's `card_key`, so the highlight keeps its card after its text is edited. A kept key is replaced only when its card is no longer in the topic and the highlight now holds another word: the new word then gets its own card. A key that is already a card in the topic is skipped, never changed (asking twice is harmless and a card edited in the app is kept); one held by an item of another kind is refused. Two highlights of the same word in one note share one card; cards are per note, so the same word highlighted in two notes makes two cards (the key holds the note's id), as intended. An id that a stored body still names on more than one marker (a body stored before the dedupe) is refused with "that highlight is in this note more than once; edit the note and save it again", so a card is never keyed by the wrong word.
- `highlight_cards_made(item_id)` gives the numbers (in reading order of the stored body) of the highlights whose card exists, by the kept `card_key` or else by the text now, in one query. A highlight is made when the card of its kept key exists, or else the card of its text now. A highlight whose row was pruned (its id left the text) and was brought back by Undo finds its card by its text, and so does every marker of an id that the body repeats: Undo writes back the note and status only, never `card_key`, which only core writes.
- Known edge, accepted: moving a note to another topic makes its cards again there. A card in the Trash does not count as made.

Highlighted words (`highlight_words(topic?, after?, limit)`): every highlight of the notes, with its number in the note (`index`), id (empty while it carries nothing), text (without formatting marks, formulas as written; at most 200 characters without splitting a formula, except a first formula longer than that), `cut` (whether that left something out), `source` (the same stretch as written, for a list and a card front that draw formulas), note, status, whether its card exists (`card`: by the key kept for it or by its text now, as `highlight_cards_made` does), note title and topic, in note order and reading order. Plain highlights are listed too, with an empty note and status. Only the notes whose text holds `==` are read (the rows of each are found by the primary key), a page holds at most 500 highlights, and `next` is a cursor (note id and how many of its highlights were given). A highlight whose id the text repeats is listed with no id, note or status; a row whose id is no longer in the text is not listed. It is a command of the app only; the MCP server has no such tool.

## Video notes

A note keeps the transcript of each YouTube video its text links to in the `video_transcripts` table (one row per note and video): the video id, its title, a language, where the transcript came from and the transcript. It is the person's own copy, like a highlight note: no revision, not in the content fingerprint, never exported, imported, searched or returned by MCP; deleting the item deletes it and `undo_batch` keeps a note that has one. See [Video notes](video-notes.md).

## Learned state

A note, a quick card or a multiple-choice question can be marked as **learned**. This is the user's own progress, not content.

- Stored in the `learned` table: `item_id` (primary key, references `items`, `ON DELETE CASCADE`) and `at`, the time it was first marked. A row means learned; no row means active.
- It is a separate table, so marking creates no item revision, is not part of the content fingerprint, and never reaches an export or the [import format](import-format.md). Importing never sets it, and an update by `key` or an edit in the app keeps it.
- It does not touch the schedule or the review log. Drawings and challenges cannot be marked yet.
- `set_learned` changes at most 500 items per call and refuses a missing id or an unsupported kind, all or nothing.

## Coding challenges

A [challenge](challenges.md) is an item (`kind = 'challenge'`), keyed and revised like the others. A submitted attempt is a review log row with `source = 'challenge'`, a rating of 3 (all tests passed) or 1, and the solution's total milliseconds as the response time. No schedule row is made. A challenge is solved when its current revision has a passing row. Solutions are not stored.

## Trash

Deleting an item or a topic moves it to the Trash (`trash.rs`). Nothing is copied or rewritten: the row gets the `trash_id` of an entry, and keeps its id, schedule, review and exam history, highlight notes, learned mark and transcripts.

| Table or column | Holds |
| --- | --- |
| `trash` (`id` AUTOINCREMENT, `at`, `topic_id`, `purged`) | One entry per delete. `topic_id` is set for a topic, empty for a single item |
| `items.trash_id`, `topics.trash_id` | The entry that holds the row; empty when live |
| `item_ids` (`id` = 1, `last`) | The highest item id ever removed |

- Every read of items and topics goes through the temporary views `live_items` and `live_topics`, made on each connection, so a file cannot define them. A test (`crates/core/tests/unit/trash/source_tests.rs`) fails when a query names `items` or `topics` directly and is not on its list. A write to a trashed item (review, edit, mark, highlight) is refused with the code `in_trash`.
- Indexes on `items(topic_id)`, `items(trash_id)`, `topics(parent_id)`, `review_log(item_id)`, `exam_questions(item_id)` and `exam_topics(topic_id)` keep a large permanent delete short, so it does not hold the write lock for seconds.
- An entry for a single item that holds more than one (a damaged file) is neither restored nor purged.
- The unique indexes `items_key` and `topics_sibling` cover live rows only, so a new item or topic can take the key or name of a trashed one, including by import: the import adds, it never touches what is in the Trash.
- Deleting a topic puts it, its subtopics and their items under one entry. What was trashed earlier keeps its own entry. Merging a topic carries its trashed content along without renaming or counting it.
- `restore_entry(entry, destination)` brings an entry back where it was, at the top level (topics) or into a chosen topic. When the original place is gone or too deep it changes nothing and answers `needs_destination`. A key or name taken meanwhile gets a suffix (`key-2`, `Name (2)`); a renamed challenge key is a new revision, so it loses its solved mark.
- `purge_entries(entries)` deletes for good, all or nothing: items with their revisions, schedule, review log, exam question rows, highlight notes, learned mark and transcripts. Exam scores and settings stay (a purged topic leaves the list of an exam's topics), and an unfinished exam that held a purged question has to be started again. A purged topic that still holds something trashed earlier stays, hidden, until that entry is restored or purged. Freed pages are overwritten (`secure_delete`) and the write-ahead log is truncated if no other program is reading.
- Nothing is emptied automatically.

## Released layouts

Each layout has its own number, frozen at the first release, and changes on its own (the compatibility rule is in `AGENTS.md`):

| Layout | Number |
| --- | --- |
| Profile database (`user_version`), with the item JSON in it | 4 |
| App database | 1 |
| Profile folder and `profile.json` | 1 |
| Backup (`backup.json`), which also names the database schema | 1 |
| Study in a GitHub repository | 1 |
| [Import format](import-format.md) | 1 |

- The import format, stored item JSON and the GitHub manifest refuse fields they do not know, so every addition to them is a new version, and the app reads the older ones too. A study or export is to be written with the lowest version that can hold it. `profile.json` and `backup.json` ignore unknown fields (`profile.json` keeps them when rewritten).
- The `--mcp` flags and MCP tool names saved in agents' settings only gain additions.
- The names of the settings kept on the device only gain additions; a reader falls back to its default on a value it does not know (`deviceKeys.test.ts`).
- The released app's identifier is `io.github.juanxjk.atlaslearn`. Development builds add `.dev`.
- `crates/core/tests/fixtures/schema_v4.sql` and `app_schema_v1.sql` are frozen copies that migration tests start from, and `tests/backups/` keeps a backup made by each release.

Planned: record which app version wrote a profile.

## Sharing the database

Each [profile](profiles.md) is a folder whose `profile.db` is a separate SQLite file; what follows applies to each. The app and `atlas-learn-mcp` use the same files.

- `core` decides its location, so both programs agree without depending on Tauri.
- WAL mode with a busy timeout (about 5 s), short write transactions and `BEGIN IMMEDIATE` for imports.
- The schema version is kept in `PRAGMA user_version` (now 4, the first released one). Nothing is migrated yet. Versions 1 to 3 were written only by development builds from before the first release: every way in (open, the MCP server, adding a folder, backing up, restoring) refuses them and changes nothing in the database; only SQLite's own recovery of a change that was cut off can happen first (see below), and the profile folder can get its lock file. The first migration after a release starts from 4 and copies the database to a `backups/` folder beside it first (`db::snapshot`, `VACUUM INTO`, newest three kept per database). The MCP program opens a profile with `Db::open_shared` (existing file only, never creates or seeds) and refuses any schema other than the current one, saying what to do. A profile moved to another folder leaves its old database with `PRAGMA application_id` 0x4d4f5645 (`user_version` unchanged, so the kept copy still opens in the app), and a program still connected to it stops. `Db::data_version()` (`PRAGMA data_version`) tells a connection that another one has committed. Every write transaction starts `IMMEDIATE`, because a deferred read-then-write fails with a snapshot error beside a second writer.
- The app detects outside writes (for example with `PRAGMA data_version`) and refreshes.
- The file must not live in a network or cloud-synced folder.

## Backup and export

- The user can save a profile as a folder or zip and restore it as a new profile: see [Backup and restore](profiles.md#backup-and-restore).
- From the first migration on, the database is copied before it (see Sharing the database). Planned: copies on a schedule. Moving a profile does not move its `backups/` folder yet.
- Planned: export a topic or the whole library in the [import format](import-format.md), including keys; a full export may also include the review log.
- An import with a `version` other than 1 is refused. A higher one is checked before the strict reading, so a newer file is called newer whatever else it holds.
- A database of a newer schema is refused, unchanged: `user_version` is read before anything writes (the journal mode included), and the log of such a database is not moved into its file on close. The app database is treated the same way.
- When a `-journal` sits beside a database (a change that was cut off), the version is first read from the file's header, and a newer or development one is refused before SQLite opens the file, so nothing is rolled back. A header that says nothing of the kind proves nothing: SQLite then rolls back, which restores what was last committed, and the version is judged after that (also under the write lock of a move).
- A database with `user_version` 0 is set up only if it holds no table, and only when it is being created or is the default profile's in its own place and was never opened (a first start may have been cut off). Otherwise it is refused unchanged, so an emptied or replaced file is not passed off as a new profile: the default one, once opened, is refused when emptied too (a deleted file of it is still made again, and after a lost list an empty one is set up). An empty file is refused before SQLite opens it, which would delete the logs beside it.
- Stored item JSON is read with the same strict types: an unknown field or item type under a known schema version fails whole lists as unreadable data.

Where a profile's folder lives is recorded in the app database, not in the profile: see [The app database](profiles.md#the-app-database) for its schema. The schema of each profile database is unchanged.
