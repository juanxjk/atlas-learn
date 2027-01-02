import css from "../../src/app.css?raw";
import core from "../../../../crates/core/src/notes/highlights.rs?raw";
import { describe, expect, it } from "vitest";
import { HIGHLIGHT_COLORS, HIGHLIGHT_STATUSES } from "$lib/api";
import { HIGHLIGHT_COLORS as SYNTAX_COLORS } from "$lib/markdown/highlightSyntax";

// The palette is written in four places: `COLORS` in the core, `HIGHLIGHT_COLORS` in the interface (twice),
// and the style sheet. They must not drift apart.
describe("highlight colors", () => {
  it("are the same in the core, the interface and the style sheet", () => {
    const inCore = /pub const COLORS: \[&str; \d+\] = \[([^\]]*)\]/
      .exec(core)![1]
      .match(/"(\w+)"/g)!
      .map((c) => c.slice(1, -1));
    expect(inCore).toEqual([...HIGHLIGHT_COLORS]);
    expect([...SYNTAX_COLORS]).toEqual([...HIGHLIGHT_COLORS]);
    for (const color of HIGHLIGHT_COLORS) expect(css).toContain(`[data-color="${color}"]`);
  });
});

// A highlight must look the same in every theme. Only the note badge follows the theme, to match the page.
describe("highlights in every theme", () => {
  const rules = [...css.matchAll(/^([^\n{]*mark\.hl[^\n{]*)\{([^}]*)\}/gm)].filter(
    ([, selector]) => !selector.includes("::after"),
  );

  it("take no color from the theme", () => {
    expect(rules.length).toBeGreaterThan(5);
    for (const [, selector, body] of rules)
      expect(body, selector).not.toMatch(/var\(--(?!hl\)|tint\))|color: inherit|light-dark|transparent/);
  });

  it("keep their text at WCAG AA on every fill, with and without a color", () => {
    const luminance = (hex: string) => {
      const [r, g, b] = [1, 3, 5]
        .map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
        .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const tints = rules.flatMap(([, , body]) => body.match(/(?<=--tint: )#[0-9a-f]{6}/) ?? []);
    expect(tints.length).toBe(HIGHLIGHT_COLORS.filter(Boolean).length + 1);
    for (const tint of tints)
      expect((luminance(tint) + 0.05) / (luminance("#14171f") + 0.05), tint).toBeGreaterThanOrEqual(4.5);
  });
});

// The learning statuses are written in the core (`STATUSES` and the table's check in the schema) and once here.
describe("highlight statuses", () => {
  it("are the same in the core, its schema and the interface", async () => {
    const notes = (await import("../../../../crates/core/src/notes/highlight_notes.rs?raw")).default;
    const db = (await import("../../../../crates/core/src/db.rs?raw")).default;
    const inCore = /pub const STATUSES: \[&str; \d+\] = \[([^\]]*)\]/
      .exec(notes)![1]
      .match(/"(\w+)"/g)!
      .map((c) => c.slice(1, -1));
    expect(inCore).toEqual([...HIGHLIGHT_STATUSES]);
    const checks = [...db.matchAll(/CHECK \(status IN \(''((?:, '\w+')*)\)\)/g)].map((m) => m[1].match(/\w+/g));
    expect(checks.length).toBe(1);
    for (const check of checks) expect(check).toEqual([...HIGHLIGHT_STATUSES]);
    for (const status of HIGHLIGHT_STATUSES) expect(css).toContain(`[data-status="${status}"]`);
  });
});
