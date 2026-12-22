# Coding challenges

The user writes one function in Lua or JavaScript; the app calls it with each test's arguments and compares what it returns.

## Content

A `challenge` item in [import format](import-format.md) version 1: title, Markdown prompt, difficulty, function name, starter code per language and tests. Tests are JSON values, never code. Agents are given `prompts/challenge.txt`, built by the Challenges category of the Import screen (with language, topic and difficulty options) and copied from there. The app calls no AI service.

31 original challenges ship with the app, under Programming > Challenges. A new database gets them with the other seeds. An existing one gets them only through "Add example challenges", which adds those whose `key` no item has yet: pressing it again, or after moving or renaming them, adds nothing, and nothing is overwritten. Reference solutions exist only in `crates/runner/tests/seed_challenges.rs`.

Challenges are never drilled or examined and never get a schedule.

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

The challenge page uses the same workbench, run session and consent gate (`ConsentGate.svelte`) as the scratchpad and code items; a challenge's tick is kept per profile, revision and language.

Nothing runs on import, preview or opening a challenge. **There is no operating-system sandbox**: code runs with the limits above and nothing stronger. For that reason a challenge that did not ship with the app shows a warning, and Run and Submit stay disabled until the user ticks that they read the code. The warning is part of the interface, not a boundary.

"Shipped" means the current revision came from an import batch with the source `seed`, which only the app's code sets. A shipped challenge replaced by an import, or whose key a topic merge renamed, counts as not shipped.

## Storage

No schema change. See [data model](data-model.md#coding-challenges).

An older build that opens a database holding challenges cannot read those items: Browse and Drill of their topics fail. Nothing is lost.

## Planned

Planned: saving solutions (this needs a new table). Not planned yet: Python, custom checkers, in-app challenge editing and an attempt history screen.
