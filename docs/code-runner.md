# Code runner

- Lua 5.4 (`mlua`, built in) and JavaScript (QuickJS through `rquickjs`).
- Runs only when the user presses Run or Submit (or Mod-Enter), in a child process of the app with an empty environment. The Scratchpad, challenges and [code items](code-files.md#running) share one editor and one run session, so they follow the same rules. A Lua or JavaScript block of a note in Browse runs on its own Run button, with one run session for the page and the scratchpad's limits ([code blocks in notes](editor.md#code-blocks-in-notes)).
- Scratchpad limits: 5 seconds, 64 MB of interpreter memory (on Unix the child process is also stopped above 256 MB), 100 KB of source and of output.
- A JavaScript script waits for its promises. A promise that fails with nothing to catch it makes the run an error, as does memory running out between the steps of an `async` function, which rejects nothing (the engine only leaves its error pending, so it is looked for after every job). A run that ran out of memory is an error even when a `.catch` handled the failed promise and the script went on (`try` usually cannot catch that error): the limit is kept by the app's own allocator (`Capped` in `js.rs`), which remembers that it refused. It counts whole blocks the engine takes, so a run has a little less room than a challenge, which keeps the engine's own limit; and a refusal the engine would shrug off, when growing an internal table right at the limit, is reported too. Not caught: a promise that never settles. A challenge does not run pending promises: it reads what the function returns.
- Lua has no `io`, `os`, `package`, `debug`, `load`, `loadfile`, `dofile`, `require`, `collectgarbage`, `warn`, `string.dump` or bytecode. JavaScript has no modules, `std`, `os`, file or network functions.
- Output is shown as plain text. Scratchpad text is not saved; closing the window asks before losing an edited one (see [editor](editor.md)).

Not an operating-system sandbox: a flaw in an interpreter or binding could escape these limits.

The same child process checks [coding challenges](challenges.md), with limits of its own.

## Planned

Planned: an operating-system sandbox, a separate runner program, and Python.
