# Profiles

Each profile has its own topics, items, history, schedules and exams. Profiles organise data; they are **not** a security boundary. There are no passwords and no encryption: anyone with access to the computer account can open any profile or read its file.

## Layout

**A profile is a folder.** Every profile, the default one included, is one folder:

```text
<profile folder>/
  profile.json   manifest: { "version": 1, "id": "<id>", "name": "<name>" }
  profile.db     the profile's SQLite database (and -wal, -shm while open)
  files/         files that belong to the profile (empty today; images, Excalidraw files later)
  profile.lock   held while the profile is open (see Ownership)
```

All names are fixed in `crates/core/src/profile_folder.rs`; none comes from text the user typed. A folder is easy to back up, move or, later, export as a zip; the manifest's `version` is what an import can rely on (manifests written while this was built called it `format`, which is still read). A newer `version` is refused wherever a folder is used: added, opened (also when already listed), backed up, served to agents or restored; such a manifest is never written over. When the app database is rebuilt, a folder of a newer version (manifest or database) is listed and not replaced by an older copy, nor removed by the sweep of unfinished restores. Its card on the Profiles screen says it was written by a newer version. Fields of a manifest that a build does not know are kept when it writes the manifest again. The manifest repeats the id and name; the app database is authoritative for the list.

A profile with no folder of its own lives in the **data root**: `<system data folder>/atlas.profiles/<id>/` (the default profile: `atlas.profiles/default/`). A profile with its own folder lives wherever the user chose.

## The app database

The app keeps its own database, `<system data folder>/atlas.app.db` (`app_db.rs`). It never moves and holds no study data. `PRAGMA user_version` 1; WAL, a 60-second busy timeout, short `BEGIN IMMEDIATE` writes, so two copies of the app take turns without a lock file.

| Table | Columns | Meaning |
| --- | --- | --- |
| `profile` | `id TEXT PRIMARY KEY` (`default` or 16 hex digits), `name TEXT NOT NULL` (unique, ignoring case), `folder TEXT NULL` (canonical path of the profile's own folder, unique, ignoring case; `NULL` means its place in the data root), `created_at INTEGER NOT NULL`, `last_opened_at INTEGER NULL` | Every profile the app knows, opened before or only saved |
| `meta` | `key TEXT PRIMARY KEY`, `value TEXT NOT NULL` | `default` = the profile that opens at start; `migrated_legacy` = the old layout was imported; `migration_notice` = shown once; `agents_read:<profile id>` and `agents_write:<profile id>` = `0` when the user switched agent reading or writing off (a missing key means on, so profiles that existed before the switches keep working; a new profile gets `agents_write` = `0`: one made or added later, and the default profile of a new install, meaning there was no old database or registry and no `default` folder in the data root). A profile found again after the app database was lost gets both `0` |

- A newer `user_version` is refused ("the list of profiles was written by a newer version of the app") and the file kept.
- The default order is the default profile first, then in the order they were made.

`ATLAS_LEARN_DB`, for development, still names a file (the old default database). Everything else is named after it: `<stem>.app.db`, `<stem>.profiles/`, so with `dev.db` you get `dev.app.db` and `dev.profiles/`, and the real data folder is not touched.

## Profiles from the older layout

Earlier builds kept profiles as files beside one another: `atlas.db` (the default), `atlas.db.profile-<id>.db` and `atlas.db.profiles.json`. When `atlas.app.db` does not exist, the first use imports them, once, in one `BEGIN IMMEDIATE` transaction guarded by `meta.migrated_legacy` (two copies starting together migrate once):

- The list comes from the JSON registry, or is rebuilt from the files present with names "Recovered profile N" (a damaged registry is not repaired, only read; ids other than `default` or 16 lowercase hex digits are ignored).
- Each profile is copied into `atlas.profiles/<id>/` with `VACUUM INTO` through a temporary name, checked with `PRAGMA quick_check`, given a manifest and `files/`, and only then listed. A profile that cannot be copied is not listed, stays where it was, and a notice names it (once).
- **The old files are never changed or renamed.** The JSON is copied to `….profiles.json.migrated`; when there was no registry, an empty file of that name is left, so an import is still known about if the app database and the data root are lost. An older build still starts from the old files, but does not see anything done afterwards.
- **Nothing is ever deleted if the migration runs again** (for example because `atlas.app.db` was deleted). A folder in the data root that already holds the same profile (matching manifest id, passing the foreign-folder checks) is **adopted** as it is, never replaced by the older copy; folders there that the list does not know (profiles made after the first migration) are listed again, named from their manifest or "Recovered profile N"; anything else in the way is renamed `….moved-<time>` before the copy. The first migration waits up to 60 seconds for the app database, so a second copy starting during a large migration does not fail. The agent switches are lost with the app database, so every profile found again, the default and restored ones included, gets agent reading and writing **off** until the user allows them again. The database counts as lost when the data root already has something under a profile's id (also a folder the profile was moved out of) or cannot be read, or the `….profiles.json.migrated` mark exists (a profile folder imported before this mark was written for a missing registry does not have it); a first migration that was interrupted looks the same and also ends with both off.

## Adding, choosing and removing profiles

**A profile is its folder.** The Profiles screen lists profile folders; a card shows the profile and where its folder is. There is no "choose a folder" for a profile. What the user chooses is which folders are profiles, and which one opens at start.

- **New profile** (a dialog): a name and where to keep it, either the app's own place (`<data root>/<id>/`) or **a folder the user picks**, which then holds the profile's files. A folder that already holds a profile, is used by another, contains another's folder or the data root, or lies inside the data root is refused. Anything else in the folder is left alone, and a refusal removes only what this call made.
- **Open a profile folder…**: lists a folder that already holds a profile (`Profiles::add_folder`). It needs a `profile.json` with a `version` this build knows and a `profile.db` that opens read-only with `trusted_schema=OFF` and defensive mode, has a schema version this build knows and passes `quick_check`. A database not laid out as the app writes it (the [schema allow-list](security.md#profiles)) and a backup are refused; the same check applies to "Use the data in that folder". The name comes from the manifest. If the id is not usable or is taken (a copy made by hand), the profile gets a new id, written into the manifest after it is listed. A profile that was kept in the app's own place and removed from the list is listed there again under its own id.
- **Default profile** (a star in the card's corner): the one that opens at start, `meta.default`. Switching profiles in a session does not change it. After the migration it is the profile that was last used. If it cannot be opened, the app opens the first other one that can, and says why.
- **Remove from list** (asks first): deletes the row only. The folder and files are never touched. The open profile and the last remaining one cannot be removed; if the default is removed, another becomes it.
- **Import from GitHub** (a dialog, see [Studies shared in a GitHub repository](import-format.md#studies-shared-in-a-github-repository)): makes a new profile in the app's own place, filled from a repository. It is made by `Profiles::create_filled`, in this order, so a profile that is listed is always complete and a listed profile is never deleted: (1) the app database is opened first, so its first-use scan for unlisted folders is over; (2) the folder layout is made under a staging name, `.importing-<id>`, which is not an id, so a crash half way leaves nothing a later scan would adopt; (3) its database is opened and filled, outside the app database and the session lock; (4) the database is closed; (5) one short `BEGIN IMMEDIATE` transaction on the app database renames the folder to its id, picks the name (a taken name, ignoring case, gets ` (2)`, ` (3)`..., cut so it stays within 40 characters; the manifest is rewritten if the name changed) and inserts the row, with agent writing off as for every new profile. If anything fails, only what this call made, never listed, is removed. The new profile does not become current; the dialog offers to switch.
- Folder checks as everywhere: absolute, no `..`, 1 to 1024 characters, no control characters, an existing writable directory, not a network share, not inside the program's folder, canonical. Synced folders (Dropbox, iCloud) are allowed with a warning that syncing an open database can damage it.
- The folder dialog is `tauri-plugin-dialog`, used from Rust only: no dialog or filesystem permission is in `capabilities/default.json`.

`Session::set_folder` (moving a profile's data to another folder, `FolderMode::Move`, or pointing it at one, `Use`) stays in `core`, tested, but the interface does not offer it. Copying copies the database with `VACUUM INTO` from the live connection, the manifest and `files/` (symbolic links skipped, limits of 8 levels and 10,000 files), sets the old database, manifest and `files/` aside as `….moved-<time>`, and never deletes anything.

## Ownership and unavailable profiles

- `Session` holds `profile.lock` (`File::try_lock`) in the open profile's folder. The lock is only for copies of the *app*: the [MCP server](mcp.md) does not take it and shares the database through SQLite instead. A second copy of the app, or a move from one, that finds it held is refused ("this profile is open in another copy of the app"). A copy that cannot open its last profile falls back to another.
- `open` refuses a missing `profile.db` for every profile except the default one in its own place, so a drive that is not connected never produces an empty database. Such a profile is listed with `available: false` (from `profile_stats`, computed off the session lock) and has no switch button.
- **The app always starts.** `Session::start` tries the last used profile, then the default one, then any other. If none can be opened, the session has **no profile open**: the interface shows the Profiles screen with the reasons, every data command is refused ("no profile is open"), and a profile can be switched to, created or moved.

## Behavior

- Names follow the topic name rules, on one line, 40 characters at most, unique ignoring case. They never become file names.
- A new profile starts empty. The example studies are loaded into the default profile only.
- The app opens the last used profile. If it cannot, it opens another one and says why, and tries the last used one again next start.
- Profiles cannot be deleted in the app.

## Backup and restore

A backup is a checked copy of one profile, as a folder or as the same folder in one zip:

```text
atlas-learn-backup-<name>-<YYYYMMDD-HHMMSS>[-2].zip   (the name is left out when it has no a-z or 0-9)
  profile.db     one consistent database file, no -wal or -shm
  files/         as in the profile; names are a-z 0-9 . _ - only, at most 8 levels
  backup.json    written last: without it, it is not a finished backup
```

```json
{ "version": 1, "kind": "atlas-learn-backup", "made_at": 1798034700, "app": "0.1.0", "schema": 3,
  "profile": { "id": "4f0c2a9be1d37756", "name": "Work" }, "files": { "count": 0, "bytes": 0 } }
```

A `version` or schema newer than the build knows is refused. `made_at`, `app` and `name` are only shown. There is no `profile.json` on purpose, so "Open a profile folder…" cannot make a backup the live profile. A backup holds the whole database (history, schedules, exams, the Trash), but not `backups/`, the agents' switches, device settings or text not saved yet. It is not encrypted.

Limits, the same when writing and reading: 10 GiB uncompressed, 10,000 files, `backup.json` and `profile.json` 64 KB.

**Backing up** (`backup.rs`): the destination may not be inside the data root or a listed profile's folder. The work happens in `<name>-unfinished`, renamed when done: `VACUUM INTO` from a read-only connection (the source is never migrated or changed, and the app and the MCP server stay usable), then `files/`, then the copy is checked (the [schema allow-list](security.md#profiles), so nothing is made that restoring would refuse, and `integrity_check`), then `backup.json`. For a zip the working folder is in the data root instead, and `crates/archive` packs it as `<name>.zip-unfinished`, reads every entry back and only then names it. Nothing existing is replaced. An `-unfinished` folder left by a crash is never removed by the app, because it can hold a full copy of the data. A crash while a zip is being written can likewise leave `<name>.zip-unfinished` in the chosen folder, which is kept for the same reason; the next backup picks another name. Zip backups made at once each claim their own name, as folders do.

**Cancelling** (`backup_cancel`, by the profile's id) sets a flag that the backup looks at between steps, between pieces of each file (writing and reading back the zip too) and, through a SQLite progress handler, during `VACUUM INTO` and the integrity check. A cancelled backup removes its own `-unfinished` folder or zip and the working folder in the data root, and never writes to the profile; if it cannot tell that the copy in the chosen folder is gone, the message says one was left. A working copy in the data root that could not be removed is swept later. Once the backup has its final name it is finished, and a cancel that comes later changes nothing. Quitting is not a cancel: it can leave `-unfinished` behind, like a crash.

**Restoring** (`restore.rs`) always makes a new profile and never writes to the backup or to another profile. It takes a backup folder, a zip, or a profile folder copied by hand (never one with a non-empty `profile.db-journal`, a listed profile's folder, or a folder another copy of the app holds).

1. The preview copies it into a locked `.restoring-<id>` folder in the data root: plain files only, links never followed, bytes counted. A zip is unpacked by `crates/archive`, which takes only the backup's own names (at the top or under one root folder) and refuses unsafe, duplicate, overlapping or encrypted entries. A few unusual zips that other programs can read are refused too, such as one with bytes after its end, or some zip64 ones holding another zip uncompressed near their end.
2. The copy is checked: schema version, the [schema allow-list](security.md#profiles), `integrity_check`, then the counts shown.
3. On confirmation it is opened (which migrates it), gets a `profile.json`, a free name (`Work (2)`) and a fresh id, and is listed with agent reading and writing **off**. It is not opened or made the default.

The window holds only a token for the checked copy. Cancel, a failure, a new preview and exit remove the copy, and stop one still being made: the copy and the unzipping look at a flag between pieces (a database check already running finishes first). A sweep at start and before a preview removes what a crash or a quit left; there is none at exit, so quitting never waits for it.

## Profiles screen

Opened from the Profiles section of Settings ("Manage profiles"), which also switches the open profile with a list, and shown on its own when no profile is open. One card per profile: name with rename beside it, counts of topics, notes, cards and questions, the day it was last studied (an answer or a finished exam), its folder, a star for the default, **Back up…**, **Remove from list**, and switch. **New profile**, **Open a profile folder…**, **Import from GitHub** and **Restore a backup…** are at the end. Creating a profile opens it. A compact profile switcher also sits under the app name in the sidebar.

The figures come from `profile_stats`, which opens every listed database **read-only**: it never creates, migrates or writes one. A missing, unreadable or other-schema file shows no figures. SQLite may leave `-wal` and `-shm` files beside a database read this way.

## Switching

- Every data command names the profile it was made for. `core` (`profiles::Session`) refuses it if another profile is open, so a late answer, exam or save cannot reach the wrong database.
- The interface asks before discarding unsaved note changes, then removes the whole workspace and builds a new one. An [exam](exam-mode.md) in progress asks first too. A drill in progress is dropped, as when changing view.
- Commands: `profiles`, `create_profile` (name and an optional folder), `rename_profile`, `switch_profile`, `profile_stats`, `add_profile_folder`, `set_default_profile`, `forget_profile`, `pick_folder`, `old_data_folder`, `backup_profile`, `backup_cancel`, `restore_preview`, `restore_profile`, `restore_cancel`. The data commands take a `profile` argument.
- The start-up warning (a migration notice, or why the last profile could not be opened) is joined with newlines and written in the active language by `warningText` in `errors.ts`.
- Messages are English sentences from `core` that the interface matches in `errors.ts` and shows in the active language.
- `old_data_folder` shows, once, the folder an earlier build had been set to use (its `location.json`, then renamed `.seen`); it is no longer read.

## Known limits

- Moving a profile holds the session lock for the whole copy (no progress display, no cancel; on the roadmap), and the start-up migration runs before the window opens.
- Two copies of the app moving different profiles at the same moment can nest their folders; the database enforces only exact uniqueness. Low chance, no data is lost.

## Planned

- Planned: deleting a profile, and what protects against doing it by mistake (on the roadmap).
- Planned: recording which app version last saved a profile (on the roadmap), and backups on a schedule. The backup format is not settled until the data format is, before the first release.
- Which profile the [MCP server](mcp.md) uses is its `--profile-id`, or the default profile. It cannot know which one the app has open, so every result names the profile.
