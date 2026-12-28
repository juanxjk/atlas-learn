# Drawings

A drawing is an item (`kind = 'drawing'`) made with the [Excalidraw](https://excalidraw.com) editor (MIT, `@excalidraw/excalidraw` 0.18.1, with `react` and `react-dom` 19.3.1). It is stored, revised, moved and merged like any other item. No schema change: `items.kind` is plain text.

## What is stored

`scene` is JSON text with two fields: `elements` and `appState`. Only `viewBackgroundColor` and `gridSize` are kept from `appState`. The core rewrites it on every entry point, so what is stored is always the cleaned form.

Accepted element types: `rectangle`, `diamond`, `ellipse`, `arrow`, `line`, `freedraw`, `text`, `frame`.

Refused, with a message: `image`, `embeddable`, `iframe`, `magicframe` (Excalidraw's AI feature) and any other type; a `link` that is not null; a non-empty `files`; unknown top-level fields.

Cleaned on save: deleted elements and `customData` are removed, `link: null` is dropped, strings are normalized to NFC. Control characters are stripped from element text (`text`, `originalText`, `name`) and refused in ids, keys and colors.

Each element type has a list of the keys Excalidraw 0.18.1 uses. Any other key is dropped without an error, and keys at every depth are NFC-normalized and refused if they hold control characters, are over 100 characters, start with `$serde_json::private::` (the scene could not be read again), or collide after normalizing. Very old files lose some legacy keys (`strokeSharpness`, `boundElementIds`, `font`) on import.

Style values are checked so a scene cannot make drawing it cost minutes: `fillStyle` is `solid`, `hachure`, `cross-hatch` or `zigzag`; `strokeStyle` is `solid`, `dashed` or `dotted`; `strokeWidth` 0.5 to 32; `roughness` 0 to 2; `opacity` 0 to 100; `fontSize` 1 to 1000; `strokeColor` and `backgroundColor` are `#rgb`, `#rrggbb` (with optional alpha) or `transparent`; ids use only letters, digits, `_` and `-`. The sum of width × height ÷ (4 × strokeWidth) over filled shapes may not pass 2e8 (cross-hatch and zigzag count double, solid fills nothing).

Known limits that a reader can hit: typing a named color such as "red" in the editor's color field, or resizing text past 1000, makes a save fail with a technical message.

## Limits

| What | Limit |
| --- | --- |
| Scene text | 1,000,000 bytes |
| Elements, after deleted ones are removed | 5,000 |
| Points in one freehand stroke / in the whole scene | 10,000 / 100,000 |
| Coordinates, widths and heights | within ±1,000,000 |
| Text in one string | 20,000 characters |
| Title | 120 characters |
| Whole import payload (all item types) | 5,000,000 bytes, checked before parsing |

## Import format

Added to version 1 on the same terms as challenges: an older app refuses the whole file. Agents are not told about drawings (the agent fragments in `prompts/agent/` do not mention them), because they cannot write reliable scenes.

```json
{ "type": "drawing", "key": "cell-diagram", "title": "Animal cell",
  "scene": "{\"elements\":[...],\"appState\":{\"viewBackgroundColor\":\"#ffffff\"}}" }
```

A `.excalidraw` file can be imported from Browse. Only `elements`, `appState` and `files` are read from it, through the same checks, and the file name becomes the title. A file refused for a reserved field name (`$serde_json::private::…`) says so, in the interface language.

## In the app

- Browse lists drawings without their scene (the list query removes it in SQL). The scene is fetched when a drawing is opened, and a preview is drawn only when its card scrolls into view, one at a time.
- Pasted pictures, embeds, `customData` and links are refused on paste, and unsupported elements are removed from the canvas as they appear (a drop cannot undo them). OS file drops are taken by Tauri before the page.
- Excalidraw hands over its API before it has loaded the stored scene, so `mount.ts` gives no scene until it has, and Save waits for that. A stored scene that cannot be read is never saved over. Nor is anything saved once the editor stopped on an error (Excalidraw has no error boundary, and its API then answers with an empty canvas). A drawing that has not loaded after 20 seconds gets a message.
- The editor is loaded on demand. Its menu has no open, export, library, help or AI items. Embeds, links, images and AI are turned off, and pasted pictures are refused.
- Saving works like a note: validation, a new revision, and a stale save is refused. An unchanged save adds nothing; Excalidraw may itself change a scene on load (a `gridSize` of `null` becomes 20, invisible elements are dropped), and that counts as a change. No autosave, because each save keeps a full copy.
- The preview is made with `exportToSvg` (`skipInliningFonts`), then sanitized: no scripts, styles, embedded pages, images or outside references.
- Drawings are never drilled or examined. A re-imported drawing is counted as a duplicate (found in SQL, ignoring the key) but still added, like every other kind.
- A save is checked before the write lock is taken. A stale save says the drawing changed and must be reopened.

## Mermaid

Excalidraw's own "Mermaid to Excalidraw" dialog (More tools menu) is used as it is; the app adds no dialog of its own. It loads `@excalidraw/mermaid-to-excalidraw` 2.2.2 (MIT) and `mermaid` on demand, with Mermaid's strict security level, at most 50,000 characters of text and 500 edges.

Checked in a release-policy build (Brave, 2026-12-10):

- Flowcharts and sequence diagrams convert to editable shapes and text with no new policy errors.
- Labels with HTML (`<img onerror>`) become plain text. `click` links produce no `link` field, and a `click ... call` handler is blocked by the policy (`script-src-attr`).
- Diagram kinds the converter does not support (for example class diagrams) come out as one picture element. That cannot be saved: the editor says images are not supported.
- The `katex` override (0.19.1 under Mermaid, to clear an advisory) does not break flowcharts or sequence diagrams. Math in Mermaid labels is untested.
- Whatever it produces still passes the same checks on save as any scene.

## Fonts and the content security policy

The policy is unchanged. Excalidraw's fonts are copied into the app (`/excalidraw/fonts/`), except the 12 MB Chinese font, so Chinese text falls back to system fonts. Excalidraw also lists an `esm.sh` address as a second source for each font; the policy blocks it, which only shows as console messages. Cursors drawn as `data:` images are blocked too. `devCsp` is looser, so check changes against a release build.

## Licenses

Package licenses are in the lockfile. Font licenses (OFL and others) must be listed by hand where the app lists licenses, because package tools do not see them.

## Not included

Images, shape libraries, export to PNG or SVG, collaboration, drawings inside Markdown notes, and agent-written drawings.
