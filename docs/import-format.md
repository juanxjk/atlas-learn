# Import format

This format is Atlas Learn's public contract. Everything uploaded must follow it, whether an AI agent produced it or you wrote it yourself. The `version` field (only `1` exists) is there so the format can change without breaking older files. A `version` higher than the app knows is refused before anything else in the file is read, with a message to update the app (or to ask the AI for version 1). Version 1 is frozen at the first release: the next addition to the format is version 2, and the app reads both (see [released layouts](data-model.md#released-layouts)).

```json
{
  "version": 1,
  "topic": ["Programming", "Rust", "Ownership"],
  "items": [
    {
      "type": "note",
      "title": "Borrowing",
      "body": "A reference borrows a value without taking ownership.",
      "tags": ["borrowing"]
    },
    {
      "type": "card",
      "key": "mutable-reference-limit",
      "front": "How many mutable references to a value can be live at once?",
      "back": "One."
    },
    {
      "type": "multiple_choice",
      "prompt": "What happens to a `String` after it is moved?",
      "options": [
        { "text": "The original binding can no longer be used", "correct": true },
        { "text": "It is deep-copied", "correct": false, "explanation": "Deep copies need an explicit `clone()`." },
        { "text": "Both bindings share it", "correct": false, "explanation": "A `String` has a single owner." }
      ]
    }
  ]
}
```

## Validation rules

- `version` and `topic` are required, and `items` must not be empty.
- `topic` is a [topic path](topics.md): a non-empty list of non-empty names. All items in a payload go to that topic.
- A path that does not exist is rejected unless the import allows creating topics.
- `type` is one of `note`, `card`, `multiple_choice`, `challenge`, `code`, `drawing`.
- `title`, `body`, `front`, `back`, `prompt` and option `text` are non-empty strings.
- A multiple-choice question has 2 to 6 options and exactly one with `"correct": true`.
- Every wrong option has a non-empty `explanation`.
- `tags` and `key` are optional. Unknown fields are rejected.
- `key` identifies an item within its topic. It must not repeat in a payload. See [re-import](data-model.md#identity-and-re-import).
- `explanation` is optional on the correct option.
- An import is all-or-nothing: one invalid item rejects the whole payload.
- Updating an existing `key` needs the import option `update_existing`, which is off by default.
- Limits: 20,000 characters per text, 500 items and 5,000,000 bytes per file, 16 topic levels. The size is checked before parsing.

## Challenges

Added to version 1: files without challenges are unaffected, and an older app refuses a file that has one.

```json
{
  "type": "challenge",
  "key": "sum-of-list",
  "tags": ["arrays"],
  "title": "Sum of a list",
  "difficulty": "easy",
  "prompt": "Return the sum of all numbers in `numbers`.",
  "function": "sum_list",
  "starter": {
    "lua": "function sum_list(numbers)\nend\n",
    "javascript": "function sum_list(numbers) {}\n"
  },
  "compare": "exact",
  "tests": [
    { "args": [[1, 2, 3]], "expected": 6 },
    { "args": [[]], "expected": 0, "hidden": true }
  ]
}
```

- `title` has 120 characters at most; `difficulty` is `easy`, `medium` or `hard`.
- `function` has letters, digits and `_`, starts with a letter, has 40 characters at most and is neither a reserved word nor a built-in name of Lua or JavaScript.
- `starter` has `lua`, `javascript` or both, 5,000 characters each, each naming the function.
- `compare` is optional: `exact` (default) or `any_order`.
- 1 to 50 `tests`, at least one not hidden. `args` has 1 to 6 values, the same number in every test; `expected` is required.
- Test values: `null` only as a whole value, numbers within ±(2^53 − 1), at most 6 arrays or objects deep, and 4,000 bytes per test: the compact UTF-8 JSON of each argument and the expected value, added up. Strings and object keys are converted to NFC and may not contain control characters other than line breaks and tabs, but strings may be empty. No object key may start with `$serde_json::private::`, a name the JSON library keeps for itself.
- A rejected upload lists at most 100 problems, then how many more there are. A test with more than 6 arguments ends the checks of that challenge's tests.

What the values mean in each language is in [coding challenges](challenges.md#values). Agents use `prompts/challenge.txt`.

## Code

Added to version 1 on the same terms as challenges.

```json
{ "type": "code", "key": "stack", "title": "A stack", "description": "Push and pop.",
  "files": [ { "name": "stack.lua", "content": "local Stack = {}\nreturn Stack\n" } ] }
```

The rules and limits are in [saved code](code-files.md#rules). Agents use the fragments in `prompts/agent/`.

## Drawing

Added to version 1 on the same terms as challenges. It has `title` (120 characters at most) and `scene`, Excalidraw scene text with its own limits. Agents are not told about it. See [drawings](drawings.md).

## Text and formulas

`body`, `front`, `back`, `prompt`, option `text` and `explanation` are Markdown and may contain LaTeX formulas, such as `$\\frac{dy}{dx}$` (backslashes are doubled in JSON). KaTeX renders them locally. Titles, topic names and tags are plain text. Images are not supported.

## Prompts for your AI agent

For agents without MCP support. The Import screen builds the instructions to paste into the agent's chat; the user then imports its reply. The text is not copied here, so it cannot go stale: it lives in `prompts/` (`agent/head.txt`, `common.txt`, `note.txt`, `card.txt`, `multiple_choice.txt`, and `challenge.txt`, `code.txt`) and `crates/core/src/content/prompt.rs` puts it together.

### Scopes

| Scope | Text |
| --- | --- |
| `all` | Notes, cards and multiple-choice questions. `crates/core/tests/golden/agent-all.txt` pins its text |
| `notes`, `cards`, `multiple_choice` | The same text with only that type, so it names no other type (a notes-only prompt has no "card or question") |
| `challenges` | `challenge.txt` |
| `code` | `agent/code.txt`: the `code` item with its limits and file-name rules. Its own scope, not part of `all`, so the `all` text stays pinned. A test checks that it states every limit in `format.rs` |

### Options

The `import_prompt` command takes `scope` and `material` and, optionally, `kind`, `language`, `topic`, `quantity`, `difficulty` and `starters`. They are added after the fragments as a `Task for this reply:` block, one line per option. The language line is always there: with no language it asks for the language of the material.

| Option | Rule |
| --- | --- |
| `material` | Required: the text, notes or subject the AI turns into content. NFC, line breaks turned into `\n`, trimmed, 1 to 20,000 characters, no control characters except line feed and tab, none of the characters that hide text (tag characters, direction overrides). Written last, in a fenced block with one more backtick than the longest run inside it, so it cannot close its own fence. Never remembered between visits |
| `kind` | `text` (default) or `subject`. A text keeps the rule "use only facts from the material". A subject, such as a single word like "biology", replaces that rule with "use only facts you are sure are correct" and adds a task line asking for the AI's own knowledge;. The interface guesses it (a single line of up to 120 characters is a subject) until the user chooses |
| `language` | `{ "preset": "en" \| "pt-BR" \| "es" }` (named in English in the prompt) or `{ "other": text }`: NFC, trimmed, at most 40 characters (counted as characters, not bytes), no control, format, line or paragraph separator character. Written as a JSON string. The line tells the AI to keep field names, item types, keys and code identifiers in English |
| `topic` | 1 to 16 names; each passes the topic-name rule and the same one-line rule; written as a JSON array. The Import button of an open topic preselects it |
| `quantity` | 1 to 500, written as "up to N" so it does not clash with "leave the item out" |
| `difficulty` | `easy`, `medium`, `hard`: sets `"difficulty"` for challenges, a level hint for other content |
| `starters` | `lua` or `javascript`, only with `challenges` (the interface sends nothing in other scopes); no value means both |

A refused option returns the error code `prompt_option` naming the field. The interface shows the last choices again (stored on the device, never the topic). The prompt text stays in English; see [i18n](i18n.md).

Free text goes into a prompt the user copies into their own AI, so it must stay on one line and cannot add structure. The list of invisible characters is written by hand; invisible fillers that are not format characters are accepted because they cannot end a line.

## Reading a pasted reply

`format::extract` finds the import object in a pasted reply, so code fences and words around it are fine. Candidates are tried in this order: the whole text when it starts with `{`; fenced code blocks (backticks or tildes, `json`-tagged first, an unclosed fence runs to the end); then up to 16 top-level `{"…}` spans, found by a scan that knows strings and escapes. Only a candidate that has a `"version"` key counts, and two of them are refused as more than one import. A paste with no object gives `not_json` with the line and column (in characters); `not_json_chat` is the same error when the text shows signs of a chat copy (`&#x20;`, a backslash before a line break, or `\*`, `\_`, `\[`, `\]`, `\#`), and the interface then points to the code block's Copy button. Nothing is repaired automatically.

## Checking before importing

The Import screen saves nothing until the person has seen what would happen. `import_check` (`Db::check_text`) extracts and parses the paste, runs the real import inside a transaction that is rolled back, and returns:

- the destination path with its stored spelling, which levels are new, and up to 5 similar existing topics when one is;
- counts by type, how many items are added, replaced or unchanged, and how many added ones repeat content (items without a `key` are added again every time);
- the first 20 items that would be replaced (stored and new title, and whether it was edited in the app since it was last imported; a key renamed by a topic merge or a restore from the Trash is not an edit), and [what replacing deletes](data-model.md#identity-and-re-import);
- keys that belong to an item of another type, which block the import, and how many items hold code;
- a **seal**, a fingerprint of the content, of what each item would do, of the replaced items' stored content and highlight rows, and of the counts of what is lost.

`import_content` takes the same text and the seal, and commits only if the outcome is still the sealed one; otherwise it fails with `changed_since_check` and the screen checks again. The seal is required: the app has no way to import a paste without a check. Replacing needs a tick in the panel (`update_existing`), and new topics are created because the panel showed them (`create_topics`). The panel belongs to the exact text checked: any edit discards it.

Leaving the screen with text in the box asks first. While the import itself is running it asks even with an empty box, and says so instead: leaving does not stop it, the result is not shown and the box is not kept (`unsaved.importing`). Closing the window then says the import may or may not finish.

### Fix request

A refusal that another reply could fix (broken JSON, validation problems, keys of another type) comes with a message to copy back to the AI, built by `prompt::fix_request` from `prompts/agent/fix.txt`: at most 20 problems, each one line of at most 200 characters with invisible and direction characters removed, inside a fence longer than any run of backticks in them. There is none for a chat copy, two imports in one paste, a wrong number of items or a paste over the size limit.

## Studies shared in a GitHub repository

A public GitHub repository can hold a **study**: content files in the import format plus a manifest. The Profiles screen's **Import from GitHub** downloads it and makes a new profile (see [Security](security.md#importing-a-study-from-github) for what protects the user). The repository layout is not a new import format: every content file is an ordinary payload, checked by the rules above.

```text
<repository>/
  atlas-learn.json       the manifest (required, at the top)
  content/               the content files; only *.json are read
    001-calculus.json
    physics/units.json
  README.md              anything else is ignored
```

GitHub's zip wraps everything in one folder (`<repo>-<ref>/`). That single first folder is stripped, never guessed from the name (a branch may contain `/`); a zip with more than one root is refused. Only the manifest and the content files are checked and read; other files in the repository are ignored.

```json
{
  "version": 1,
  "name": "Calculus basics",
  "description": "Limits, derivatives and integrals for a first course.",
  "language": "en",
  "content": "content"
}
```

| Field | Rule |
| --- | --- |
| `version` | Must be 1. A higher number is refused as made by a newer version of the app. A field not in this table is refused by name, saying the study may need a newer version |
| `name` | Required. The profile name: one line, 40 characters at most, no control or format characters. A taken name (ignoring case) gets ` (2)`, ` (3)`... |
| `description` | Optional, 500 characters at most, plain text with line breaks, shown in the summary |
| `language` | Optional, letters, digits and `-`, 20 characters at most, shown only |
| `content` | Optional folder of the content files, default `content`: relative, not `.`, no `..`, no leading `/`, no empty part, no backslash, 100 characters at most |
| Anything else | Refused (`deny_unknown_fields`) |

Content files are every `*.json` below the content folder, up to 4 folders deep, read in byte order of their paths. Limits: 200 files (`MAX_STUDY_FILES`), 5 MB a file (`MAX_PAYLOAD_BYTES`), 50 MB in all, 2,000 entries in the zip, 20 MB for the download. A repository over a limit is refused as a whole, naming the limit. Topics that appear in several files are merged like any import (`create_topics: true`, `update_existing: false`), so a key used twice in one topic with different content is refused with the usual message and the same content counts as unchanged.

**Flow.** `github_preview` (link) parses the link, downloads, reads the study, validates every file and does a trial import in memory; it returns the repository (`owner/repo`, rebuilt from the checked link), the manifest fields, counts (items, notes, cards, questions, challenges, code files, drawings), up to 50 topic paths and a token. The study stays in Rust. `github_import` takes only that token, so the window can import only what it was shown; it makes the profile with `Profiles::create_filled` and does not switch to it. `github_cancel`, a new preview and a finished import drop the held study. The source stored with every item is the fixed text `github`.

**Errors** are fixed codes translated in the interface: `link_*` (empty, not github, owner, repo, ref, extra), `download_*` (offline, timeout, insecure, too large, not found, rate limited, unavailable), `archive_*` (not zip, too many entries, unsafe entry, encrypted, unsupported, collision, more than one root, no manifest, manifest field, unknown manifest field, newer version, empty, too many files, file too big, too big, not text), `preview_gone`, and the usual import errors with the path of the file in each problem line.

**Export.** `export_study` (profile, dialog title) opens the system folder picker itself, so the window never sends a path, and returns nothing if it is cancelled. `Db::export_payloads` reads the profile's own content as import payloads: items whose first revision came from the app's seeds or from a GitHub study are left out, as is all learning history. Items are grouped by topic path in byte order, one file per topic path, split by item count (`MAX_ITEMS`) and by size (4 MB a file, counted as written, pretty-printed, plus a fixed overhead per file); topics with no items are omitted. `atlas_github::write_study` checks the file count (200) and the total (50 MB) before it writes anything, then makes a new folder `atlas-learn-<slug>` in the chosen folder with `create_dir` (it refuses if that exists, and never overwrites), and writes `atlas-learn.json` and `content/NNN-<slug>.json` with `create_new`. Slugs use only `a-z0-9-`. If a write fails, it removes the folder it made. Error codes: `export_empty`, `export_too_many_files`, `export_too_big`, `export_exists`, `export_folder`. The result (`folder`, `files`, `items`) is shown to the user, who publishes the folder by hand: the app sends nothing.
