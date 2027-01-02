import { readdirSync } from "node:fs";
import { basename } from "node:path";
import extra from "./src/lib/settings/licenses.extra.json" with { type: "json" };

const FONT = /\.(woff2?|ttf|otf|eot)$/i;
const prefixes = extra.flatMap((e) => e.fonts ?? []);

/** The font files among `files` that no entry of licenses.extra.json covers. */
export const unlistedFonts = (files: string[]) =>
  files.filter((f) => FONT.test(f) && !prefixes.some((p) => basename(f).startsWith(p)));

/** Fails the build when it holds a font whose license nobody recorded. */
export function checkFonts(outDir: string): void {
  const missing = unlistedFonts(readdirSync(outDir, { recursive: true, encoding: "utf8" }));
  if (missing.length) throw new Error(`Fonts with no entry in licenses.extra.json: ${missing.join(", ")}`);
}
