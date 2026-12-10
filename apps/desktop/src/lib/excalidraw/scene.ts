// Small helpers between the editor and the saved scene. The real checks are in `core`.
import type { SceneData } from "./mount";

type Element = {
  id?: string;
  type?: string;
  version?: number;
  isDeleted?: boolean;
  link?: unknown;
  customData?: unknown;
};

/** Element types that load content from elsewhere. The core refuses them too. */
const UNSUPPORTED = new Set(["image", "embeddable", "iframe", "magicframe"]);

/**
 * Whether an element must not even sit in the editor: an `iframe` shows HTML from its
 * `customData`, and the other types load pictures or pages. Links are not foreign: the reader can
 * add one in the editor, and saving refuses it with a message instead of the shape disappearing.
 */
function isForeign(e: unknown): boolean {
  if (typeof e !== "object" || e === null) return true;
  const el = e as Element;
  return (typeof el.type === "string" && UNSUPPORTED.has(el.type)) || el.customData != null;
}

/** Whether a paste may go ahead: no pictures, no foreign elements and no links. */
export function pasteAllowed(data: { elements?: readonly unknown[] | null; files?: unknown }): boolean {
  if (data.files && typeof data.files === "object" && Object.keys(data.files).length > 0) return false;
  return !(data.elements ?? []).some((e) => isForeign(e) || !!(e as Element | null)?.link);
}

/**
 * The elements without foreign ones, or `null` when there is nothing to remove, so a caller that
 * updates the scene on every change does not loop or copy the list each time.
 */
export function withoutForeign<T>(elements: readonly T[]): T[] | null {
  if (!elements.some(isForeign)) return null;
  return elements.filter((e) => !isForeign(e));
}

/** A short text that changes whenever the reader changes the canvas. */
export function sceneSignature(scene: SceneData): string {
  const parts = (scene.elements as Element[]).map((e) => `${e.id}:${e.version}:${e.isDeleted ? 1 : 0}`);
  return [scene.viewBackgroundColor, scene.gridSize, ...parts].join("|");
}

/** Why this canvas cannot be saved, or null. Saying so here beats a refusal from the core. */
export function sceneProblem(scene: SceneData): string | null {
  const live = (scene.elements as Element[]).filter((e) => !e.isDeleted);
  if (live.some((e) => e.type && UNSUPPORTED.has(e.type))) {
    return "Images and embedded pages are not supported. Delete them to save.";
  }
  if (live.some((e) => e.link)) return "Links are not supported. Remove them to save.";
  return null;
}

/** What is sent to be saved. */
export function sceneText(scene: SceneData): string {
  return JSON.stringify({
    elements: scene.elements,
    appState: { viewBackgroundColor: scene.viewBackgroundColor, gridSize: scene.gridSize },
  });
}

/** Whether the page is painted dark, whatever theme the reader picked. */
export function isDark(): boolean {
  const match = /rgba?\((\d+),\s*(\d+),\s*(\d+)/.exec(getComputedStyle(document.body).backgroundColor);
  if (!match) return false;
  const [r, g, b] = [Number(match[1]), Number(match[2]), Number(match[3])];
  return 0.299 * r + 0.587 * g + 0.114 * b < 128;
}
