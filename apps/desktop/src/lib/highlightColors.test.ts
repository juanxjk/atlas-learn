import css from "../app.css?raw";
import core from "../../../../crates/core/src/highlights.rs?raw";
import { describe, expect, it } from "vitest";
import { HIGHLIGHT_COLORS, HIGHLIGHT_STATUSES } from "./api";
import { HIGHLIGHT_COLORS as SYNTAX_COLORS } from "./highlightSyntax";

// The palette is written in four places: `COLORS` in the core, `HIGHLIGHT_COLORS` in the interface (twice),
// and the style sheet. They must not drift apart.
describe("highlight colors", () => {
  it("are the same in the core, the interface and the style sheet", () => {
    const inCore = /pub const COLORS: \[&str; \d+\] = \[([^\]]*)\]/.exec(core)![1].match(/"(\w+)"/g)!.map((c) => c.slice(1, -1));
    expect(inCore).toEqual([...HIGHLIGHT_COLORS]);
    expect([...SYNTAX_COLORS]).toEqual([...HIGHLIGHT_COLORS]);
    for (const color of HIGHLIGHT_COLORS) expect(css).toContain(`[data-color="${color}"]`);
  });
});

// The learning statuses are written in the core (`STATUSES`, the table's check in the schema and the migration, and the
// column repair of `ensure_highlight_columns`) and once here.
describe("highlight statuses", () => {
  it("are the same in the core, its schema and the interface", async () => {
    const notes = (await import("../../../../crates/core/src/highlight_notes.rs?raw")).default;
    const db = (await import("../../../../crates/core/src/db.rs?raw")).default;
    const inCore = /pub const STATUSES: \[&str; \d+\] = \[([^\]]*)\]/.exec(notes)![1].match(/"(\w+)"/g)!.map((c) => c.slice(1, -1));
    expect(inCore).toEqual([...HIGHLIGHT_STATUSES]);
    const checks = [...db.matchAll(/CHECK \(status IN \(''((?:, '\w+')*)\)\)/g)].map((m) => m[1].match(/\w+/g));
    expect(checks.length).toBe(3);
    for (const check of checks) expect(check).toEqual([...HIGHLIGHT_STATUSES]);
    for (const status of HIGHLIGHT_STATUSES) expect(css).toContain(`[data-status="${status}"]`);
  });
});
