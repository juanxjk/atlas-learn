import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { excalidrawAssets, fontPath, OWN } from "../../vite.excalidraw";

// The OFL file of liberation-fonts 2.1.5 as WOFF2 (docs/licenses.md); Excalidraw's own is GPL.
const LIBERATION = "53bf7b267c9c7bb4cb69d30877432ede3853b331807421c419858a2ac64205ee";
const sha256 = (data: Buffer) => createHash("sha256").update(data).digest("hex");

type Handler = (req: { url?: string }, res: { setHeader(): void; end(data?: Buffer): void }, next: () => void) => void;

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

  it("serves the app's own Liberation Sans in development", () => {
    let handler: Handler | null = null;
    const server = { middlewares: { use: (_path: string, h: Handler) => (handler = h) } };
    (excalidrawAssets().configureServer as (s: unknown) => void)(server);
    let sent = Buffer.alloc(0);
    const res = { setHeader: vi.fn(), end: (data?: Buffer) => (sent = data!) };
    handler!({ url: `/${OWN[0]}` }, res, vi.fn());
    expect(sha256(sent)).toBe(LIBERATION);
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
      expect(readdirSync(join(fonts, "Liberation"))).toEqual(["LiberationSans-Regular.woff2"]);
      expect(sha256(readFileSync(join(fonts, OWN[0])))).toBe(LIBERATION);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
