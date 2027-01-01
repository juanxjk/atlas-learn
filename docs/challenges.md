# Coding challenges

The user writes one function in Lua or JavaScript; the app calls it with each test's arguments and compares what it returns.

## Content

A `challenge` item in [import format](import-format.md) version 1: title, Markdown prompt, difficulty, function name, starter code per language and tests. Tests are JSON values, never code. Agents are given `prompts/challenge.txt`, built by the Coding challenges category of the Import screen (with language, topic and difficulty options) and copied from there. The app calls no AI service.

31 original challenges ship with the app. No database gets them by itself: seeding (`seed_if_empty`, which fills only the default profile) skips challenge items, and a seed file that holds nothing else, so there is no `Programming > Challenges` topic until one is added. Databases made before this keep the ones they were seeded with. Reference solutions exist only in `crates/runner/tests/seed_challenges.rs`.

Challenges are never drilled or examined and never get a schedule.

## Adding examples

**Add example coding challenges** on the Coding challenges page opens a dialog (`ChallengePicker.svelte`) that lists the shipped challenges by the topic they go to, with difficulty and tags. Nothing is ticked at the start; there is a box for all and one for each topic. A challenge whose `key` any item already has, in any topic and of any kind, is shown as **In your library** and cannot be chosen.

- `Db::example_challenges` sends key, title, difficulty, tags, topic and whether the key is taken. No prompt, starter code or test leaves the core here.
- `Db::add_example_challenges` takes keys only. The content always comes from the app's own seed files, because the source `seed` marks it as shipped (below). More keys than there are shipped challenges, or one that is not exactly a shipped challenge's key, rejects the whole request before anything is written. Repeats count once and a taken key is skipped, so nothing is overwritten.
- Each goes to the topic in its seed file. If that topic was renamed or moved, the path is created again.
- Each seed file is one transaction: a failure part way keeps the topics already added, and asking again completes the rest without copies.

## New challenges from an AI agent

**New coding challenges from AI** on the Coding challenges page opens the Import screen with the Coding challenges category chosen (that choice is not remembered unless the user picks a category). The reply is pasted and checked like any import. An agent connected through [MCP](mcp.md) can also add them; the list reads again when it does.

## Values

| JSON | Lua | JavaScript | Comparison |
| --- | --- | --- | --- |
| `null` | `nil` | `null` | Returning nothing or `undefined` counts as `null` |
| array | table with keys 1..n | Array | Order matters, except the outermost list with `"compare": "any_order"` |
| object | table with text keys | plain object | Key order never matters |
| empty array or object | `{}` | `[]` or `{}` | Lua's `{}` matches both |
| integer | integer | number | Exact; `2.0` equals `2` |
| decimal | float | number | Within 1e-9 × max(1, expected) |
| string, boolean | same | same | Exact, no conversion |

`null` may only be a whole argument or expected value. Positions in challenge data count from 0 in both languages. Only the first value a Lua function returns counts. NaN, infinity, functions, mixed or gapped tables, promises, class instances, `Map`, `Set`, BigInt and typed arrays are errors.

## Judging

- The child process of the [code runner](code-runner.md) receives the source, the function name and the arguments only. Expected values stay in the app, which does the comparison. Printing or replacing built-ins cannot mark a test as passed.
- Each test gets a fresh interpreter, so no state carries over.
- The child writes one JSON line per event to its standard output, which scripts cannot reach.
- Time is measured in the child around the function call only. Process start, interpreter setup, loading the source, building arguments and reading the result are not counted. The total is the sum. Very small times are noisy.
- Limits: 2 s per test and 10 s per run (the child is killed), 64 MB per interpreter, 256 MB per process (Unix), 100 KB of source and of printed text per run, and 20,000 bytes, 10,000 values or 16 levels for a returned value. After a time limit or crash the remaining tests are not run.
- Run examples tries the visible tests and records nothing. Submit tries all and records the attempt.
- Hidden tests report only pass or fail, time and a generic error: no message or printed text written by the solution, which could quote the input. Hidden means not shown: the tests are the user's own data.
- A function name that is already a built-in of the interpreter is refused before the source loads, so a built-in is never judged in place of a solution. The import format keeps the same list, checked by a runner test.
- Browsing a topic sends a challenge's title, prompt, difficulty, function name, whether the order of the result matters, its visible tests (the examples) and the number of hidden ones. Hidden arguments and expected values are not sent; the list and the challenge page get both from the same function (`split_tests`). A long value scrolls in its own box.

## Imported code

The challenge page uses the same workbench, run session and consent gate (`ConsentGate.svelte`) as the scratchpad and code items; a challenge's tick and the unsaved solution are kept per profile, revision, language and the starter code (the whole text, not a hash an agent could collide). The code matters because a revision number can come back with other code (undoing an [agent import](mcp.md#access-and-undo) frees it). A starter with invisible or text-direction characters gets one more warning.

When a challenge is replaced (a new revision or other starter code), an edited solution kept for the earlier one is not applied to it and not dropped: the page offers it (**Use my earlier code**, or discard it after a second click), also when its language is no longer offered (`earlierDraft`, `useEarlier` in `drafts.svelte.ts`). Taking it keeps an edited solution already there to be taken back, and clears the tick. A solution is never filed under another language: when the taken one is of a language no longer offered, the displaced one is kept under its own language, and a taken one keeps its language until typed in (`drafts.origin`). A solution begun from code that did not ship with the app needs a tick wherever it is used, also on a shipped challenge (`drafts.foreign`).

Nothing runs on import, preview or opening a challenge. **There is no operating-system sandbox**: code runs with the limits above and nothing stronger. For that reason a challenge that did not ship with the app shows a warning, and Run and Submit stay disabled until the user ticks that they read the code. The warning is part of the interface, not a boundary.

"Shipped" means the current revision came from an import batch with the source `seed`, which only the app's code sets. A shipped challenge replaced by an import, or whose key a topic merge renamed, counts as not shipped.

## Storage

No schema change. See [data model](data-model.md#coding-challenges).

An older build that opens a database holding challenges cannot read those items: Browse and Drill of their topics fail. Nothing is lost.

## Planned

Planned: saving solutions (this needs a new table). Not planned yet: Python, custom checkers, in-app challenge editing and an attempt history screen.

## Deleting a challenge

A challenge in the [Trash](data-model.md#trash) cannot be opened, run or submitted. Restoring it brings back its solved mark; deleting it permanently also drops the unsaved solution the screen kept. A restore that has to rename its key is a new revision, so the solved mark is gone and the unsaved solution is offered as an earlier one.
