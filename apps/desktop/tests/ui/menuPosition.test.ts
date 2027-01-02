import { describe, expect, it } from "vitest";
import { menuPosition } from "$lib/ui/menuPosition";

const menu = { width: 200, height: 300 };
const page = { width: 1000, height: 600 };

describe("menuPosition", () => {
  it("opens at the pointer when there is room", () => {
    expect(menuPosition({ x: 50, y: 40 }, menu, page)).toEqual({ left: 50, top: 40 });
  });
  it("flips to the other side of the pointer at the right and bottom edges", () => {
    expect(menuPosition({ x: 900, y: 500 }, menu, page)).toEqual({ left: 700, top: 200 });
  });
  it("opens above the row, not over it, when it was opened from a row near the bottom", () => {
    expect(menuPosition({ x: 20, y: 580, above: 550 }, menu, page).top).toBe(250);
  });
  it("stays inside a window too small for either side", () => {
    expect(menuPosition({ x: 100, y: 200 }, menu, { width: 250, height: 320 })).toEqual({ left: 8, top: 8 });
  });
});
