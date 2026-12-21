# Licenses in the app

The project's own code is under `AGPL-3.0-or-later`: the full text is in `LICENSE` and the copyright notice in `NOTICE`, both at the repository root. Every crate and `apps/desktop/package.json` declare it, and the Tauri bundle passes it to the installers. Dependencies keep their own licenses.

The About tab of Settings lists what the app is built from, grouped by license, with a search box. Entries are plain text.

## Where the list comes from

- `apps/desktop/scripts/licenses.mjs` (run `pnpm licenses:gen` in `apps/desktop`) writes `src/lib/licenses.generated.json`. It reads `pnpm licenses list --prod --json` and `cargo metadata --locked`, so it uses local files only and never the network.
  - npm: production dependencies only. Dev tools are not shipped.
  - Rust: normal and build dependencies of the app crate. This includes crates used only on other operating systems, and not the project's own crates.
- `src/lib/licenses.overrides.json` fixes a package whose metadata has no license, naming where the real one was read. Today: `khroma` (MIT, from its license file).
- `src/lib/licenses.extra.json` is kept by hand for things that are not packages. Today: the fonts copied from Excalidraw. Each entry has a `verified` flag.
- Generated text is cut to 200 characters per field and stripped of control and direction-changing characters.

## Keeping it current

A test fails when a runtime dependency in `package.json` is missing from the generated list, or when a package or crate has no license. After changing dependencies, run `pnpm licenses:gen` and commit the result. Adding a bundled asset means adding it to `licenses.extra.json`.

## Open points

- The Excalidraw fonts are listed as OFL-1.1 (Comic Shanns as MIT) but this is **not verified**: the package ships no license files and upstream has none beside the font files. They show as "not verified" in the app until confirmed from each font's own project.
- Five crates are MPL-2.0, which is a file-level copyleft license. Nothing in the app changes them; a change to one of their files would stay under MPL-2.0. Their use beside the project's AGPL-3.0-or-later code has not yet been checked against each crate's own license text (for example, that none is marked "Incompatible With Secondary Licenses").
- The About tab still says no license has been chosen; it does not yet name the project's own license.
- Full license texts are not shown yet.
