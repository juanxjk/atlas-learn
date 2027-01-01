import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";
import { checkFonts } from "./vite.fonts";

// Excalidraw loads its fonts from EXCALIDRAW_ASSET_PATH. Serve them from the app itself so the
// content security policy needs no remote font source. The 12 MB Chinese font is left out.
export const SKIP = new Set(["Xiaolai"]);

// Excalidraw ships Liberation Sans 1.05, which is GPL. These files, under fonts/ here, are served and
// built in place of the ones with the same path (docs/licenses.md).
export const OWN = ["Liberation/LiberationSans-Regular.woff2"];

const ownFont = (rel: string) => fileURLToPath(new URL(`./fonts/${rel}`, import.meta.url));

function fontsDir(): string {
  const require = createRequire(import.meta.url);
  return join(dirname(require.resolve("@excalidraw/excalidraw")), "fonts");
}

/** The font path asked for, or null when the address is not valid percent-encoding. */
export function fontPath(url: string | undefined): string | null {
  try {
    return decodeURIComponent((url ?? "").split("?")[0]).replace(/^\/+/, "");
  } catch {
    return null;
  }
}

export function excalidrawAssets(): Plugin {
  const dir = fontsDir();
  const folders = readdirSync(dir).filter((n) => !SKIP.has(n) && statSync(join(dir, n)).isDirectory());
  let outDir = "";
  return {
    name: "excalidraw-assets",
    configResolved(config) {
      // The build's own output folder, wherever Vite was started from.
      outDir = resolve(config.root, config.build.outDir);
    },
    configureServer(server) {
      server.middlewares.use("/excalidraw/fonts/", (req, res, next) => {
        const rel = fontPath(req.url);
        if (rel === null) return next();
        const folder = rel.split("/")[0];
        const file = OWN.includes(rel) ? ownFont(rel) : join(dir, rel);
        if (rel.includes("..") || !folders.includes(folder) || !existsSync(file) || !statSync(file).isFile())
          return next();
        res.setHeader("Content-Type", "font/woff2");
        res.end(readFileSync(file));
      });
    },
    closeBundle() {
      const out = join(outDir, "excalidraw", "fonts");
      mkdirSync(out, { recursive: true });
      for (const f of folders) cpSync(join(dir, f), join(out, f), { recursive: true });
      for (const rel of OWN) cpSync(ownFont(rel), join(out, rel));
      checkFonts(outDir);
    },
  };
}
