import { describe, expect, it } from "vitest";
import { article, titleKey } from "$lib/help/articles";

const files = { "./en/a.md": "English A", "./es/a.md": "Español A", "./en/b.md": "English B" };

describe("article", () => {
  it("returns the article in the reader's language", () => {
    expect(article(files, "a", "es")).toBe("Español A");
  });
  it("falls back to English when the language lacks it", () => {
    expect(article(files, "b", "pt-BR")).toBe("English B");
  });
  it("returns null for an unknown slug, never a path", () => {
    expect(article(files, "../etc/passwd", "en")).toBeNull();
    expect(article(files, "nope", "en")).toBeNull();
  });
});

describe("titleKey", () => {
  it("is the dictionary key of the title", () => {
    expect(titleKey("getting-started")).toBe("help.getting-started.title");
  });
});
