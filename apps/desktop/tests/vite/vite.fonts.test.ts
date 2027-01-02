// @vitest-environment node
import { readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import extra from "../../src/lib/settings/licenses.extra.json";
import { SKIP } from "../../vite.excalidraw";
import { unlistedFonts } from "../../vite.fonts";

const require = createRequire(import.meta.url);
const all = (dir: string) => readdirSync(dir, { recursive: true, encoding: "utf8" });

describe("bundled fonts", () => {
  it("has a license entry for every Excalidraw and KaTeX font", () => {
    const excalidraw = join(dirname(require.resolve("@excalidraw/excalidraw")), "fonts");
    const katex = join(dirname(require.resolve("katex")), "fonts");
    const files = [...all(excalidraw).filter((f) => !SKIP.has(f.split(/[\\/]/)[0])), ...all(katex)];
    expect(files.length).toBeGreaterThan(20);
    expect(unlistedFonts(files)).toEqual([]);
  });

  it("reports a font nobody listed", () => {
    expect(unlistedFonts(["assets/Mystery-Regular-abc.woff2", "a.css"])).toEqual(["assets/Mystery-Regular-abc.woff2"]);
  });

  it("has every entry checked", () => {
    for (const e of extra) expect(e.verified, e.name).toBe(true);
  });
});
