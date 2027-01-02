// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Drawing } from "$lib/api";
import type { EditorOptions, SceneData } from "$lib/drawings/excalidraw/mount";

const api = { createDrawing: vi.fn(async () => 9), updateDrawing: vi.fn(async () => 2) };
vi.mock("$lib/context", () => ({ useApi: () => api }));

// The editor as `mountEditor` behaves: it resolves before the stored scene is in, `scene()` throws
// until then, and the first `onChange` says it has loaded. `mount.test.ts` holds the real one to this.
let options: EditorOptions | null = null;
let scene: SceneData | null = null;
const mountEditor = vi.hoisted(() => vi.fn());
mountEditor.mockImplementation(async (_host: HTMLElement, given: EditorOptions) => {
  options = given;
  return {
    scene: () => {
      if (!scene) throw new Error("editor not ready");
      return scene;
    },
    unmount: () => {},
  };
});
vi.mock("$lib/drawings/excalidraw/mount", () => ({ mountEditor }));

import DrawingEditor from "$lib/drawings/DrawingEditor.svelte";
import { setLocale } from "$lib/i18n.svelte";
import { unsaved } from "$lib/unsaved.svelte";

const shape = { id: "a", type: "rectangle", version: 1 };
const loaded = (elements: unknown[]): SceneData => ({ elements, viewBackgroundColor: "#ff0000", gridSize: 40 });
const drawing = (text: string): Drawing => ({ id: 5, revision: 3, title: "Cell", scene: text });
const stored = drawing(JSON.stringify({ elements: [shape], appState: { viewBackgroundColor: "#ff0000" } }));

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  vi.clearAllMocks();
  setLocale("en");
  options = scene = null;
  unsaved.dirty = false;
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function open(given: Drawing | null) {
  const target = document.body.appendChild(document.createElement("div"));
  const close = vi.fn();
  mounted.push(mount(DrawingEditor, { target, props: { topic: 1, drawing: given, close } }));
  await settle();
  return { target, close };
}
const button = (target: HTMLElement) => target.querySelector<HTMLButtonElement>(".btn-primary")!;
const load = (next: SceneData) => {
  scene = next;
  options!.onChange();
  flushSync();
};
const chord = async () => {
  const mac = navigator.platform.startsWith("Mac");
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "s", metaKey: mac, ctrlKey: !mac, cancelable: true }));
  await settle();
};

describe("DrawingEditor", () => {
  it("saves nothing before the stored drawing has loaded, and saves it afterwards", async () => {
    const { target, close } = await open(stored);
    expect(button(target).disabled).toBe(true);
    await chord();
    expect(api.updateDrawing).not.toHaveBeenCalled();
    expect(close).not.toHaveBeenCalled();
    expect(unsaved.dirty).toBe(false);

    load(loaded([shape]));
    expect(button(target).disabled).toBe(false);
    expect(target.querySelector('[role="alert"]')).toBeNull();
    expect(unsaved.dirty).toBe(false);
    button(target).click();
    await settle();
    expect(api.updateDrawing).toHaveBeenCalledOnce();
    expect(close).toHaveBeenCalledWith(true);
  });

  it("saves nothing once the editor stopped", async () => {
    const { target } = await open(stored);
    load(loaded([shape]));
    scene = loaded([]);
    options!.onFail("boom");
    flushSync();
    expect(target.querySelector('[role="alert"]')).not.toBeNull();
    expect(button(target).disabled).toBe(true);
    await chord();
    expect(api.updateDrawing).not.toHaveBeenCalled();
  });

  it("says so when a drawing never loads, and takes the warning back if it does", async () => {
    vi.useFakeTimers();
    try {
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(DrawingEditor, { target, props: { topic: 1, drawing: stored, close: vi.fn() } }));
      await vi.advanceTimersByTimeAsync(20_000);
      expect(target.querySelector('[role="alert"]')).not.toBeNull();
      expect(button(target).disabled).toBe(true);
      const said = target.querySelector('[role="alert"]')!.textContent;
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "s", ctrlKey: true, cancelable: true }));
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "s", metaKey: true, cancelable: true }));
      flushSync();
      expect(target.querySelector('[role="alert"]')!.textContent).toBe(said);
      load(loaded([shape]));
      expect(target.querySelector('[role="alert"]')).toBeNull();
      expect(button(target).disabled).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it("offers no Save when the editor cannot start", async () => {
    mountEditor.mockRejectedValueOnce(new Error("no chunk"));
    const { target } = await open(stored);
    expect(button(target).disabled).toBe(true);
  });

  it("saves a drawing the reader emptied", async () => {
    const { target } = await open(stored);
    load(loaded([shape]));
    load(loaded([]));
    expect(unsaved.dirty).toBe(true);
    button(target).click();
    await settle();
    expect(api.updateDrawing).toHaveBeenCalledWith(
      5,
      3,
      "Cell",
      JSON.stringify({ elements: [], appState: { viewBackgroundColor: "#ff0000", gridSize: 40 } }),
    );
  });

  it.each(["{", "null", "{}", '{"elements":{}}'])(
    "never saves over a stored scene it cannot read: %s",
    async (text) => {
      const { target } = await open(drawing(text));
      expect(target.querySelector('[role="alert"]')).not.toBeNull();
      expect(mountEditor).not.toHaveBeenCalled();
      expect(button(target).disabled).toBe(true);
      await chord();
      expect(api.updateDrawing).not.toHaveBeenCalled();
    },
  );
});
