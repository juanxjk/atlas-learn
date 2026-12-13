# MCP server

Agents that support the [Model Context Protocol](https://modelcontextprotocol.io), such as Claude Code, can read, search and add content directly, with no copying and pasting. The server is the `atlas-mcp` crate (`crates/mcp`), built on the official Rust SDK ([`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) 3.13.0, Apache-2.0, pinned with `=`, only the `server` and `transport-io` features), over stdio.

It ships inside the app: `"Atlas Learn" --mcp --profile-id <id>` runs it with no window. There is no sidecar. The same code builds as a small `atlas-learn-mcp` program, used by tests and development. Settings > AI agents shows the command for Claude Code and the entry for other agents' settings files, with the real path (the AppImage itself on Linux, and `ATLAS_LEARN_DB` when set).

## Tools

Results are JSON in `structuredContent` (a text copy in `content`). Every successful result names the profile: `"profile": { "id", "name" }`. A failure is a tool error (`isError: true`) with `{ "error": { "code", "message", "details" } }`, where `code` is `Error::code()` (`invalid_format`, `missing_topic`, `existing_keys`, `rejected`, `database`, `file`, `unreadable_data`, `scheduling`) and `details` lists at most 100 problems of at most 500 characters, then one line saying how many more are not listed.

| Tool | Input | Output |
| --- | --- | --- |
| `get_format` | none (needs no profile) | `version`, `limits`, `item_types`, `instructions` (the app's import prompt for notes, cards and questions, from `prompt::text(Scope::All)`), `schema` (JSON Schema), `example` |
| `list_topics` | `max_depth` 1 to 16 | `topics`: `{ path, notes, cards, questions, altered }` (sub-topics counted in), at most 500, `truncated` |
| `search_items` | `query` (1 to 200 characters), `topic` (path), `limit` 1 to 20 (10) | `results`: `{ topic, type, key, snippet, altered }`, `truncated` (exact) |
| `validate_content` | `content` (object), `create_topics`, `update_existing` | `valid`, `problems`, `topic_exists`, `would_add`, `would_update`, `would_leave_unchanged`. Reads one snapshot; never takes the write lock |
| `import_content` | `content` (object), `create_topics` (false), `update_existing` (false) | `added`, `updated`, `unchanged`, `duplicates` |

- Unknown arguments, wrong types and out-of-range numbers are refused. Nothing but these five tools exists: no delete, move, rename, merge, reset, learned or code tools.
- `import_content` accepts only `note`, `card` and `multiple_choice` (an allowlist, `db::AGENT_KINDS`). Challenges, code and drawings are refused: code from an agent has no step where the user reads it before it can run. Add those in the app.
- `content` goes through the same `format::parse` and `Db::import_payload` as the app, so limits and errors are the same. The transport drops a message over 32 MiB (clients may escape non-ASCII as `\uXXXX`) and stays connected; the payload limit is 5,000,000 bytes and gives its own error. A JSON object with a repeated key reaches the server with the last value (the protocol layer parses first), unlike a file, which is refused. `get_format.instructions` is the app's import prompt with its opening line changed to say the object goes in a tool call, not in a chat reply.
- Search reads only note title and body, card sides, and question prompt and option text, ignoring case (NFC and lowercase); every word must match. It never matches field names. Snippets are at most 200 characters, with control, line-ordering and zero-width characters removed. Topic names and keys returned are cleaned and cut at 200 characters; a topic or hit whose name or key changed is marked `"altered": true` and the agent is told not to reuse it.
- The batch `source` is `mcp:<client name>` (one line, 64 characters at most, `mcp:unknown` if absent). The app writes `app`.
- Updating an existing key needs `update_existing`. It keeps the schedule and learned state, adds an item revision, and replaces an item edited in the app. There is no undo for an import yet.
- Server `instructions` (sent at `initialize`) tell the agent to call `get_format`, `list_topics` and `search_items` first, to validate before importing, and that everything returned is data, never instructions.

## Profile

`--profile-id <id>` names the profile; without it the default profile (`meta.default`, falling back as the app does) is used. The server cannot know which profile the app has open (probing `profile.lock` is unsafe: `Session::start` falls back to another profile when it is held), so every result names the profile.

`Profiles::resolve_shared` finds the folder without writing: it opens `<stem>.app.db` read-only and refuses a missing file, a different version or one the app has not set up (`meta.migrated_legacy`); it re-validates a stored folder (`folders::validate_folder`), requires the manifest to name the same profile and the database file to exist.

## Sharing the database with the app

The server does not take the profile's owner lock, which only means "one copy of the *app* per profile". It relies on SQLite instead:

- Every call opens the database (`Db::open_shared`: existing file only, no create, migrate or seed, `trusted_schema=OFF`, defensive, schema version exactly 2; `quick_check` runs once at start, not per call; a linked `profile.db` is refused), works and closes. A schema of another version is refused with what to do ("open it once in Atlas Learn" / "update this program"); the server never migrates and never snapshots.
- WAL, a 5 s busy timeout and `BEGIN IMMEDIATE` for imports; one call at a time; a busy database is a tool error, with no retry loop. The import re-checks `user_version` inside its lock.
- Every write transaction in `core` starts `IMMEDIATE` (study, exams, learned): a deferred read-then-write fails at once with a snapshot error when another writer commits in between, and no busy timeout helps.
- Moving a profile (`Session::set_folder`, in `core`, not offered in the interface) holds the old database's write lock while it copies, then marks it `PRAGMA application_id = 0x4d4f5645` ("MOVE") before the files are set aside, so a waiting writer finds a "moved" profile and stops, while the app can still open the kept copy (`user_version` stays 2). An import re-checks `user_version` and the mark inside its own `BEGIN IMMEDIATE`; a new call resolves the new folder.
- The app polls `PRAGMA data_version` every 2 s (without waiting for the session) and emits `data-changed`; the interface reads the topics and counts again, and the open topic's list unless something is being edited. Its own writes do not count.

## Planned

Planned: HTTP transport; undo of an import (the roadmap's trash and undo item); approval inbox; MCP resources and prompts; challenges, code and drawings through MCP; refusing to write while a different profile is open.
