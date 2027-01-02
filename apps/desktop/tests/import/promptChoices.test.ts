// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { KEY, parseChoices, rememberChoices, storedChoices } from "$lib/import/promptChoices";
import { DEFAULTS } from "$lib/import/promptOptions";

beforeEach(() => localStorage.clear());

describe("remembered import prompt choices", () => {
  it("gives the defaults when nothing was stored", () => {
    expect(storedChoices()).toEqual(DEFAULTS);
  });

  it("round-trips the choices, without the topic or the material", () => {
    const form = {
      ...DEFAULTS,
      material: "My notes",
      kind: "text" as const,
      scope: "cards" as const,
      language: "other" as const,
      other: "Klingon",
      quantity: 12,
      difficulty: "hard" as const,
      starters: "lua" as const,
      topic: ["A"],
    };
    rememberChoices(form);
    expect(localStorage.getItem(KEY)).not.toContain("topic");
    expect(localStorage.getItem(KEY)).not.toContain("My notes");
    expect(storedChoices()).toEqual({ ...form, topic: null, material: "", kind: DEFAULTS.kind });
  });

  it("falls back to the default for each field that is unknown or has the wrong type", () => {
    const bad = { scope: "everything", language: 3, other: 7, quantity: 501, difficulty: "brutal", starters: ["lua"] };
    expect(parseChoices(bad)).toEqual(DEFAULTS);
    expect(parseChoices({ scope: "notes", quantity: 1.5 })).toEqual({ ...DEFAULTS, scope: "notes" });
    expect(parseChoices({ quantity: 0 }).quantity).toBeNull();
    expect(parseChoices({ quantity: 500 }).quantity).toBe(500);
    for (const junk of [null, 5, "text", [], undefined]) expect(parseChoices(junk)).toEqual(DEFAULTS);
  });

  it("keeps a typed language to a sane length", () => {
    expect(parseChoices({ other: "x".repeat(5000) }).other).toHaveLength(100);
  });

  it("survives unreadable storage", () => {
    localStorage.setItem(KEY, "{not json");
    expect(storedChoices()).toEqual(DEFAULTS);
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    expect(storedChoices()).toEqual(DEFAULTS);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("denied");
    });
    expect(() => rememberChoices(DEFAULTS)).not.toThrow();
    vi.restoreAllMocks();
  });
});
