# Licenses in the app

The project's own code is under `AGPL-3.0-or-later`: the full text is in `LICENSE` and the copyright notice in `NOTICE`, both at the repository root. Every crate and `apps/desktop/package.json` declare it, and the Tauri bundle passes it to the installers. Dependencies keep their own licenses.

The About tab of Settings lists what the app is built from, grouped by license, with a search box. **Show license texts** shows the full texts: the app's own license first, then each text with the entries it covers. Everything is plain text. The texts are part of the app bundle (loaded when asked for), so every installer carries them. `NOTICE` is not among them.

## Where the list and the texts come from

`apps/desktop/scripts/licenses.mjs` (run `pnpm licenses:gen` in `apps/desktop`) writes `src/lib/licenses.generated.json` (the list) and `src/lib/licenses.texts.generated.txt` (the texts). It reads `pnpm licenses list --prod --json`, `cargo metadata --locked` and the files of the installed packages, so it uses local files only and never the network.

- npm: production dependencies only. Dev tools are not shipped.
- Rust: normal and build dependencies of the app crate. This includes crates used only on other operating systems, and not the project's own crates.
- A package's own license and notice files are used. For one that ships none, or only a pointer to its license (`crc-32`), the text is kept in `apps/desktop/licenses/`; `sources.json` there says which packages each file covers and where it was read. The generator fails when a text is missing.
- `is-reference` and `locate-character` publish no license text anywhere, only the word "MIT"; the standard MIT text is used and says so.
- `src/lib/licenses.overrides.json` fixes a package whose metadata has no license, naming where the real one was read. Today: `khroma`.
- `src/lib/licenses.extra.json` is kept by hand for what is not a package: the bundled fonts, C code compiled into the app (Lua, QuickJS, SQLite) and code built into Excalidraw (HarfBuzz, WOFF2 and its wrappers). Each entry names its text files and has a `verified` flag.
- Generated list fields are cut to 200 characters and stripped of control and direction-changing characters.

## Fonts

Every entry of a font in `licenses.extra.json` has `fonts`, the start of its file names. The build fails when its output holds a font that no entry covers (`vite.fonts.ts`), and a test checks the Excalidraw and KaTeX font folders. Licenses were read from each font file and its own project. The Excalidraw fonts not copied into the app (Xiaolai) are not listed.

## Keeping it current

Tests fail when a runtime dependency is missing from the list, when an entry has no license or no text, or when a font is not listed. After changing dependencies, run `pnpm licenses:gen` and commit the result. Adding a bundled asset means adding it to `licenses.extra.json` with its text.

## Open points

- **Liberation Sans** (`LiberationSans-Regular.woff2`, copied from Excalidraw) is version 1.05, under **GPL-2.0 with a font embedding exception**, which is copyleft. Not yet decided: leave it out, replace it with Liberation 2 (OFL-1.1), or keep it.
- Five crates are MPL-2.0, which is a file-level copyleft license. Nothing in the app changes them; a change to one of their files would stay under MPL-2.0. None of their source files is marked "Incompatible With Secondary Licenses", so they can be combined with AGPL code.
- Not checked: what the installers themselves add. In particular an AppImage is expected to carry system libraries such as WebKitGTK and GTK (LGPL), whose texts are not collected. No installer has been built.
- The `objc2` project notes that the terms of Apple's SDKs, from which its crates are generated, may matter for them; its crates themselves are MIT, Zlib or Apache-2.0.
