// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { SceneData } from "$lib/drawings/excalidraw/mount";
import {
  blockDrops,
  pasteAllowed,
  sceneProblem,
  sceneSignature,
  sceneText,
  withoutForeign,
} from "$lib/drawings/excalidraw/scene";

const scene = (elements: object[]): SceneData => ({ elements, viewBackgroundColor: "#ffffff", gridSize: null });
const box = { id: "a", type: "rectangle", version: 1 };

describe("sceneProblem", () => {
  it("accepts shapes, text and deleted images", () => {
    expect(sceneProblem(scene([box, { id: "t", type: "text", version: 1, link: null }]))).toBeNull();
    expect(sceneProblem(scene([{ id: "i", type: "image", isDeleted: true }]))).toBeNull();
  });

  it("names images, embedded pages and links", () => {
    for (const type of ["image", "embeddable", "iframe", "magicframe"]) {
      expect(sceneProblem(scene([{ id: "x", type }])), type).toMatch(/not supported/);
    }
    expect(sceneProblem(scene([{ ...box, link: "javascript:alert(1)" }]))).toMatch(/Links/);
  });
});

describe("pasteAllowed", () => {
  it("lets plain shapes, text and empty pastes through", () => {
    expect(pasteAllowed({})).toBe(true);
    expect(pasteAllowed({ elements: [box, { id: "t", type: "text", link: null }], files: {} })).toBe(true);
  });

  it("refuses pictures, foreign elements, custom data and links", () => {
    expect(pasteAllowed({ files: { f: { dataURL: "data:image/png;base64,AAAA" } } })).toBe(false);
    for (const type of ["image", "embeddable", "iframe", "magicframe"]) {
      expect(pasteAllowed({ elements: [box, { id: "x", type }] }), type).toBe(false);
    }
    const html = { generationData: { status: "done", html: "<script>alert(1)</script>" } };
    expect(pasteAllowed({ elements: [{ ...box, customData: html }] })).toBe(false);
    expect(pasteAllowed({ elements: [{ ...box, link: "https://example.com" }] })).toBe(false);
    expect(pasteAllowed({ elements: [null] })).toBe(false);
  });
});

describe("withoutForeign", () => {
  it("returns null, not a copy, when nothing has to go", () => {
    expect(withoutForeign([box, { id: "t", type: "text", link: "https://example.com" }])).toBeNull();
    expect(withoutForeign([])).toBeNull();
  });

  it("removes foreign types and custom data, deleted or not, and keeps the rest in order", () => {
    const text = { id: "t", type: "text" };
    const kept = withoutForeign([
      box,
      { id: "f", type: "iframe", customData: { generationData: { status: "done", html: "<b>x</b>" } } },
      { id: "i", type: "image", isDeleted: true },
      { ...box, id: "c", customData: {} },
      text,
    ]);
    expect(kept).toEqual([box, text]);
    expect(withoutForeign(kept!)).toBeNull();
  });
});

describe("sceneSignature", () => {
  it("changes when an element, the background or the grid changes", () => {
    const base = sceneSignature(scene([box]));
    expect(sceneSignature(scene([box]))).toBe(base);
    expect(sceneSignature(scene([{ ...box, version: 2 }]))).not.toBe(base);
    expect(sceneSignature(scene([box, { id: "b", type: "ellipse", version: 1 }]))).not.toBe(base);
    expect(sceneSignature({ ...scene([box]), viewBackgroundColor: "#000000" })).not.toBe(base);
    expect(sceneSignature({ ...scene([box]), gridSize: 20 })).not.toBe(base);
  });
});

describe("sceneText", () => {
  it("keeps the elements and only the two page settings", () => {
    const parsed = JSON.parse(sceneText({ ...scene([box]), gridSize: 20 }));
    expect(parsed.elements).toEqual([box]);
    expect(parsed.appState).toEqual({ viewBackgroundColor: "#ffffff", gridSize: 20 });
  });
});

describe("blockDrops", () => {
  const setup = () => {
    const host = document.createElement("div");
    const editor = document.createElement("div");
    host.appendChild(editor);
    const seen: string[] = [];
    // Stand-ins for the editor's listener on its container and React's on the root.
    editor.addEventListener("drop", () => seen.push("editor"));
    editor.addEventListener("dragover", () => seen.push("editor"));
    return { host, editor, seen };
  };

  it("stops drops and drags before the editor or the root sees them", () => {
    const { host, editor, seen } = setup();
    const unblock = blockDrops(host);
    host.addEventListener("drop", () => seen.push("root"));
    host.addEventListener("drop", () => seen.push("root capture"), { capture: true });
    for (const type of ["dragover", "drop"]) {
      const event = new Event(type, { bubbles: true, cancelable: true });
      editor.dispatchEvent(event);
      expect(event.defaultPrevented, type).toBe(true);
    }
    expect(seen).toEqual([]);
    unblock();
  });

  it("lets drops through again once removed", () => {
    const { host, editor, seen } = setup();
    blockDrops(host)();
    const event = new Event("drop", { bubbles: true, cancelable: true });
    editor.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
    expect(seen).toEqual(["editor"]);
  });
});
