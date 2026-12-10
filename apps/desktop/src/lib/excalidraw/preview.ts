// A read-only picture of a saved drawing. The scene is untrusted, so the SVG that comes out of
// the exporter is sanitized before it is shown.
import DOMPurify from "dompurify";
import { loadExcalidraw } from "./load";

/** Scenes bigger than this are shown as a note instead of a picture. */
export const MAX_PREVIEW_BYTES = 1_000_000;

/** What DOMPurify puts before every `id` and `name`, so none can shadow a page global. */
const PREFIX = "user-content-";

/** Previews sanitized so far: each one gets its own number in its ids. */
let previews = 0;

/** The SVG with scripts, embedded pages, styles, event handlers and outside references removed. */
export function sanitizeSvg(svg: string): string {
  const purify = DOMPurify();
  // Every id of this picture, and every reference to one, gets `user-content-<n>-`, with `n`
  // new for each preview. The masks under arrow labels and frame clips of two previews of the
  // same scene then stay apart, and a crafted id or reference cannot reach another preview's
  // elements: an id that already starts with `user-content-` loses that part first, then gets
  // this preview's prefix like any other.
  const scope = `${PREFIX}${++previews}-`;
  const scoped = (id: string) => scope + (id.startsWith(PREFIX) ? id.slice(PREFIX.length) : id);
  purify.addHook("afterSanitizeAttributes", (node) => {
    const id = node.getAttribute("id");
    if (id !== null) node.setAttribute("id", scoped(id));
    // Only references inside the picture (`#id`) are kept: no `data:`, `http:` or `javascript:`.
    for (const name of ["href", "xlink:href"]) {
      const value = node.getAttribute(name);
      if (value === null) continue;
      if (!value.startsWith("#")) node.removeAttribute(name);
      else node.setAttribute(name, `#${scoped(value.slice(1))}`);
    }
    for (const attr of Array.from(node.attributes ?? [])) {
      if (attr.name === "id" || !/url\(/i.test(attr.value)) continue;
      const value = attr.value.replace(/url\(([^)]*)\)/gi, (_, inner: string) => {
        const target = inner.trim().replace(/^(['"])(.*)\1$/, "$2");
        return target.startsWith("#") ? `url(#${scoped(target.slice(1))})` : "none";
      });
      node.setAttribute(attr.name, value);
    }
  });
  return purify.sanitize(svg, {
    USE_PROFILES: { svg: true },
    FORBID_TAGS: ["foreignObject", "script", "style", "image", "a", "iframe", "video", "audio"],
    FORBID_ATTR: ["style"],
    // An `id` or `name` such as "location" could otherwise shadow a global of the page.
    SANITIZE_NAMED_PROPS: true,
  });
}

/** Draws a stored scene as sanitized SVG text, or throws if it cannot be shown. */
export async function previewSvg(scene: string): Promise<string> {
  if (scene.length > MAX_PREVIEW_BYTES) throw new Error("too large to show");
  const parsed = JSON.parse(scene);
  const { exportToSvg } = await loadExcalidraw();
  const svg = await exportToSvg({
    elements: parsed.elements,
    appState: {
      exportBackground: true,
      viewBackgroundColor: parsed.appState?.viewBackgroundColor ?? "#ffffff",
      exportPadding: 12,
    },
    files: null,
    // Embedding fonts needs `fetch`, WebAssembly and `data:` fonts, which the app's policy blocks.
    skipInliningFonts: true,
  } as never);
  return sanitizeSvg(svg.outerHTML);
}
