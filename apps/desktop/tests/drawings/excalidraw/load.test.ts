// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { ASSET_PATH, loadExcalidraw } from "$lib/drawings/excalidraw/load";

const seen = vi.hoisted(() => ({ path: undefined as unknown }));

// Records the asset path at the moment the package is first evaluated.
vi.mock("@excalidraw/excalidraw", () => {
  seen.path = (window as unknown as { EXCALIDRAW_ASSET_PATH?: string }).EXCALIDRAW_ASSET_PATH;
  return { exportToSvg: () => null };
});

describe("loadExcalidraw", () => {
  it("sets the local asset path before the package loads", async () => {
    const ex = await loadExcalidraw();
    expect(ASSET_PATH).toBe("/excalidraw/");
    expect(seen.path).toBe(ASSET_PATH);
    expect(typeof ex.exportToSvg).toBe("function");
  });
});
