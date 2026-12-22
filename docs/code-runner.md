# Code runner

- Lua 5.4 (`mlua`, built in) and JavaScript (QuickJS through `rquickjs`).
- Runs only when the user presses Run or Submit (or Mod-Enter), in a child process of the app with an empty environment. The Scratchpad, challenges and [code items](code-files.md#running) share one editor and one run session, so they follow the same rules. A Lua or JavaScript block of a note in Browse runs on its own Run button, with one run session for the page and the scratchpad's limits ([code blocks in notes](editor.md#code-blocks-in-notes)).
- Scratchpad limits: 5 seconds, 64 MB of interpreter memory (on Unix the child process is also stopped above 256 MB), 100 KB of source and of output.
- Lua has no `io`, `os`, `package`, `debug`, `load`, `loadfile`, `dofile`, `require`, `collectgarbage`, `warn`, `string.dump` or bytecode. JavaScript has no modules, `std`, `os`, file or network functions.
- Output is shown as plain text. Scratchpad text is not saved; closing the window asks before losing an edited one (see [editor](editor.md)).

Not an operating-system sandbox: a flaw in an interpreter or binding could escape these limits.

The same child process checks [coding challenges](challenges.md), with limits of its own.

## Planned

Planned: an operating-system sandbox, a separate runner program, and Python.
