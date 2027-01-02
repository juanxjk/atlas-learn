# Licenses in the app

The project's own code is under `AGPL-3.0-or-later`: the full text is in `LICENSE` and the copyright notice in `NOTICE`, both at the repository root. Every crate and `apps/desktop/package.json` declare it, and the Tauri bundle passes it to the installers. Dependencies keep their own licenses.

The About tab of Settings lists what the app is built from, grouped by license, with a search box. **Show license texts** shows the full texts: the app's own license first, then each text with the entries it covers. Everything is plain text. The texts are part of the app bundle (loaded when asked for), so every installer carries them. `NOTICE` is not among them.

## Where the list and the texts come from

`apps/desktop/scripts/licenses.mjs` (run `pnpm licenses:gen` in `apps/desktop`) writes `src/lib/settings/licenses.generated.json` (the list) and `src/lib/settings/licenses.texts.generated.txt` (the texts). It reads `pnpm licenses list --prod --json`, `cargo metadata --locked` and the files of the installed packages, so it uses local files only and never the network.

- npm: production dependencies only. Dev tools are not shipped.
- Rust: normal and build dependencies of the app crate. This includes crates used only on other operating systems, and not the project's own crates.
- A package's own license and notice files are used. For one that ships none, or only a pointer to its license (`crc-32`), the text is kept in `apps/desktop/licenses/`; `sources.json` there says which packages each file covers and where it was read. The generator fails when a text is missing.
- `is-reference` and `locate-character` publish no license text anywhere, only the word "MIT"; the standard MIT text is used and says so.
- `src/lib/settings/licenses.overrides.json` fixes a package whose metadata has no license, naming where the real one was read. Today: `khroma`.
- `src/lib/settings/licenses.extra.json` is kept by hand for what is not a package: the bundled fonts, C code compiled into the app (Lua, QuickJS, SQLite), code built into Excalidraw (HarfBuzz, WOFF2 and its wrappers), the Rust standard library and what comes inside it (below), and the Tauri GStreamer plugin in the Linux packages (below). Each entry names its text files and has a `verified` flag.
- Generated list fields are cut to 200 characters and stripped of control and direction-changing characters.

## The Rust standard library

`cargo metadata` does not list the standard library, so `licenses.extra.json` does: the library itself, its Unicode data, compiler-builtins with libm, and the crates it compiles in that the app's own list does not have at the same version. Their texts are in `apps/desktop/licenses/rust-std/`, read from the toolchain's `rust-src` component and `COPYRIGHT-library.html`. The entries are for the version in `.tool-versions`: after changing it, check them again (`library/Cargo.lock` of that toolchain). Crates used only on targets we do not ship (such as `dlmalloc`, `r-efi` or `fortanix-sgx-abi`) are left out.

## The Linux packages' GStreamer plugin

The Tauri bundler adds `libgsttauriasset.so` (MIT OR Apache-2.0) to the `.deb` and the `.rpm`. It is a prebuilt file, downloaded from the [`gst-plugin-tauri-v0.0.2`](https://github.com/tauri-apps/tauri-gstreamer-plugin/releases/tag/gst-plugin-tauri-v0.0.2) release, so `cargo metadata` does not see it. `licenses.extra.json` lists the plugin and the crates compiled into it that the app's own list does not already have at the same version, taken from the `Cargo.lock` at that tag; their texts are in `apps/desktop/licenses/gst-plugin/`. It loads GStreamer and GLib from the system and does not carry them.

The release builds it with `cargo zigbuild` for glibc 2.17 and a nightly Rust (`6c709eb42`, read from the file), rebuilding the standard library. So it has its own standard library entry, and it carries LLVM's libunwind from the zig toolchain (the version is read from the file's `clang version 22.1.8`).

## Fonts

Every entry of a font in `licenses.extra.json` has `fonts`, the start of its file names. The build fails when its output holds a font that no entry covers (`vite.fonts.ts`), and a test checks the Excalidraw and KaTeX font folders. Licenses were read from each font file and its own project. The Excalidraw fonts not copied into the app (Xiaolai) are not listed.

**Liberation Sans** is not Excalidraw's file, which is version 1.05 under GPL-2.0 with a font exception. `apps/desktop/fonts/Liberation/LiberationSans-Regular.woff2` is served and built in its place (`OWN` in `vite.excalidraw.ts`). It is `LiberationSans-Regular.ttf` of the [2.1.5 release](https://github.com/liberationfonts/liberation-fonts/releases/tag/2.1.5) (OFL-1.1), compressed to WOFF2 with no table transforms, so only `head` differs (checksum and the lossless flag). "Liberation" is a Reserved Font Name: do not subset or edit the file, or it must be renamed. To replace it, use fontTools: `TTFont(ttf, recalcBBoxes=False, recalcTimestamp=False)`, `flavor = "woff2"`, `flavorData = WOFF2FlavorData(transformedTables=[])`, `save(out, reorderTables=False)`.

## Keeping it current

Tests fail when a runtime dependency is missing from the list, when an entry has no license or no text, or when a font is not listed. After changing dependencies, run `pnpm licenses:gen` and commit the result. Adding a bundled asset means adding it to `licenses.extra.json` with its text. Updating `@tauri-apps/cli` can change the plugin above: check which release the bundler pins (`gst_plugin.rs` in the Tauri repository) and update its entries.

## Accepted copyleft

Accepted by the project owner on 2026-12-24: the five MPL-2.0 crates that come with Tauri, `cssparser`, `cssparser-macros`, `dtoa-short`, `selectors` (through `tauri-utils`) and `option-ext` (through `dirs`, which `atlas-core` uses too). MPL-2.0 is file-level copyleft: nothing in the app changes these crates, and a change to one of their files would stay under MPL-2.0. None of their source files is marked "Incompatible With Secondary Licenses", so they can be combined with AGPL code. This covers these five only.

Accepted by the project owner on 2026-12-30: glibc's `fstat64` wrapper (`io/fstat64-2.32.c`, as shipped by zig), inside the x86_64 GStreamer plugin. It is LGPL-2.1-or-later with a permission in the file's header to link its compiled form with other programs and distribute them without restriction.

Any other copyleft still needs asking, unless it has a linking exception as described in `AGENTS.md`.

## Open points

- No AppImage is shipped. It would carry system libraries such as WebKitGTK and GTK (LGPL and GPL), and their license texts, notices and sources are not collected. The `.deb` and `.rpm` use the system's own copies.
- Not fully checked: what the other installers add by themselves, such as the code of the Windows installer tools. No built installer's contents have been inspected: what is said here about the `.deb` and `.rpm` comes from the bundler's source.
- Not checked: whether the plugin also carries parts of zig's `compiler_rt` (MIT).
- The `objc2` project notes that the terms of Apple's SDKs, from which its crates are generated, may matter for them; its crates themselves are MIT, Zlib or Apache-2.0.
