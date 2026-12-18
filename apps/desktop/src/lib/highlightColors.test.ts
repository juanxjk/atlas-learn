import css from "../app.css?raw";
import schema from "../../../../crates/core/src/db.rs?raw";
import core from "../../../../crates/core/src/note_phrases.rs?raw";
import { describe, expect, it } from "vitest";
import { HIGHLIGHT_COLORS } from "./api";

// The palette is written in four places: the database check, `COLORS` in the core, `HIGHLIGHT_COLORS`
// here, and the style sheet. They must not drift apart.
describe("highlight colors", () => {
  it("are the same in the database check, the core, the interface and the style sheet", () => {
    const inCore = /pub const COLORS: \[&str; \d+\] = \[([^\]]*)\]/.exec(core)![1].match(/"(\w+)"/g)!.map((c) => c.slice(1, -1));
    expect(inCore).toEqual([...HIGHLIGHT_COLORS]);

    const checks = [...schema.matchAll(/color TEXT NOT NULL DEFAULT '' CHECK \(color IN \(([^)]*)\)\)/g)];
    // Once in the schema and once in the migration, each with the empty color first.
    expect(checks.length).toBe(2);
    for (const check of checks) {
      expect([...check[1].matchAll(/'(\w*)'/g)].map((m) => m[1])).toEqual(["", ...HIGHLIGHT_COLORS]);
    }

    for (const color of HIGHLIGHT_COLORS) expect(css).toContain(`[data-color="${color}"]`);
  });
});
