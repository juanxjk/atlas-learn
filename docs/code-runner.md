# Code runner

- Lua 5.4 (`mlua`, built in) and JavaScript (QuickJS through `rquickjs`).
- Runs only when the user presses Run or Submit, in a child process of the app with an empty environment.
- Scratchpad limits: 5 seconds, 64 MB of interpreter memory, 100 KB of source and of output.
- Lua has no `io`, `os`, `package`, `debug`, `load`, `loadfile`, `dofile`, `require`, `string.dump` or bytecode. JavaScript has no modules, `std`, `os`, file or network functions.
- Output is shown as plain text. Scratchpad text is not saved.

Not an operating-system sandbox: a flaw in an interpreter or binding could escape these limits. The memory limit covers the interpreter, not the whole process.

The same child process checks [coding challenges](challenges.md), with limits of its own.

## Planned

Planned: an operating-system sandbox, a separate runner program, and Python.
