# Development

Rust and Node are managed with asdf (`.tool-versions`).

## Reloading

Run the app with `tauri dev` (`cargo tauri dev` with the Cargo CLI).

| What changes | What happens |
| --- | --- |
| Svelte, HTML, CSS | Updated in the open window through Vite's hot module replacement |
| Rust code | The app is recompiled and restarted |

A restart loses in-memory state, such as the current screen. Data saved in SQLite stays.

We do not plan to swap Rust code into a running app. Tools such as [`hot-lib-reloader`](https://github.com/rksm/hot-lib-reloader-rs) or Dioxus's `subsecond` add setup and restrictions, and we have not verified them with Tauri.

## Fast feedback on Rust

- Keep the logic in the `core` crate and test it without opening the app.
- Use [`bacon`](https://github.com/Canop/bacon) to rerun tests on save.

## Refreshing the example data

In `apps/desktop`, with the app closed and agents that use the [MCP server](mcp.md) stopped:

```bash
ATLAS_LEARN_DB=/tmp/atlas-dev.db pnpm seed:refresh
```

It gives the default profile a new database loaded from `crates/core/seeds/`, so edited seeds can be seen without deleting files by hand. **Without `ATLAS_LEARN_DB` it acts on your real default profile.** The old database is not deleted: it stays beside the new one as `profile.before-refresh-<time>-<n>.db`. Other profiles and the profile list are not touched. The new database is built first, so a seed that does not load changes nothing. It refuses while the app has the default profile open or another program holds its database, and when that profile is in a folder of your own (`crates/core/examples/refresh_seed.rs`).

## MCP program

After changing `atlas-learn-mcp`, rebuild it and reconnect it in your agent. A running process keeps the old code.

## Styling

The interface is styled with [Tailwind CSS](https://tailwindcss.com) v4 (`tailwindcss` and `@tailwindcss/vite`, both MIT, pinned in `apps/desktop/package.json`). Everything is built into one CSS file served from `'self'`, so the content security policy is unchanged.

- `src/tailwind.css` is the entry. Layers, lowest first: `theme`, `base`, `legacy`, `utilities`. Utilities win over `legacy` (the remaining `src/app.css`), which is how screens were converted one rule at a time.
- `@theme inline` maps the tokens of `themes.css` to Tailwind colors (`bg-panel`, `text-ink`, `text-muted`, `border-line`, `text-accent`, `text-good`, `text-bad`, `bg-primary`). Because the utilities read the variables at use time, every theme and light/dark keep working. Components use these utilities, never fixed colors.
- Shared pieces are `@utility` blocks in `tailwind.css`: `btn`, `btn-sm`, `btn-primary`, `tool-btn`, `icon-btn`, `nav-item`, `menu-item`, `menu-box`, `field`, `select-field`, `panel`, `actions`, `option`, `example-list`.
- Only a small base layer is added (box-sizing, font inheritance, the focus ring). Tailwind's full reset is not used.
- `src/editor.css` stays outside the layers on purpose. CodeMirror, the syntax token colors and KaTeX add their own unlayered styles, which would win over layered rules.
- `src/app.css` keeps page widths, global type and the hooks the editor rules need (`.editor`, `.solution`, `.scratch`, `.md`). Do not add new screens there: use utilities.
- Look: flat, no shadows or gradients, thin line borders, solid fills, a vivid accent. `theme.test.ts` keeps every color pair at WCAG AA.

## Version

`VERSION` at the repository root is the single source: plain `M.m.p`. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies kept in step by `node scripts/version.mjs sync`; `pnpm test` fails if one drifts. They stay plain so installer metadata (MSI, macOS bundles) stays valid.

- The app shows `vM.m.p+<short commit>` for every build except one from a commit tagged `vM.m.p`, which shows `vM.m.p`. `src-tauri/build.rs` adds the commit at build time (the `app_version` command returns it); `ATLAS_BUILD_VERSION` overrides it and `ATLAS_RELEASE=1` forces the plain version. `build.yml` sets the same value and names artifacts `atlas-learn-<platform>-<version>`. Build metadata does not change semver precedence, so `0.1.0+abc` and `0.1.0` rank equal.
- A development build (`debug_assertions`, `pnpm tauri dev`) puts the branch in the window title: `Atlas Learn — <branch>`, with `· not committed` while tracked files have uncommitted changes (`src-tauri/src/dev_title.rs`: it reads the repository the app was compiled from with `git`, every 3 seconds; a detached HEAD shows the short commit, untracked files do not count). A release build is plain `Atlas Learn` and has no such code. It lets several running copies, for example one per branch, be told apart.
- Release: `node scripts/version.mjs bump patch|minor|major|X.Y.Z`, commit `chore: release vX.Y.Z` with `[Unreleased]` rotated in `CHANGELOG.md`, tag `vX.Y.Z` on `main`. Before 1.0 a breaking change bumps the minor; released data is still migrated (the compatibility rule in `AGENTS.md`).
- Not yet verified: that Tauri's MSI/NSIS bundlers accept the plain version only (they never see the commit).
