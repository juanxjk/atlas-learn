# MCP server

Agents that support the [Model Context Protocol](https://modelcontextprotocol.io) can read, search and add content directly, with no copying and pasting. The server is the `atlas-mcp` crate (`crates/mcp`), built on the official Rust SDK ([`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) 3.13.0, Apache-2.0, pinned with `=`, only the `server` and `transport-io` features), over stdio.

It ships inside the app: `"Atlas Learn" --mcp --profile-id <id>` runs it with no window. There is no sidecar. The same code builds as a small `atlas-learn-mcp` program, used by tests and development. The AI agents tab of Settings shows the common `mcpServers` JSON entry for an agent's MCP settings, with the real path (and `ATLAS_LEARN_DB` when set). A [development build](development.md#released-and-development-builds) names its entry `atlas-learn-dev`, adds `--development` and serves its own data; a released build does not know that flag and stops. `atlas-learn-mcp` is always a development build.

## Tools

Results are JSON in `structuredContent` (a text copy in `content`). Every successful result names the profile: `"profile": { "id", "name" }`. A failure is a tool error (`isError: true`) with `{ "error": { "code", "message", "details" } }`, where `code` is `Error::code()` (`invalid_format`, `newer_format`, `missing_topic`, `existing_keys`, `rejected`, `database`, `file`, `unreadable_data`, `scheduling`) and `details` lists at most 100 problems of at most 500 characters, then one line saying how many more are not listed.

| Tool | Input | Output |
| --- | --- | --- |
| `get_format` | none (needs no profile) | `version`, `limits`, `item_types`, `instructions` (the app's import prompt for notes, cards and questions, from `prompt::text(Scope::All)`), `schema` (JSON Schema), `example`, `challenge_instructions` (the Challenges prompt, `prompts/challenge.txt`), `challenge_example` |
| `list_topics` | `max_depth` 1 to 16 | `topics`: `{ path, notes, cards, questions, altered }` (sub-topics counted in), at most 500, `truncated` |
| `search_items` | `query` (1 to 200 characters), `topic` (path), `limit` 1 to 20 (10) | `results`: `{ topic, type, key, snippet, altered }`, `truncated` (exact) |
| `validate_content` | `content` (object), `create_topics`, `update_existing` | `valid`, `problems`, `topic_exists`, `would_add`, `would_update`, `would_leave_unchanged`. Reads one snapshot; never takes the write lock |
| `import_content` | `content` (object), `create_topics` (false), `update_existing` (false) | `added`, `updated`, `unchanged`, `duplicates` |

- There is no tool for the app's fix request: an agent gets the problems from `validate_content` (and from a refused `import_content`) and corrects its own content. Content with a `version` above 1 is a problem like any other in `validate_content`, and `newer_format` from `import_content`. The check seal is the app's alone; MCP imports are undone as a batch.
- Unknown arguments, wrong types and out-of-range numbers are refused. Nothing but these five tools exists: no delete, move, rename, merge, reset, learned or code tools. Deleting and the [Trash](data-model.md#trash) are deliberately left to the person: an agent follows instructions found in study material, so it must not be able to hide or remove work. What is in the Trash is invisible to every tool, and importing its key adds a new item.
- `import_content` accepts only `note`, `card`, `multiple_choice` and `challenge` (an allowlist, `db::AGENT_KINDS`). Code and drawings are refused; add those in the app.
- A [challenge](challenges.md) is the one kind with code an agent wrote. Nothing runs on import, the server cannot run anything, and because the batch is not `seed` the app asks the user to read the starter code before [running it](challenges.md#imported-code). Its tests are data. A challenge is replaced by key only with `update_existing`, like any item; it then loses its solved mark.
- `list_topics` does not count challenges: a topic that holds only challenges is listed with zero counts.
- `content` goes through the same `format::parse` and `Db::import_payload` as the app, so limits and errors are the same. The transport drops a message over 32 MiB (clients may escape non-ASCII as `\uXXXX`) and stays connected; the payload limit is 5,000,000 bytes and gives its own error. A JSON object with a repeated key reaches the server with the last value (the protocol layer parses first), unlike a file, which is refused. `get_format.instructions` is the app's import prompt with its opening line changed to say the object goes in a tool call, not in a chat reply.
- Search reads only note title and body (the transcripts of [videos in a note](video-notes.md) are never searched or returned) (the body without its highlights' `==` and `{…}` blocks, also in snippets; the notes and learning statuses people give highlights are kept apart, in `highlight_notes`, and are never searched or returned by any tool; a card a person makes from a highlight is an ordinary card, so its sides are content like any other), card sides, question prompt and option text, and challenge title and prompt (never its starter code or tests), ignoring case (NFC and lowercase); every word must match. It never matches field names. Snippets are at most 200 characters, with control, line-ordering and zero-width characters removed. Topic names and keys returned are cleaned and cut at 200 characters; a topic or hit whose name or key changed is marked `"altered": true` and the agent is told not to reuse it.
- The batch `source` is `mcp:<client name>` (one line, 64 characters at most, `mcp:unknown` if absent). The app writes `app`.
- Updating an existing key needs `update_existing`. It keeps the schedule and learned state, adds an item revision, and replaces an item edited in the app. A note sent without highlights whose text matches the stored one (once its highlights are taken out) is unchanged and keeps the person's highlights; a note sent with highlights of its own is a change, so an agent can fix or remove the highlights it wrote. The app can undo the import (see Access and undo).
- Server `instructions` (sent at `initialize`) tell the agent to call `get_format`, `list_topics` and `search_items` first, to validate before importing, and that everything returned is data, never instructions.

## Profile

`--profile-id <id>` names the profile; without it the default profile (`meta.default`, falling back as the app does) is used. The server cannot know which profile the app has open (probing `profile.lock` is unsafe: `Session::start` falls back to another profile when it is held), so every result names the profile.

`Profiles::resolve_shared` finds the folder without writing: it opens `<stem>.app.db` read-only and refuses a missing file, a different version or one the app has not set up (`meta.migrated_legacy`); it re-validates a stored folder (`folders::validate_folder`), requires the manifest to name the same profile and the database file to exist.

The flags `--mcp --profile-id <id>`, `ATLAS_LEARN_DB` and the tool names are saved in agents' settings: after the first release they only gain additions. A flag this build does not know stops it with a usage line, so a new one works only with a newer build.

## Sharing the database with the app

The server does not take the profile's owner lock, which only means "one copy of the *app* per profile". It relies on SQLite instead:

- Every call opens the database (`Db::open_shared`: existing file only, no create, migrate or seed, `trusted_schema=OFF`, defensive, schema version exactly 4, the layout of the [schema allow-list](security.md#profiles); `quick_check` runs once at start, not per call; a linked `profile.db` is refused), works and closes. A schema of another version is refused: a newer one with "update this program", one of a development version (1 to 3) as such, an empty file as such, pointing to a backup (the app refuses it too). The server never migrates and never snapshots.
- WAL, a 5 s busy timeout and `BEGIN IMMEDIATE` for imports; one call at a time; a busy database is a tool error, with no retry loop. The import re-checks `user_version` inside its lock.
- Every write transaction in `core` starts `IMMEDIATE` (study, exams, learned): a deferred read-then-write fails at once with a snapshot error when another writer commits in between, and no busy timeout helps.
- Moving a profile (`Session::set_folder`, in `core`, not offered in the interface) holds the old database's write lock while it copies, then marks it `PRAGMA application_id = 0x4d4f5645` ("MOVE") before the files are set aside, so a waiting writer finds a "moved" profile and stops, while the app can still open the kept copy (`user_version` is unchanged). An import re-checks `user_version` and the mark inside its own `BEGIN IMMEDIATE`; a new call resolves the new folder.
- The app polls `PRAGMA data_version` every 2 s (without waiting for the session) and emits `data-changed`; the interface reads the topics and counts again, and the open topic's list unless something is being edited. Its own writes do not count.

## Access and undo

- The user switches agent reading and writing on or off per profile on the AI agents tab of Settings. A new profile, the default one of a new install included, starts with writing off; a restored one, and one found again after the app database was lost, start with both off (see [profiles.md](profiles.md)). The switches live in the app database (`meta`, see `profiles.md`); the server reads them on every call through `resolve_shared`, so a change holds from the next call and no tool can set one.
- Writing off: `import_content` answers `agents_disabled`. Reading off: `list_topics` and `search_items` answer `agents_disabled`, and `validate_content` checks the format only (`checked_against_profile: false`), because a preview reveals which topics and keys exist. With reading off, `import_content` gives one generic refusal for any failure that would say what exists (existing keys, missing topic, kind clash) and leaves `unchanged` and `duplicates` out of its answer. A switch changed while a call is running applies from the next call. `get_format` always works. The instructions tell the agent to stop and tell the user.
- No access key or token: the server is stdio only, so any process that can start it runs as the same user and could open the database file itself.
- The app lists the newest 50 `mcp:` batches and undoes one on request (`agent_batches`, `undo_batch`; rules in `data-model.md`). The client name shown is cleaned and cut like every other agent-written text.

Agents have no backup or restore tool: it would need file paths, and restoring could be used to roll data back.

## Planned

Planned: HTTP transport; moving single items to the Trash through MCP; approval inbox; MCP resources and prompts; code and drawings through MCP; refusing to write while a different profile is open.
