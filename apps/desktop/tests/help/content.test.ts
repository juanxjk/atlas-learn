import { describe, expect, it } from "vitest";
import { en } from "$lib/i18n/en";
import { es } from "$lib/i18n/es";
import { ptBR } from "$lib/i18n/pt-BR";
import { LOCALES } from "$lib/locale";
import { FILES, HELP, titleKey } from "$lib/help/articles";
import { boldLabels, hasHtml, hasLink, shape, withoutCode } from "./content";

const dictionaries = { en, "pt-BR": ptBR, es } as Record<string, Record<string, string>>;

describe("content checks", () => {
  it("finds HTML outside code only", () => {
    for (const bad of ["<script>alert(1)</script>", "x <img src=x onerror=1>", "<!-- note -->", "<b>hi</b>"])
      expect(hasHtml(bad), bad).toBe(true);
    for (const fine of ["a < b and c > d", "use `<topic>` here", "```\n<div>\n```", "~~~html\n<p>x</p>\n~~~"])
      expect(hasHtml(fine), fine).toBe(false);
  });

  it("finds every kind of link outside code", () => {
    const links = [
      "[x](https://a.b)",
      "[x](help)",
      "[x][1]",
      "[1]: https://a.b",
      "<https://a.b>",
      "see https://a.b now",
      "go to www.a.b",
      "[x](javascript:alert(1))",
      "<mailto:a@b.c>",
    ];
    for (const bad of links) expect(hasLink(bad), bad).toBe(true);
    for (const fine of ["plain words", "write `https://a.b` as is", "```\nhttps://a.b\n```", "a list [1] of things"])
      expect(hasLink(fine), fine).toBe(false);
  });

  it("counts headings, items, code spans and bold labels", () => {
    const text =
      "# Title\n\n- one\n- two\n1. three\n\nPress **Save** or `Ctrl+S`.\n\n```\n# not a heading\n- not an item\n```\n";
    expect(shape(text)).toEqual({ headings: 1, items: 3, codeSpans: 1, bold: 1 });
    expect(boldLabels(text)).toEqual(["Save"]);
    expect(withoutCode(text)).not.toContain("not a heading");
  });
});

describe("help articles", () => {
  const slugs = HELP.map((one) => one.slug);

  it("lists each slug once", () => expect(new Set(slugs).size).toBe(slugs.length));

  it("has a title in the dictionaries and valid see-also slugs", () => {
    for (const one of HELP) {
      expect(Object.keys(en), one.slug).toContain(titleKey(one.slug));
      for (const other of one.seeAlso) expect(slugs, `${one.slug} -> ${other}`).toContain(other);
    }
  });

  it("has every listed article in all three languages, and no other file", () => {
    const expected = LOCALES.flatMap((l) => slugs.map((slug) => `./${l.id}/${slug}.md`)).sort();
    expect(Object.keys(FILES).sort()).toEqual(expected);
  });

  it("says where the example challenges are added from, in each language", () => {
    for (const { id } of LOCALES)
      expect(boldLabels(FILES[`./${id}/study-and-drill.md`]), id).toContain(dictionaries[id]["challenges.addExamples"]);
  });

  for (const [path, source] of Object.entries(FILES)) {
    const locale = path.split("/")[1];
    describe(path, () => {
      it("has no HTML and no links", () => {
        expect(hasHtml(source)).toBe(false);
        expect(hasLink(source)).toBe(false);
      });
      it("is not empty", () => expect(source.trim()).not.toBe(""));
      it("names interface labels as the dictionary of its language does", () => {
        const values = new Set(Object.values(dictionaries[locale]));
        for (const label of boldLabels(source))
          expect(values.has(label), `"${label}" is not a ${locale} interface text`).toBe(true);
      });
      it("keeps the structure of the English article", () => {
        expect(shape(source)).toEqual(shape(FILES[`./en/${path.split("/")[2]}`] ?? ""));
      });
    });
  }
});
