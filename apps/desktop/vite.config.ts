/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // Keep fonts as files, so the content security policy needs no data: URLs.
  build: { assetsInlineLimit: 0 },
  // Tests read the theme colors as text; by default Vitest leaves stylesheets empty.
  test: { css: { include: /themes\.css/ } },
});
