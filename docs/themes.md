# Color themes

Built in. Themes from an external provider are not designed yet.

| Choice in the app | `data-theme` | Look |
| --- | --- | --- |
| System (default) | none | Light or Dark, as the system says |
| Light | `light` | light |
| Dark | `dark` | dark |
| Black and white | `mono` | dark |
| Developer | `developer` | light |
| Colorful | `colorful` | light |

The palettes are our own. The app shows no company names or logos.

## How it works

- `apps/desktop/src/themes.css` holds every color as a token. Components use them through Tailwind colors (`bg-panel`, `text-ink`, ...), mapped in `tailwind.css` (see `development.md`), so a new screen follows all themes.
- The choice is on `<html data-theme>` and in `localStorage` under `atlas-learn.theme`. It is per device, shared by all profiles, with no database change.
- `public/theme.js` sets the attribute before the first paint. It is a file because the content security policy blocks inline scripts.
- The title bar follows with `setTheme`, which needs `core:window:allow-set-theme`. Besides `core:window:allow-destroy` (closing the window after asking, see [editor](editor.md)), it is the only capability added to the core defaults.
- `src/lib/theme.test.ts` checks WCAG AA (4.5:1) for text, muted, accent, status and syntax colors on every background, for main buttons and for selected editor text.

## Adding a theme

Add an entry to `THEMES` in `src/lib/theme.ts`, a block in `themes.css` with a fixed `color-scheme`, and the theme to the cases in the test.

## Limits

- Before the page loads, the native window still has the system's own background.
- Colors that study content sets itself, such as `\color` in a formula, are not adjusted.

The theme is chosen in Settings (Appearance and language), opened from the sidebar.
