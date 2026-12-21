# Keyboard shortcuts

| Where | Keys | Action |
| --- | --- | --- |
| Card, hidden | Space, Enter | Show answer |
| Card, shown | 1, 2 | Again, Good |
| Card, or question not yet answered | S | Skip: the item goes to the end of the session, with no review recorded. Off when it is the last item left |
| Question | 1 to 6 | Pick the option at that position |
| Question, picked | Enter, G | Answer, I guessed |
| Question, answered | Enter | Next |
| Anywhere, fields included | Cmd+K (macOS), Ctrl+K (others) | Open or close the command picker |
| Command picker | Up, Down, Home, End, Enter, Esc | Move, run the highlighted command, close |
| Note editor | Cmd+S (macOS), Ctrl+S (others) | Save |
| Note editor, note with a video | Alt+T (Option+T on macOS) | Insert the current video time, or ask for the player when none is loaded |
| Note editor, not in a field | Esc | Cancel, asking first if there are changes |

A drill key records a review, so doubtful presses do nothing: in a field or editor, with a dialog or menu open, on key repeat, during text composition, with any modifier (Shift included) or while an answer is being saved. Space and Enter leave a focused button to act by itself. Save is the only key that works while typing, and only in the note editor's own fields.

The mapping is in `apps/desktop/src/lib/shortcuts.ts`. A new dialog or menu must be a `<dialog>`, have `role="dialog"`, `"alertdialog"` or `"menu"`, or use the `.menu` class, or keys will act behind it.

The command picker (`CommandPicker.svelte`, filtering in `commandPicker.ts`) lists the screens (Study tools, and Challenges, Highlights and the Scratchpad directly), the theme and language settings, the actions of the open topic, creating a topic and every topic. Typing narrows the list: every word must match, as a run of letters or spread out, ignoring case and accents. It does not open over another dialog or menu, and it is a `<dialog>`, so drill keys stay off behind it. Running a command asks first when there are unsaved changes, like the sidebar does.

Limits: digits are read from the typed character, so layouts that need Shift for digits use the number pad or the buttons. Exams have no shortcuts. Keys cannot be changed.

Inside a text editor (notes, scripts, code files), CodeMirror's keys apply: Tab indent, Mod-F search, Mod-Enter runs a script or the open code file (only when Run is allowed), Mod-plus, Mod-equals, Mod-minus and Mod-0 change the code font size. In a code item, Ctrl-PageUp and Ctrl-PageDown switch file, F2 renames the focused file tab and Delete on it asks to close it. Esc then Tab leaves the editor, so Esc inside it never cancels.
