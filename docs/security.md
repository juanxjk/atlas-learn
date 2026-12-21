# Security

Content may come from an agent that read untrusted pages or files. Treat all of it as untrusted.

## Rendering

- Render Markdown with raw HTML disabled, and sanitize the output.
- A formula longer than 2,000 characters, or one that defines macros, is shown as source; KaTeX runs with expansion and size limits.
- No remote images or iframes. Formulas are rendered locally.
- Links in study content stay plain text. The app opens only its own project pages (see Opening links).
- Strict content security policy: no remote sources or inline scripts.
- Give the window the fewest Tauri capabilities, with no shell or filesystem plugins.

## Input limits

- Strings, items per import, topic depth and payload size are limited; the values are in [import format](import-format.md), [saved code](code-files.md#rules) and [drawings](drawings.md#limits).
- Normalize text to Unicode NFC and reject control characters other than line breaks and tabs. [Code file contents](code-files.md) are not normalized and may hold form feeds.
- Refuse an import over 5,000,000 bytes before parsing it.

## Profiles

[Profiles](profiles.md) separate data for tidiness only. Do not present them as private or protected. Their folder and file names are fixed by the app, never taken from user text.

A profile can live in a folder the user chose ([Adding, choosing and removing profiles](profiles.md#adding-choosing-and-removing-profiles)). The path is validated (absolute, no `..`, writable directory, canonical, not a Windows network (UNC) path; other network mounts are not detected) and re-checked whenever it is used; a folder belongs to one profile; moving (in the core, not yet offered in the interface) copies with `VACUUM INTO` through a temporary name and never overwrites or deletes a file (the old database and manifest are renamed); only regular files under `files/` are copied, with limits, and symbolic links are never followed. A profile folder from elsewhere is opened read-only with `trusted_schema=OFF` and `quick_check` before it is used, because it never went through import validation. The folder dialog is opened from Rust: no dialog or filesystem permission is granted to the webview. An open profile is owned by one running copy of the app through a lock file.

## Network

The app calls no AI provider: agents connect to it, through [MCP](mcp.md) or by the user pasting their reply. The only network call it makes is the download of a shared study from a public GitHub repository, and only after the user pastes a link and presses the button. Nothing else leaves the computer, and the MCP server has no network code.

### Importing a study from GitHub

See [Studies shared in a GitHub repository](import-format.md#studies-shared-in-a-github-repository) for the layout. What protects the user:

- **Where it goes.** One address, built only from checked parts of the link (owner, repository and optional branch or tag), never from the pasted text: `https://codeload.github.com/<owner>/<repo>/zip/<ref>`. The request is made in Rust (`crates/github`); the content security policy and `capabilities/` are unchanged, so the window itself reaches nothing. HTTPS only, no redirect is followed, no cookie, no credential, and the only headers are a fixed generic `User-Agent` and `Accept`. The environment's proxy settings are honored. GitHub sees the network address and the repository asked for, and nothing else.
- **Limits.** The download is cut at 20 MB while it is read (GitHub sends no length), and connecting and the whole exchange are limited to 15 and 60 seconds. A status other than 200, a content type other than a zip, or any text from the server or the libraries is never shown: every failure is one of a few fixed messages.
- **The zip is untrusted.** It is read from memory and nothing is written to disk. The entry count is read from the end of the zip and refused over 2,000 before the zip is parsed. There must be one root folder. Only the manifest and the content `*.json` files are ever opened, and only they are held to the strict checks: names with `..`, absolute or backslash paths, control or direction characters, symbolic links, encrypted entries, compressions other than stored or deflated, and two names that are the same after case folding and Unicode normalization are refused. A stray file elsewhere in the repository does not refuse the study. Bytes are counted as they come out (5 MB a file, 50 MB in all, at most 200 files), never taken from the sizes the zip declares. The name shown in a message has control and direction characters replaced. Peak memory is about the download (20 MB) plus the decompressed text (up to 50 MB) plus a trial import in memory, and the study stays held until it is imported or cancelled.
- **Same validation as any import.** Every file goes through the import format's checks. The whole study is first imported into a throwaway in-memory database, and the user sees a summary and confirms before anything is saved. The result is a new profile; an existing profile is never changed.
- **Code from a repository.** Items are stored with the fixed source `github`, so a challenge from a study is not treated as one that shipped with the app: nothing runs on import, and the warning and the "I read the code" tick stay.
- **Text from the repository is text.** The study's name, description, topic names and paths are shown as plain text, with format and direction characters refused in the name; notes and the rest render as any import does.

### Saving a study as a folder

- **Where it writes.** The folder is chosen in the system's own dialog, opened by Rust; the window sends no path. The app makes one new folder inside it with `create_dir`, writes the files with `create_new`, never overwrites or deletes anything that existed, and removes only the folder it made if a write fails.
- **Names.** Folder and file names are built from `a-z0-9-` only, never from raw item text, so a topic path cannot reach outside the folder.
- **What goes out.** Only items whose first version was made by the user: an item that came with the app or from a GitHub study stays out even if it was edited since, so the study of another person is not republished as the user's. No learning history, answers or settings. Both reads are in one transaction. File sizes are counted as the files are written (pretty-printed), and limits are checked before any write. A very large profile is read whole before the limits refuse it. The app sends nothing over the network; the user publishes the folder.


## Challenges

Challenge tests are data. Solutions run only on Run or Submit, and expected values are never given to the process that runs them. Starter code of an imported challenge is imported code: with no operating-system sandbox, the app only warns and asks for a tick before running it. See [coding challenges](challenges.md#imported-code).

## Code items

A code item can be run with Run or Mod-Enter, one open file at a time, through the same runner as the scratchpad (see [code files](code-files.md#running)). Nothing runs on open, save, import or preview. Code that did not start in the app (anything but a new item or a script saved from the scratchpad: seeds, GitHub studies, pasted or file imports, unknown sources) runs only after the user ticks that they read it; `own` is judged by the item's first revision, so editing imported code does not make it the user's. The tick is interface only and in memory (keyed by profile, item, revision and a hash of the files), as for challenges: with no operating-system sandbox, the app warns and asks. Agents cannot add code items, and the MCP server cannot run anything. Edit batches read from a profile opened from someone else's folder are not told apart from the user's own, the same gap challenges have.

## Code in notes

A fenced Lua or JavaScript block of a note in Browse runs only on its own Run button, and Open only hands a block's text to an editor. Nothing runs on render, import, highlighting, Open or a change of screen ([code blocks in notes](editor.md#code-blocks-in-notes)). The buttons are added by the app in the DOM, never in the sanitized HTML; the block's text is only read as text, and the word after the fence is never shown or used as a file name; it reaches the markup only escaped, in the `data-lang` attribute of the `code` element.

- **Own notes.** `note_own` (`Db::note_own`, a read-only, parameterized query) is true when every revision of the note came from a batch with source `edit` (what the user wrote in the app, highlights included) or `seed` (the examples that ship with the app, which are trusted), and revisions 1 and the current one are there. One revision from an import (`app`), a GitHub study, an agent or an unknown source, or a missing revision or a dangling batch, makes it not own, and an edit never makes it own again. Anything but a note is refused. The interface asks once per version of a note while the page is open, passing the revision it shows, and the answer is false when that is no longer the stored revision (the note was saved meanwhile); a pending or failed answer counts as not own.
- **The tick.** For a note that is not own, Run and Open both ask "I have read this code" first, with the focus on the tick. It is kept in memory only, keyed by profile, note, language and the exact text of the block, with no revision (so highlights keep it) and no hash. The parts are written as one JSON array, never joined with a separator, so a decoy block whose fence word holds the separator (such as `lua:x`) cannot share the key of other code; two identical blocks of one note share one tick. It is never saved and nothing below the interface enforces it: it warns, it does not enforce, as for challenges and code items. A block with invisible or text-direction characters (Unicode Cf, or default-ignorable such as the Hangul filler U+3164 and variation selectors, so an emoji with U+FE0F warns too) gets one more warning in the gate, because the note view may reorder or hide them and the editor shows each.
- **After the tick.** Text taken out of a note (Open, or copy and paste, always allowed) is the user's own: a draft opened from a block is a new item made in the app, and the Scratchpad runs whatever it holds.
- **Known gap.** A profile folder from someone else can carry batches with the `seed` source, which then pass as shipped, the same gap code items and challenges have.

## Drawings

A drawing scene is untrusted data for a canvas. The core refuses images, embedded pages, links, files and AI elements, and limits size, elements, points and coordinates. The preview SVG is sanitized, and the editor's menu, links, embeds, AI and pasted pictures are turned off. The content security policy is not loosened for it. See [drawings](drawings.md).

## Agents

- MCP tools return stored content as data in structured fields, and search returns only short snippets. This reduces, but does not remove, the risk of instructions hidden in study material.
- MCP imports are recorded as batches (`source` `mcp:<client>`). The user can undo an agent batch and switch agent reading and writing off per profile (no access key: the server is stdio only, so a key on the same disk protects nothing). There is no approval inbox yet.
- The server has exactly five tools and no way to delete, move, reset or run anything. `import_content` takes an allowlist of kinds (notes, cards, questions); challenges, code and drawings from an agent are refused.
- Everything returned is cut and cleaned: snippets of 200 characters, names and keys of 200, at most 500 topics and 20 results, control, line-ordering and zero-width characters removed.
- The server shares the profile's database with the app and does not take `profile.lock`: see [MCP server](mcp.md#sharing-the-database-with-the-app). It opens a profile from a path it re-validates, read-write only after the checks of a foreign profile, and never migrates it.
- It prints nothing but protocol on stdout, and nothing from study content on stderr. It has no network code.

## Opening links

The only links the app opens are the repository page and the author's profile, through the `open_link` command, which takes a fixed name and never a URL. Links in study content stay plain text.
