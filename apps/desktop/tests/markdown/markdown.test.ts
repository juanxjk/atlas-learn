// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "$lib/markdown/markdown";

const dom = (source: string) => {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
};

describe("render", () => {
  it("never produces active or remote content", () => {
    const box = dom(
      '<img src=x onerror=alert(1)> <script>alert(1)</script> ![a](https://e.test/p.png) [b](javascript:alert(1)) $\\href{javascript:alert(1)}{c}$ <iframe src="https://e.test">',
    );
    expect(box.querySelector("img, script, iframe, a, [onerror], [href], [src]")).toBeNull();
  });

  it("renders formulas and Markdown", () => {
    expect(dom("Solve $x_1 + x_2$ **now**").querySelector(".katex")).not.toBeNull();
    expect(dom("$$\\frac{1}{2}$$").querySelector(".katex-display")).not.toBeNull();
    expect(dom("**now**").querySelector("strong")?.textContent).toBe("now");
  });

  it("renders formulas wherever they sit in a line", () => {
    for (const source of ["$-3$", "What is $x^3$?", "$x = \\frac{4}{3}$", "Solve $2x$ or $3x$."]) {
      const box = dom(source);
      expect(box.querySelectorAll(".katex").length, source).toBeGreaterThan(0);
      box.querySelectorAll(".katex").forEach((k) => k.remove());
      expect(box.textContent, source).not.toContain("$");
    }
  });

  it("leaves dollar signs in code alone", () => {
    expect(dom("`$PATH$`").querySelector("code")?.textContent).toBe("$PATH$");
  });

  it("cannot be made to hang or break by crafted formulas or nesting", () => {
    const big = "x".repeat(500);
    const calls = "\\a".repeat(900);
    const attacks = [
      `$\\def\\a{${big}}${calls}$`,
      `$$\\gdef\\a{${big}}${calls}$$`,
      `$\\newcommand{\\a}{${big}}${calls}$`,
      `$${"{".repeat(2000)}${"}".repeat(2000)}$`,
      `$${"\\sqrt{".repeat(900)}x${"}".repeat(900)}$`,
      `$${"x+".repeat(5000)}x$`,
      "> ".repeat(5000) + "deep",
    ];
    for (const source of attacks) {
      const started = performance.now();
      expect(() => render(source), source.slice(0, 40)).not.toThrow();
      expect(performance.now() - started, source.slice(0, 40)).toBeLessThan(1500);
    }
  });

  it("still renders ordinary formulas that look like macro names", () => {
    expect(dom("$\\lim_{x \\to 0} \\delta x$").querySelector(".katex")).not.toBeNull();
    expect(dom("$\\definitely$").textContent).toBeTruthy();
  });
});

describe("highlight markers", () => {
  const html = (source: string) => {
    const box = document.createElement("div");
    box.innerHTML = render(source);
    return box;
  };

  it("renders a marker as a mark with its color, and the id of its note", () => {
    const box = html("A ==cup of tea=={blue id=abcd1234} please. ==Plain==");
    const [first, second] = [...box.querySelectorAll("mark")];
    expect(first.textContent).toBe("cup of tea");
    expect(first.getAttribute("data-color")).toBe("blue");
    // The note itself is not in the text: only its key is. The badge is up to the page, which knows if the note exists.
    expect(first.getAttribute("data-id")).toBe("abcd1234");
    expect(first.hasAttribute("data-note")).toBe(false);
    expect(first.hasAttribute("data-note-text")).toBe(false);
    expect(first.getAttribute("data-i")).toBe("0");
    expect(second.textContent).toBe("Plain");
    expect(second.hasAttribute("data-color")).toBe(false);
    expect(second.getAttribute("data-i")).toBe("1");
    // The attribute block is not shown.
    expect(box.textContent).not.toContain("{");
  });

  it("keeps the Markdown inside a marker, in one mark", () => {
    const box = html("==**Anna:** A *cup* of tea==");
    expect(box.querySelectorAll("mark").length).toBe(1);
    expect(box.querySelector("mark strong")?.textContent).toBe("Anna:");
    expect(box.querySelector("mark")?.textContent).toBe("Anna: A cup of tea");
  });

  it("works in lists, tables, headings and quotes", () => {
    const box = html("# ==Head==\n\n- ==item==\n\n> ==quote==\n\n| a | b |\n|---|---|\n| ==x== | y |");
    expect([...box.querySelectorAll("mark")].map((m) => m.textContent)).toEqual(["Head", "item", "quote", "x"]);
  });

  it("leaves equals signs that are not highlights, code and formulas alone", () => {
    const box = html("x == y and `==c==` and $a==b$\n\n```\n==d==\n```");
    expect(box.querySelectorAll("mark").length).toBe(0);
    expect(box.textContent).toContain("x == y");
    expect(box.textContent).toContain("==c==");
    expect(box.textContent).toContain("==d==");
  });

  it("is inert with hostile text in the note or elsewhere", () => {
    const box = html(
      '==a=={blue id=abcd1234 note="<script>alert(1)</script>"} ==b=={id=<img>} ==<img src=x onerror=alert(1)>== [x](javascript:alert(1))',
    );
    expect(box.querySelector("script, img, a")).toBeNull();
    const names = [...box.querySelectorAll("mark")].flatMap((m) => [...m.attributes].map((a) => a.name));
    expect(names.every((n) => ["class", "data-i", "data-color", "data-note", "data-id"].includes(n))).toBe(true);
    expect(box.innerHTML).not.toMatch(/<[^>]+ on\w+=/i);
    // A block with a note in it is not valid any more: it shows as text, and the marker has no id.
    expect(box.querySelector("mark")?.hasAttribute("data-id")).toBe(false);
  });

  it("cannot be spoofed with the private placeholder characters", () => {
    const box = html("0 text  ==real==");
    expect([...box.querySelectorAll("mark")].map((m) => m.textContent)).toEqual(["real"]);
    expect(box.innerHTML).not.toMatch(/[-]/);
  });

  it("renders overlapping Markdown that does not nest without breaking the page", () => {
    const box = html("==a **b== c**");
    expect(box.textContent).toContain("a b c");
    expect(box.querySelector("script")).toBeNull();
  });
});

describe("a YouTube link alone on its line", () => {
  const id = "abcDEF_12-x";
  const link = `https://www.youtube.com/watch?v=${id}`;

  it("is marked as a video, with the link kept as its text", () => {
    const html = render(`Before\n\n${link}\n\nAfter`);
    expect(html).toContain(`<div class="md-video" data-site="youtube" data-video="${id}"><p>${link}</p></div>`);
  });

  it("makes one block for each such line, with notes between", () => {
    const html = render(`${link}\n\nnote\n\nhttps://youtu.be/${id}\n`);
    expect(html.match(/class="md-video"/g)).toHaveLength(2);
  });

  it("also works right after a line of text", () => {
    expect(render(`Watch this:\n${link}`)).toContain('class="md-video"');
  });

  it("stays text in a sentence, code or when it is not one video", () => {
    for (const source of [
      `See ${link} now`,
      `${link} is good`,
      "`" + link + "`",
      "```\n" + link + "\n```",
      "https://www.youtube.com/@channel",
      "https://example.com/watch?v=abcDEF_12-x",
      `[a](${link})`,
    ]) {
      expect(render(source), source).not.toContain("md-video");
    }
  });

  it("marks the other sites, with the hash of an unlisted Vimeo video", () => {
    expect(render("https://vimeo.com/76979871/abcdef1234")).toContain(
      'data-site="vimeo" data-video="76979871" data-hash="abcdef1234"',
    );
    expect(render("https://www.dailymotion.com/video/x8abc12")).toContain(
      'data-site="dailymotion" data-video="x8abc12"',
    );
    expect(render("https://rumble.com/embed/v5abc12/")).toContain('data-site="rumble" data-video="v5abc12"');
    expect(render("https://rumble.com/v5abc12-a-title.html")).toContain(
      'data-site="rumble" data-video="v5abc12" data-page="1"',
    );
  });

  it("does not break ordinary links or text that merely sits next to one", () => {
    expect(render("<https://example.com> is good")).not.toContain("<br");
    expect(render("(https://example.com) note")).not.toContain("<br");
    expect(render(`x${link}`)).not.toContain("md-video");
    expect(render(`${link}x y`)).not.toContain("md-video");
  });

  it("is also a video as the whole of a list item", () => {
    expect(render(`- ${link}`)).toContain('class="md-video"');
  });

  it("never lets the text carry markup", () => {
    expect(render(`https://youtu.be/${id}?"><img src=x onerror=alert(1)>`)).not.toContain("<img");
  });
});
