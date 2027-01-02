import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { describe, expect, it } from "vitest";
import { codeLanguages } from "$lib/notes/languages";

describe("code languages", () => {
  it("offers the common ones", () => {
    const names = codeLanguages.map((l) => l.name);
    for (const name of ["C", "C++", "Go", "Java", "JavaScript", "Python", "Rust", "SQL", "TypeScript"]) {
      expect(names).toContain(name);
    }
  });

  it("writes a tag that leads back to the chosen language", () => {
    for (const { name, tag } of codeLanguages) {
      expect(LanguageDescription.matchLanguageName(languages, tag, false)?.name, tag).toBe(name);
      expect(tag).not.toMatch(/\s/);
    }
  });
});
