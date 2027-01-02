/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import { excalidrawAssets } from "./vite.excalidraw";

// Tests read some components as text (`?raw`). Coverage would take such a module for the component
// itself and report it as having no code, so give the text an id of its own.
const RAW = "\0component-text:";
const rawComponents: Plugin = {
  name: "raw-components",
  enforce: "pre",
  async resolveId(source, importer) {
    if (!source.endsWith(".svelte?raw")) return null;
    const file = await this.resolve(source.slice(0, -"?raw".length), importer);
    return file && `${RAW}${file.id}.txt`;
  },
  load(id) {
    if (!id.startsWith(RAW)) return null;
    const path = id.slice(RAW.length, -".txt".length);
    this.addWatchFile(path);
    return `export default ${JSON.stringify(readFileSync(path, "utf8"))};`;
  },
};

export default defineConfig({
  plugins: [...(process.env.VITEST ? [rawComponents] : []), tailwindcss(), svelte(), excalidrawAssets()],
  clearScreen: false,
  // Component tests mount Svelte in jsdom, which needs the browser build of Svelte. Builds are unchanged.
  resolve: {
    ...(process.env.VITEST ? { conditions: ["browser"] } : {}),
    // How the tests, in folders of their own, name the code. The code itself uses relative paths.
    alias: { $lib: fileURLToPath(new URL("./src/lib", import.meta.url)) },
  },
  server: { port: 1420, strictPort: true },
  // Keep fonts as files, so the content security policy needs no data: URLs.
  build: { assetsInlineLimit: 0 },
  // Tests read the theme colors as text; by default Vitest leaves stylesheets empty.
  test: {
    css: { include: /(themes|app)\.css/ },
    server: { deps: { inline: [/@excalidraw/] } },
    // Only a guard against a hang: CI runners are several times slower than a developer's machine. Speed is
    // checked by the assertions that measure it.
    testTimeout: 30_000,
    hookTimeout: 30_000,
  },
});
