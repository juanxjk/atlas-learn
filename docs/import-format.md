# Import format

This format is Atlas Learn's public contract. Everything uploaded must follow it, whether an AI agent produced it or you wrote it yourself. The `version` field lets the format change without breaking older files.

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
- Test values: `null` only as a whole value, numbers within ±(2^53 − 1), at most 6 arrays or objects deep, and 4,000 bytes per test: the compact UTF-8 JSON of each argument and the expected value, added up. Strings and object keys are converted to NFC and may not contain control characters other than line breaks and tabs, but strings may be empty.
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

For agents without MCP support. The Import screen builds the instructions to paste into the agent's chat; the user then imports its reply. The text is not copied here, so it cannot go stale: it lives in `prompts/` (`agent/head.txt`, `common.txt`, `note.txt`, `card.txt`, `multiple_choice.txt`, and `challenge.txt`, `code.txt`) and `crates/core/src/prompt.rs` puts it together.

### Scopes

| Scope | Text |
| --- | --- |
| `all` | Notes, cards and multiple-choice questions. Byte for byte the prompt the app showed before scopes existed; `crates/core/tests/golden/agent-all.txt` pins it |
| `notes`, `cards`, `multiple_choice` | The same text with only that type, so it names no other type (a notes-only prompt has no "card or question") |
| `challenges` | `challenge.txt` as it was |
| `code` | `agent/code.txt`: the `code` item with its limits and file-name rules. Its own scope, not part of `all`, so the `all` text stays pinned. A test checks that it states every limit in `format.rs` |

### Options

The `import_prompt` command takes `scope` and `material` and, optionally, `language`, `topic`, `quantity`, `difficulty` and `starters`. They are added after the fragments as a `Task for this reply:` block, one line per option. The language line is always there: with no language it asks for the language of the material.

| Option | Rule |
| --- | --- |
| `material` | Required: the text, notes or subject the AI turns into content. NFC, line breaks turned into `\n`, trimmed, 1 to 20,000 characters, no control characters except line feed and tab, none of the characters that hide text (tag characters, direction overrides). Written last, in a fenced block with one more backtick than the longest run inside it, so it cannot close its own fence. Never remembered between visits |
| `kind` | `text` (default) or `subject`. A text keeps the rule "use only facts from the material". A subject, such as a single word like "biology", replaces that rule with "use only facts you are sure are correct" and adds a task line asking for the AI's own knowledge; without this a bare subject made the AI return no items. The interface guesses it (a single line of up to 120 characters is a subject) until the user chooses |
| `language` | `{ "preset": "en" \| "pt-BR" \| "es" }` (named in English in the prompt) or `{ "other": text }`: NFC, trimmed, at most 40 characters (counted as characters, not bytes), no control, format, line or paragraph separator character. Written as a JSON string. The line tells the AI to keep field names, item types, keys and code identifiers in English |
| `topic` | 1 to 16 names; each passes the topic-name rule and the same one-line rule; written as a JSON array. The Import button of an open topic preselects it |
| `quantity` | 1 to 500, written as "up to N" so it does not clash with "leave the item out" |
| `difficulty` | `easy`, `medium`, `hard`: sets `"difficulty"` for challenges, a level hint for other content |
| `starters` | `lua` or `javascript`, only with `challenges` (the interface sends nothing in other scopes); no value means both |

A refused option returns the error code `prompt_option` naming the field. The interface shows the last choices again (stored on the device, never the topic). The prompt text stays in English; see [i18n](i18n.md).

Free text goes into a prompt the user copies into their own AI, so it must stay on one line and cannot add structure. The list of invisible characters is written by hand from Unicode 14; invisible fillers that are not format characters are accepted because they cannot end a line.

## Reading a pasted reply

Chat apps wrap the reply in a code block or add words around it, and copying rendered chat text can add stray characters. Two things in `dev` deal with that.

**The prompt asks for a code block.** `prompt::build` (the Import screen) ends its "Task for this reply" list with: put the JSON object in one code block marked `json`, and write nothing outside the block. A code block gives the chat app's Copy button clean text. The sentence is only in `build`: `prompt::text` (shared fragments, what MCP `get_format` returns) still asks for a bare JSON object, and `golden/agent-all.txt` is unchanged.

**`format::extract` finds the JSON.** Only the in-app paste import calls it (`import_content`); `db.import` and `format::parse` stay strict for every other path (file contents already JSON, MCP, seeds, notes, runner). It returns a slice of the paste, and `parse` then validates it like any import.

- The whole paste is refused over `MAX_PAYLOAD_BYTES` (5 MB) before any scan. A leading BOM is dropped.
- Candidates, in this order: the whole text if it starts with `{`; fenced blocks (backticks or tildes, at least three, at the start of a line, closed by the same mark at least as long; unclosed runs to the end; `json`-tagged first); top-level `{"..."}` spans found in one pass that respects strings and escapes, at most 16.
- A span counts only if its `{` is followed by a quote (so `{topic}` is not one) and it is not followed by more JSON (`,`, `]`, `}`, `"`), so braces closed too early are refused, not imported in part.
- A candidate must be valid JSON syntax with a `"version"` key. The whole text or a fenced block that is valid without `"version"` is also returned, so `parse` names the missing field. Two candidates with `"version"` are refused (`Invalid`, "more than one import"). Shape errors always come from `parse` and stay `Invalid`.
- Only keys are read while choosing (`IgnoredAny`), so a huge array is not built twice in memory.
- Known limit: a brace or quote left open in the words around the JSON can swallow it.

**Error.** When no candidate is valid JSON, `Error::NotJson { line, column, copied_from_chat }` is returned. Position is counted in characters over the whole paste, pointing into the whole text, else the first `json` block, else the first span, else the first block. Codes `not_json` and `not_json_chat` (translated, with `{line}` and `{column}`). `copied_from_chat` is true when that candidate holds `&#x20;`, a backslash right before a line end, or an invalid-escape error with `\*`, `\_`, `\[`, `\]` or `\#` in it. The message never repeats pasted text.

There is no automatic repair of those characters: a `\` can be real content (LaTeX, regex), and repairing it would change the learner's material silently.
