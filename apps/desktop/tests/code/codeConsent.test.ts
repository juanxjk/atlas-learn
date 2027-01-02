import { describe, expect, it } from "vitest";
import { consentKey, sourceHash } from "$lib/code/codeConsent";

const files = [{ name: "a.lua", content: "print(1)" }];

describe("consent key", () => {
  it("is the same for the same profile, item, revision and text", () => {
    expect(consentKey("p", 1, 1, files)).toBe(consentKey("p", 1, 1, structuredClone(files)));
  });

  it("differs by profile, item and revision", () => {
    const base = consentKey("p", 1, 1, files);
    expect(consentKey("q", 1, 1, files)).not.toBe(base);
    expect(consentKey("p", 2, 1, files)).not.toBe(base);
    expect(consentKey("p", 1, 2, files)).not.toBe(base);
  });

  it("differs when other code comes back under the same number and revision", () => {
    expect(consentKey("p", 1, 1, [{ name: "a.lua", content: "os.exit()" }])).not.toBe(consentKey("p", 1, 1, files));
  });

  it("tells a rename and a split between files apart", () => {
    expect(sourceHash([{ name: "b.lua", content: "print(1)" }])).not.toBe(sourceHash(files));
    expect(sourceHash([{ name: "a", content: "lua\u0000print(1)" }])).not.toBe(
      sourceHash([{ name: "a\u0000lua", content: "print(1)" }]),
    );
    expect(
      sourceHash([
        { name: "a", content: "x" },
        { name: "b", content: "" },
      ]),
    ).not.toBe(sourceHash([{ name: "a", content: "x\u0001b\u0000" }]));
  });
});
