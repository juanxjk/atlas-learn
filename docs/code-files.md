# Saved code

A `code` item (`kind = 'code'`) keeps several source files in a [topic](topics.md), to read and edit. It is keyed, revised, moved and merged like other items, with no schema change. It is never drilled, examined or run.

## Rules

- Title (120 characters), optional Markdown description (20,000), tags and 1 to 20 files of `name` and `content`.
- A name is a label, never a path, and nothing is written to disk under it. 100 characters at most; no `/` or `\`, not `.` or `..`, no outer spaces, no control, text-direction or other invisible formatting characters (Unicode category Cf, such as zero-width spaces and the byte order mark). This also refuses zero-width joiners, so emoji sequences and some Persian or Indic names are not accepted as file names; names are labels only. Other look-alikes (Hangul fillers, odd spaces) are not covered. Unique within the item, ignoring case, after NFC.
- Content may be empty. 100,000 bytes per file and 500,000 per item, counted as UTF-8. Control characters other than line breaks, tabs and form feeds are refused.
- Content is stored as written, not converted to NFC like other text.

## App

- Browsing lists the title, description and file names. `code_item` returns the contents when one is opened.
- `create_code` and `update_item` save, through import validation. A stale save is refused.
- Highlighting is chosen by file name, among the languages in `@codemirror/language-data`.
- The scratchpad can save its script as a new item in a topic.
- Each file opened keeps its own editor, hidden while another file shows, so cursor, scroll and undo history survive switching files and renaming one (a rename only changes the highlighting). Deleting a file drops its editor.
- The file list is an accessible horizontal tab strip above the editor, with an add-file button at its end (Left and Right arrow keys, `aria-selected`). A file that is new or differs from the opened one shows a dot with a text equivalent. Ctrl-PageUp and Ctrl-PageDown switch file. The unsaved check compares files one by one, not the whole draft as text.
- A file whose line breaks are mixed, or are lone CR, opens read-only with a notice and is saved unchanged. A file with only CRLF or only LF is edited and saved with the same break. The scratchpad and challenge editors are not locked.
- Duplicates on import are found by hashing JSON with every object's keys sorted, so field order in stored rows does not matter.
- Suggestions in saved code are words and the language's own; the sandbox names are offered only in the scratchpad and challenge editors, which run code.

Each save stores a full copy of the item, all files included, as a revision. Up to 500 KB per save, with no pruning yet, so the database grows with repeated edits of large items.

Not included: running projects, folders, reading from or writing to disk, search.
