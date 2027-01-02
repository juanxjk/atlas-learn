// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { escapeMarkdown, phraseFront } from "$lib/markdown/escapeMarkdown";
import { render } from "$lib/markdown/markdown";

const shown = (source: string) => {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
};

describe("escapeMarkdown", () => {
  it("escapes the characters Markdown reads", () => {
    expect(escapeMarkdown("$x$ *b* `c` _d_ [a](b) <i> # | \\ & ~ ==h==")).toBe(
      "\\$x\\$ \\*b\\* \\`c\\` \\_d\\_ \\[a\\](b) \\<i\\> \\# \\| \\\\ \\& \\~ \\=\\=h\\=\\=",
    );
  });
  it("escapes list and heading marks at the start", () => {
    expect(escapeMarkdown("- a")).toBe("\\- a");
    expect(escapeMarkdown("+ a")).toBe("\\+ a");
    expect(escapeMarkdown("1. a")).toBe("1\\. a");
    expect(escapeMarkdown("2) a")).toBe("2\\) a");
    expect(escapeMarkdown("# a")).toBe("\\# a");
    expect(escapeMarkdown("> a")).toBe("\\> a");
  });
  it("keeps plain text and joins lines", () => {
    expect(escapeMarkdown("don't e-mail me")).toBe("don't e-mail me");
    expect(escapeMarkdown("  a\n\n    b  ")).toBe("a b");
  });
});

describe("rendered as plain text", () => {
  for (const hostile of [
    "$x$",
    "*b*",
    "`c`",
    "<img onerror=alert(1)>",
    "[a](javascript:x)",
    "# h",
    "- l",
    "1. l",
    "a | b",
    "&amp;",
    "==tea=={blue id=abcd1234}",
  ]) {
    it(hostile, () => {
      const box = shown(phraseFront(hostile, hostile));
      expect(box.querySelector("img, script, a, em, code, .katex, h1, ul, ol, table, mark")).toBeNull();
      expect(box.querySelector("strong")?.textContent).toBe(hostile);
      expect(box.querySelector("blockquote")?.textContent?.trim()).toBe(hostile);
    });
  }
  it("has no quotation without a sentence", () => {
    expect(phraseFront("a", "")).toBe("**a**");
  });
});
