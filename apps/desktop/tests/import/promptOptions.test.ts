import { describe, expect, it } from "vitest";
import { DEFAULTS, guessKind, toOptions } from "$lib/import/promptOptions";

describe("toOptions", () => {
  it("leaves out every choice that was not made", () => {
    expect(toOptions(DEFAULTS)).toEqual({
      scope: "all",
      material: "",
      kind: "subject",
      language: null,
      topic: null,
      quantity: null,
      difficulty: null,
      starters: null,
    });
  });

  it("sends the material as typed, for the core to normalize and judge", () => {
    expect(toOptions({ ...DEFAULTS, material: "  Derivatives\nand limits " }).material).toBe(
      "  Derivatives\nand limits ",
    );
  });

  it("names a preset language, or the typed one", () => {
    expect(toOptions({ ...DEFAULTS, language: "pt-BR" }).language).toEqual({ preset: "pt-BR" });
    expect(toOptions({ ...DEFAULTS, language: "other", other: "Klingon" }).language).toEqual({ other: "Klingon" });
  });

  it("treats a blank typed language as the language of the material", () => {
    expect(toOptions({ ...DEFAULTS, language: "other", other: "   " }).language).toBeNull();
    expect(toOptions({ ...DEFAULTS, language: "other", other: "" }).language).toBeNull();
  });

  it("ignores the typed text when a preset is chosen", () => {
    expect(toOptions({ ...DEFAULTS, language: "es", other: "Klingon" }).language).toEqual({ preset: "es" });
  });

  it("sends an empty topic as none", () => {
    expect(toOptions({ ...DEFAULTS, topic: [] }).topic).toBeNull();
    expect(toOptions({ ...DEFAULTS, topic: ["A > B", "C"] }).topic).toEqual(["A > B", "C"]);
  });

  it("sends the starter language only for challenges", () => {
    expect(toOptions({ ...DEFAULTS, scope: "challenges", starters: "lua" }).starters).toBe("lua");
    expect(toOptions({ ...DEFAULTS, scope: "challenges", starters: "both" }).starters).toBeNull();
    for (const scope of ["all", "notes", "cards", "multiple_choice", "code"] as const) {
      expect(toOptions({ ...DEFAULTS, scope, starters: "javascript" }).starters).toBeNull();
    }
  });

  it("keeps a quantity a whole, non-negative number and lets the core judge the range", () => {
    expect(toOptions({ ...DEFAULTS, quantity: 20 }).quantity).toBe(20);
    expect(toOptions({ ...DEFAULTS, quantity: 2.9 }).quantity).toBe(2);
    expect(toOptions({ ...DEFAULTS, quantity: -5 }).quantity).toBe(0);
    expect(toOptions({ ...DEFAULTS, quantity: 501 }).quantity).toBe(501);
    expect(toOptions({ ...DEFAULTS, quantity: 1e30 }).quantity).toBe(1_000_000);
    expect(toOptions({ ...DEFAULTS, quantity: Number.NaN }).quantity).toBeNull();
  });

  it("sends the difficulty only when one is chosen", () => {
    expect(toOptions({ ...DEFAULTS, difficulty: "hard" }).difficulty).toBe("hard");
    expect(toOptions({ ...DEFAULTS, difficulty: "" }).difficulty).toBeNull();
  });
});

describe("guessKind", () => {
  it("takes a short line for a subject", () => {
    expect(guessKind("")).toBe("subject");
    expect(guessKind("  biology  ")).toBe("subject");
    expect(guessKind("a".repeat(120))).toBe("subject");
  });

  it("takes a long text, or one on several lines, for a text to study from", () => {
    expect(guessKind("a".repeat(121))).toBe("text");
    expect(guessKind("Cells\nhave membranes")).toBe("text");
  });

  it("is sent as the kind", () => {
    expect(toOptions({ ...DEFAULTS, kind: "text" }).kind).toBe("text");
  });
});
