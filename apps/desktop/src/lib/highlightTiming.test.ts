import { describe, expect, it } from "vitest";
import { parseMarkers } from "./highlightSyntax";

/** A note at the 20,000-character limit, as `hostile_blocks` in the core makes it. */
const fill = (start: string, unit: string) =>
  (start + unit.repeat(Math.ceil(20_000 / unit.length))).slice(0, 19_990) + "\n\n==a==";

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
    expect(performance.now() - start).toBeLessThan(2500);
  });
});

describe("notes full of formulas", () => {
  it.each(["==a $x$ ", "==$x$ "])("reads %j repeated quickly", (unit) => {
    const body = unit.repeat(Math.ceil(20_000 / unit.length)).slice(0, 20_000);
    const start = performance.now();
    expect(parseMarkers(body)).toHaveLength(0);
    expect(performance.now() - start).toBeLessThan(2500);
  });
});
