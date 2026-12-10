import { describe, expect, it } from "vitest";
import type { SceneData } from "./mount";
import { sceneProblem, sceneSignature, sceneText } from "./scene";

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
