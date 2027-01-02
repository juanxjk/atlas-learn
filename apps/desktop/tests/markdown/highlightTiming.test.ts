import { describe, expect, it } from "vitest";
import { parseMarkers } from "$lib/markdown/highlightSyntax";

/**
 * The shapes of `hostile_blocks` in the core, four times the 20,000 characters of a note: reading in one pass
 * stays far under the limits below, and work that grows with the square of the text goes far over them.
 */
const fill = (start: string, unit: string) =>
  (start + unit.repeat(Math.ceil(80_000 / unit.length))).slice(0, 79_990) + "\n\n==a==";

describe("hostile notes", () => {
  it.each([
    ["nested items on one line", fill("- ".repeat(100), "x\n")],
    ["lines going on under nested items", fill("- ".repeat(100) + "a\n", "x\n")],
    ["lines going on under nested quotes", fill("> ".repeat(100) + "a\n", "x\n")],
    ["blank lines under nested items", fill("- ".repeat(100) + "a\n", "\n")],
    ["quote marks", fill("", "> ")],
    ["quote marks and tabs", fill("", ">\t")],
    ["list fences", fill("", "- ~~~\n")],
    ["nested items on every line", fill("", "- ".repeat(100) + "x\n")],
  ])("reads %s quickly", (_name, body) => {
    const start = performance.now();
    expect(parseMarkers(body)).toHaveLength(1);
    expect(performance.now() - start).toBeLessThan(1500);
  });
});

describe("notes full of formulas", () => {
  it.each(["==a $x$ ", "==$x$ "])("reads %j repeated quickly", (unit) => {
    const body = unit.repeat(Math.ceil(80_000 / unit.length)).slice(0, 80_000);
    const start = performance.now();
    expect(parseMarkers(body)).toHaveLength(0);
    expect(performance.now() - start).toBeLessThan(1500);
  });
});
