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

The app makes no network calls and calls no AI provider: agents connect to it, through [MCP](mcp.md) or by the user pasting their reply. Nothing leaves the computer.


## Challenges

Challenge tests are data. Solutions run only on Run or Submit, and expected values are never given to the process that runs them. Starter code of an imported challenge is imported code: with no operating-system sandbox, the app only warns and asks for a tick before running it. See [coding challenges](challenges.md#imported-code).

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
