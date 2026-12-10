/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
import { excalidrawAssets } from "./vite.excalidraw";

export default defineConfig({
  plugins: [tailwindcss(), svelte(), excalidrawAssets()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // Keep fonts as files, so the content security policy needs no data: URLs.
  build: { assetsInlineLimit: 0 },
  // Tests read the theme colors as text; by default Vitest leaves stylesheets empty.
  test: { css: { include: /themes\.css/ } },
});
