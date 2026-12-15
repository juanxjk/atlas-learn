# Keyboard shortcuts

| Where | Keys | Action |
| --- | --- | --- |
| Card, hidden | Space, Enter | Show answer |
| Card, shown | 1, 2 | Again, Good |
| Card, or question not yet answered | S | Skip: the item goes to the end of the session, with no review recorded. Off when it is the last item left |
| Question | 1 to 6 | Pick the option at that position |
| Question, picked | Enter, G | Answer, I guessed |
| Question, answered | Enter | Next |
| Note editor | Cmd+S (macOS), Ctrl+S (others) | Save |
| Note editor, not in a field | Esc | Cancel, asking first if there are changes |

A drill key records a review, so doubtful presses do nothing: in a field or editor, with a dialog or menu open, on key repeat, during text composition, with any modifier (Shift included) or while an answer is being saved. Space and Enter leave a focused button to act by itself. Save is the only key that works while typing, and only in the note editor's own fields.

The mapping is in `apps/desktop/src/lib/shortcuts.ts`. A new dialog or menu must be a `<dialog>`, have `role="dialog"`, `"alertdialog"` or `"menu"`, or use the `.menu` class, or keys will act behind it.

Limits: digits are read from the typed character, so layouts that need Shift for digits use the number pad or the buttons. Exams have no shortcuts. Keys cannot be changed.

Inside a text editor (notes, scripts), CodeMirror's keys apply: Tab indent, Mod-F search, Mod-Enter runs a script. Esc then Tab leaves the editor, so Esc inside it never cancels.
