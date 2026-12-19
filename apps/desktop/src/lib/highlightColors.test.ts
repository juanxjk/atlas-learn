import css from "../app.css?raw";
import core from "../../../../crates/core/src/highlights.rs?raw";
import { describe, expect, it } from "vitest";
import { HIGHLIGHT_COLORS } from "./api";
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
