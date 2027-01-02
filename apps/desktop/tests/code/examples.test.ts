import { describe, expect, it } from "vitest";
import { EXAMPLES, EXTENSION, examplesFor, loadExample, type ExampleLanguage } from "$lib/code/examples";
import { en } from "$lib/i18n/en";
import { es } from "$lib/i18n/es";
import { ptBR } from "$lib/i18n/pt-BR";

const files = import.meta.glob("../../src/lib/code/examples/*/*.{lua,js}", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;
const dictionaries = { en, "pt-BR": ptBR, es } as Record<string, Record<string, string>>;

describe("the example files and the index", () => {
  it("has a file for every entry and an entry for every file", () => {
    const fromFiles = Object.keys(files)
      .map((path) => path.match(/^\.\.\/\.\.\/src\/lib\/code\/examples\/(\w+)\/([\w-]+)\.(\w+)$/)!)
      .map(([, language, id, extension]) => `${language}/${id}.${extension}`)
      .sort();
    const fromIndex = EXAMPLES.map((e) => `${e.language}/${e.id}.${EXTENSION[e.language]}`).sort();
    expect(fromFiles).toEqual(fromIndex);
    expect(fromIndex.length).toBeGreaterThan(0);
  });

  it("keeps ids unique within a language and in the file-name alphabet", () => {
    for (const language of ["lua", "javascript"] as ExampleLanguage[]) {
      const ids = examplesFor(language).map((e) => e.id);
      expect(new Set(ids).size, language).toBe(ids.length);
      for (const id of ids) expect(id, id).toMatch(/^[a-z0-9]+(-[a-z0-9]+)*$/);
    }
  });

  it("has a title and a one-line description in all three languages", () => {
    for (const [locale, words] of Object.entries(dictionaries)) {
      for (const e of EXAMPLES) {
        for (const key of [e.title, e.description]) {
          const text = words[key];
          expect(text, `${locale} ${key}`).toBeTruthy();
          expect(text.trim(), `${locale} ${key}`).not.toBe("");
          expect(text, `${locale} ${key} is the key`).not.toBe(key);
          expect(text, `${locale} ${key} is one line`).not.toMatch(/[\r\n]/);
        }
      }
    }
  });

  it("has no titles for examples that do not exist", () => {
    const known = new Set(EXAMPLES.flatMap((e) => [e.title, e.description]));
    for (const words of Object.values(dictionaries)) {
      for (const key of Object.keys(words).filter((k) => k.startsWith("example.") && /\.(title|desc)$/.test(k))) {
        expect(known.has(key as never), key).toBe(true);
      }
    }
  });

  it("keeps every file under the saved-file limit and ends it with one newline", () => {
    for (const [path, text] of Object.entries(files)) {
      expect(new TextEncoder().encode(text).length, path).toBeLessThan(100_000);
      expect(text.endsWith("\n"), `${path} ends with a newline`).toBe(true);
      expect(text.endsWith("\n\n"), `${path} has one final newline`).toBe(false);
      expect(text.includes("\r"), `${path} uses LF`).toBe(false);
    }
  });

  it("loads the text of an example on demand", async () => {
    for (const e of EXAMPLES) {
      const path = `../../src/lib/code/examples/${e.language}/${e.id}.${EXTENSION[e.language]}`;
      expect(await loadExample(e), path).toBe(files[path]);
    }
    await expect(loadExample({ language: "lua", id: "missing" })).rejects.toThrow();
  });
});

describe("examplesFor", () => {
  it("returns only the entries of that language", () => {
    expect(examplesFor("lua").length).toBeGreaterThanOrEqual(12);
    expect(examplesFor("javascript").length).toBeGreaterThanOrEqual(15);
    expect(examplesFor("lua").every((e) => e.language === "lua")).toBe(true);
    expect(examplesFor("javascript").every((e) => e.language === "javascript")).toBe(true);
    expect(examplesFor("lua").length + examplesFor("javascript").length).toBe(EXAMPLES.length);
  });

  it("returns none for other languages", () => {
    for (const language of ["python", "", "Lua", "txt", null, undefined]) expect(examplesFor(language)).toEqual([]);
  });
});
