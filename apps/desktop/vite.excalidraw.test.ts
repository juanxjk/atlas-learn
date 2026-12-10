import { existsSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { excalidrawAssets, fontPath } from "./vite.excalidraw";

type Handler = (req: { url?: string }, res: { setHeader(): void; end(): void }, next: () => void) => void;

describe("fontPath", () => {
  it("decodes the path and drops the query", () => {
    expect(fontPath("/Excalifont/a%20b.woff2?v=1")).toBe("Excalifont/a b.woff2");
    expect(fontPath(undefined)).toBe("");
  });

  it("gives null for a malformed escape instead of throwing", () => {
    expect(fontPath("/%E0%A4%A")).toBeNull();
    expect(fontPath("/%")).toBeNull();
  });
});

describe("excalidrawAssets", () => {
  it("passes a malformed font address on instead of failing", () => {
    let handler: Handler | null = null;
    const plugin = excalidrawAssets();
    const server = { middlewares: { use: (_path: string, h: Handler) => (handler = h) } };
    (plugin.configureServer as (s: unknown) => void)(server);
    const next = vi.fn();
    const res = { setHeader: vi.fn(), end: vi.fn() };
    handler!({ url: "/%" }, res, next);
    expect(next).toHaveBeenCalledOnce();
    expect(res.end).not.toHaveBeenCalled();
  });

  it("copies the fonts into the resolved output folder, not the working folder", () => {
    const root = mkdtempSync(join(tmpdir(), "atlas-fonts-"));
    try {
      const plugin = excalidrawAssets();
      (plugin.configResolved as (c: unknown) => void)({ root, build: { outDir: "out" } });
      (plugin.closeBundle as () => void)();
      const fonts = join(root, "out", "excalidraw", "fonts");
      expect(readdirSync(fonts).length).toBeGreaterThan(0);
      expect(existsSync(join(fonts, "Xiaolai"))).toBe(false);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
