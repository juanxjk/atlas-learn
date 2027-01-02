// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { MAX_HIGHLIGHT, highlightBlocks } from "$lib/markdown/highlight";
import { render } from "$lib/markdown/markdown";

async function show(source: string) {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  await highlightBlocks(box);
  return box;
}
const fence = (lang: string, code: string) => "```" + lang + "\n" + code + "\n```";

describe("code blocks", () => {
  it("highlights known languages without changing the text", async () => {
    const code = "fn main() {\n    let x = 1;\n}";
    const box = await show(fence("rust", code));
    expect(box.querySelector(".tok-keyword")?.textContent).toBe("fn");
    expect(box.querySelector("code")?.textContent?.trimEnd()).toBe(code);
  });

  it("keeps hostile code and language names as text", async () => {
    const attack = '<script>alert(1)</script><img src=x onerror=alert(1)> "$x$"';
    for (const lang of ["rust", "html", "nope", '"><img src=x onerror=alert(1)>', ""]) {
      const box = await show(fence(lang, attack));
      expect(box.querySelector("script, img, [onerror], .katex"), lang).toBeNull();
      expect(box.querySelector("code")?.textContent, lang).toContain(attack);
    }
  });

  it("leaves unknown languages and very large blocks plain", async () => {
    expect((await show(fence("nope", "fn x"))).querySelector("span")).toBeNull();
    const large = "let a = 1;\n".repeat(MAX_HIGHLIGHT / 10);
    expect((await show(fence("rust", large))).querySelector("span")).toBeNull();
  });
});
