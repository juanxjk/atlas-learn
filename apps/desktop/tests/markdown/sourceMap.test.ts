// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "$lib/markdown/markdown";
import { sourceOffset, sourceRange } from "$lib/markdown/sourceMap";

const dom = (source: string) => {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
};

const textNodes = (box: Node): Text[] => {
  const out: Text[] = [];
  const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) out.push(n as Text);
  return out;
};

/** The DOM point at a character offset of the box's text: a start belongs to the next node, an end to the previous. */
function point(box: Node, at: number, end: boolean): [Text, number] {
  let seen = 0;
  for (const node of textNodes(box)) {
    const len = node.data.length;
    if (end ? at <= seen + len : at < seen + len) return [node, at - seen];
    seen += len;
  }
  throw new Error(`no point at ${at}`);
}

/** A range over the `nth` occurrence of `text` in the rendered text. */
function select(box: HTMLElement, text: string, nth = 0): Range {
  const all = box.textContent ?? "";
  let at = -1;
  for (let k = 0; k <= nth; k++) {
    at = all.indexOf(text, at + 1);
    if (at < 0) throw new Error(`"${text}" #${nth} not rendered in ${JSON.stringify(all)}`);
  }
  const range = document.createRange();
  range.setStart(...point(box, at, false));
  range.setEnd(...point(box, at + text.length, true));
  return range;
}

/** What a selection of `text` in the rendered note covers in the source, or null. */
function pick(source: string, text: string, nth = 0): string | null {
  const box = dom(source);
  const r = sourceRange(box, source, select(box, text, nth));
  return r && source.slice(r.from, r.to);
}

function pickRange(source: string, text: string, nth = 0) {
  const box = dom(source);
  return sourceRange(box, source, select(box, text, nth));
}

describe("sourceRange: plain text", () => {
  it("maps a word of a paragraph", () => {
    expect(pick("The quick brown fox", "quick")).toBe("quick");
  });

  it("maps the whole paragraph", () => {
    expect(pick("The quick brown fox", "The quick brown fox")).toBe("The quick brown fox");
  });

  it("maps a repeated word to the occurrence selected", () => {
    const source = "cat and cat and cat";
    expect(pickRange(source, "cat", 0)).toEqual({ from: 0, to: 3 });
    expect(pickRange(source, "cat", 1)).toEqual({ from: 8, to: 11 });
    expect(pickRange(source, "cat", 2)).toEqual({ from: 16, to: 19 });
  });

  it("maps a repeated word across paragraphs", () => {
    const source = "one word\n\nanother word";
    expect(pickRange(source, "word", 1)).toEqual({ from: 18, to: 22 });
  });

  it("trims whitespace around the selection", () => {
    expect(pick("alpha beta gamma", " beta ")).toBe("beta");
  });

  it("returns null for a selection of only spaces", () => {
    expect(pick("alpha beta", " ")).toBeNull();
  });

  it("maps part of a word", () => {
    expect(pick("unbelievable", "believ")).toBe("believ");
  });
});

describe("sourceRange: emphasis", () => {
  it("maps text inside bold", () => {
    expect(pickRange("a **bold** b", "bold")).toEqual({ from: 4, to: 8 });
  });

  it("maps part of bold text", () => {
    expect(pick("a **boldly** b", "old")).toBe("old");
  });

  it("maps a selection that starts before bold and ends inside it", () => {
    expect(pick("a **bold** b", "a bo")).toBe("a **bo");
  });

  it("maps a selection across bold", () => {
    expect(pick("x a **bold** b y", "a bold b")).toBe("a **bold** b");
  });

  it("maps italic with stars and underscores", () => {
    expect(pick("an *italic* word", "italic")).toBe("italic");
    expect(pick("an _italic_ word", "talic w")).toBe("talic_ w");
  });

  it("maps strikethrough", () => {
    expect(pick("keep ~~gone~~ here", "gone")).toBe("gone");
  });

  it("maps nested bold and italic", () => {
    expect(pick("***both*** done", "both done")).toBe("both*** done");
  });

  it("maps a literal star that is not emphasis", () => {
    expect(pick("2 * 3 = 6", "3 = 6")).toBe("3 = 6");
  });
});

describe("sourceRange: blocks", () => {
  it("maps heading text without the hashes", () => {
    expect(pickRange("## Title here\n\nbody", "Title")).toEqual({ from: 3, to: 8 });
  });

  it("maps a heading with closing hashes", () => {
    expect(pick("# Head #\n\ntext", "Head")).toBe("Head");
  });

  it("maps a setext heading", () => {
    expect(pick("Big title\n=========\n\nnext", "title")).toBe("title");
  });

  it("maps bullet list items", () => {
    const source = "- first\n- second\n- third";
    expect(pickRange(source, "second")).toEqual({ from: 10, to: 16 });
  });

  it("maps a selection across list items", () => {
    expect(pick("- first\n- second", "first\nsecond")).toBe("first\n- second");
  });

  it("maps numbered list items", () => {
    expect(pick("1. one\n2. two\n10. ten", "ten")).toBe("ten");
  });

  it("maps a number at the start of a numbered item", () => {
    expect(pick("1. 2 apples\n2. 3 pears", "3 pears")).toBe("3 pears");
  });

  it("maps nested lists", () => {
    const source = "- outer\n  - inner one\n  - inner two\n- last";
    expect(pick(source, "inner two")).toBe("inner two");
    expect(pick(source, "last")).toBe("last");
  });

  it("maps a loose list", () => {
    expect(pick("- a\n\n- bee\n\n- c", "bee")).toBe("bee");
  });

  it("maps a task list item", () => {
    expect(pick("- [ ] todo item\n- [x] done item", "done")).toBe("done");
  });

  it("maps a blockquote, also across its lines", () => {
    const source = "> quoted text\n> second line";
    expect(pick(source, "quoted")).toBe("quoted");
    expect(pick(source, "text\nsecond")).toBe("text\n> second");
  });

  it("maps table cells", () => {
    const source = "| Name | Value |\n| --- | :---: |\n| apple | 10 |\n| pear | 20 |";
    expect(pick(source, "Value")).toBe("Value");
    expect(pick(source, "pear")).toBe("pear");
    expect(pickRange(source, "20")).toEqual({ from: source.indexOf("20"), to: source.indexOf("20") + 2 });
  });

  it("maps text after a horizontal rule", () => {
    expect(pick("above\n\n---\n\nbelow", "below")).toBe("below");
  });
});

describe("sourceRange: links, code and formulas", () => {
  it("maps link text but not the address", () => {
    const source = "see [the docs](https://e.test/docs) now";
    expect(pick(source, "the docs")).toBe("the docs");
    expect(pick(source, "https")).toBeNull();
  });

  it("maps text after a link", () => {
    const source = "see [docs](https://e.test) now and docs";
    expect(pickRange(source, "docs", 1)).toEqual({ from: source.lastIndexOf("docs"), to: source.length });
  });

  it("returns null inside inline code, exact around it", () => {
    const source = "run `npm test` first";
    expect(pick(source, "npm")).toBeNull();
    expect(pick(source, "first")).toBe("first");
    expect(pick(source, "run")).toBe("run");
  });

  it("does not confuse a word inside code with the same word outside", () => {
    const source = "`a b` b";
    expect(pickRange(source, "b", 1)).toEqual({ from: 6, to: 7 });
  });

  it("maps both ends of a selection across a code span", () => {
    expect(pick("run `x` now", "run x now")).toBe("run `x` now");
  });

  it("returns null inside a fenced code block, exact after it", () => {
    const source = "```js\nconst x = 1;\n```\n\nafter x";
    expect(pick(source, "const")).toBeNull();
    expect(pickRange(source, "x", 1)).toEqual({ from: source.length - 1, to: source.length });
  });

  it("returns null inside a formula, exact around it", () => {
    const source = "area $x^2$ of x";
    const box = dom(source);
    const katex = box.querySelector(".katex");
    expect(katex).not.toBeNull();
    const inner = textNodes(katex!)[0];
    expect(sourceOffset(box, source, inner, 0)).toBeNull();
    expect(pick(source, "of x")).toBe("of x");
    expect(pick(source, "area")).toBe("area");
  });

  it("returns null inside a display formula", () => {
    const source = "before\n\n$$\nx + y\n$$\n\nafter";
    const box = dom(source);
    const katex = box.querySelector(".katex");
    expect(sourceOffset(box, source, textNodes(katex!)[0], 0)).toBeNull();
    expect(pick(source, "after")).toBe("after");
  });

  it("keeps image descriptions out of the way", () => {
    const source = "an ![picture](p.png) here";
    expect(pick(source, "here")).toBe("here");
    expect(pick(source, "an")).toBe("an");
  });
});

describe("sourceRange: escapes and entities", () => {
  it("maps text around an entity and the entity as a whole", () => {
    const source = "salt &amp; pepper";
    expect(pick(source, "pepper")).toBe("pepper");
    expect(pick(source, "salt")).toBe("salt");
    expect(pick(source, "& pepper")).toBe("&amp; pepper");
  });

  it("maps an escaped star without splitting the escape", () => {
    const source = "a \\*not bold\\* b";
    expect(pick(source, "*not bold*")).toBe("\\*not bold\\*");
    expect(pick(source, "not")).toBe("not");
  });

  it("returns null between an escape and its character", () => {
    const source = "x\\*y";
    const box = dom(source);
    const text = textNodes(box)[0];
    expect(text.data).toBe("x*y");
    expect(sourceOffset(box, source, text, 1)).toBe(1);
    expect(sourceOffset(box, source, text, 2)).toBe(3);
  });

  it("shows raw HTML as text and maps it", () => {
    expect(pick("a <b>tag</b> here", "tag")).toBe("tag");
  });
});

describe("sourceRange: line breaks", () => {
  it("maps across a soft line break", () => {
    expect(pick("first line\nsecond line", "line\nsecond")).toBe("line\nsecond");
  });

  it("maps across a hard break with two spaces", () => {
    const source = "first line  \nsecond line";
    expect(pick(source, "second")).toBe("second");
    expect(pick(source, "line", 0)).toBe("line");
  });

  it("maps across a hard break with a backslash", () => {
    const source = "first\\\nsecond";
    expect(pick(source, "second")).toBe("second");
    expect(pick(source, "first")).toBe("first");
  });

  it("maps with Windows line endings", () => {
    const source = "# Title\r\n\r\nsome text\r\nmore text";
    expect(pick(source, "more")).toBe("more");
    expect(pick(source, "text\nmore")).toBe("text\r\nmore");
  });
});

describe("sourceRange: highlights and scripts", () => {
  it("maps text in and next to an existing highlight", () => {
    const source = "plain ==marked== plain";
    expect(pick(source, "marked")).toBe("marked");
    expect(pickRange(source, "plain", 1)).toEqual({ from: 17, to: 22 });
  });

  it("maps text after a highlight with attributes", () => {
    const source = 'a ==hot=={blue note="tea"} drink';
    expect(pick(source, "drink")).toBe("drink");
    expect(pick(source, "hot")).toBe("hot");
  });

  it("maps CJK text", () => {
    const source = "日本語の**文章**です。日本語";
    expect(pick(source, "文章")).toBe("文章");
    expect(pickRange(source, "日本語", 1)).toEqual({ from: source.length - 3, to: source.length });
  });

  it("maps emoji, which are two code units", () => {
    const source = "I 😀 love 🍕 pizza";
    expect(pick(source, "🍕 pizza")).toBe("🍕 pizza");
    expect(pick(source, "😀")).toBe("😀");
  });

  it("maps accented text", () => {
    expect(pick("Ação **rápida** é boa", "rápida é")).toBe("rápida** é");
  });
});

describe("sourceOffset", () => {
  it("maps text node boundaries", () => {
    const source = "a **bold** b";
    const box = dom(source);
    const [a, bold, b] = textNodes(box);
    expect(sourceOffset(box, source, a, 0)).toBe(0);
    expect(sourceOffset(box, source, a, 2)).toBe(2);
    expect(sourceOffset(box, source, bold, 0)).toBe(4);
    expect(sourceOffset(box, source, bold, 4)).toBe(8);
    expect(sourceOffset(box, source, b, 1)).toBe(11);
  });

  it("maps the end of a text node that is followed by code", () => {
    const source = "run `x` now";
    const box = dom(source);
    const [run] = textNodes(box);
    expect(sourceOffset(box, source, run, 4)).toBe(4);
  });

  it("maps the end of link text, and not the space added before the address", () => {
    const source = "[doc](u) x";
    const box = dom(source);
    const [text] = textNodes(box);
    expect(text.data).toBe("doc ");
    expect(sourceOffset(box, source, text, 3)).toBe(4);
    expect(sourceOffset(box, source, text, 4)).toBeNull();
  });

  it("maps element boundary points to the next text", () => {
    const source = "one\n\ntwo";
    const box = dom(source);
    const second = box.querySelectorAll("p")[1];
    expect(sourceOffset(box, source, second, 0)).toBe(5);
  });

  it("returns null for a point outside the box", () => {
    const source = "text";
    const box = dom(source);
    expect(sourceOffset(box, source, document.createTextNode("text"), 1)).toBeNull();
  });

  it("returns null when the box does not hold the source", () => {
    const box = dom("something else entirely");
    expect(sourceOffset(box, "different", textNodes(box)[0], 2)).toBeNull();
  });
});

describe("sourceRange: size", () => {
  it("maps a 200 KB note quickly", () => {
    const para = "Some **bold** words and a [link](https://e.test) with `code` and more text here.\n\n";
    const source = para.repeat(Math.ceil(200_000 / para.length));
    expect(source.length).toBeGreaterThanOrEqual(200_000);
    const box = dom(source);
    const range = select(box, "more text", 2000);
    const started = performance.now();
    const r = sourceRange(box, source, range);
    const took = performance.now() - started;
    expect(r).not.toBeNull();
    expect(source.slice(r!.from, r!.to)).toBe("more text");
    expect(r!.from).toBe(2000 * para.length + para.indexOf("more text"));
    expect(took).toBeLessThan(10_000);
  });
});

describe("sourceRange: never a wrong place", () => {
  it("maps a list item that starts with a dash exactly or not at all", () => {
    expect([null, "-a"]).toContain(pick("- -a b", "-a"));
    expect(pick("- -a b", "b")).toBe("b");
  });

  it("does not match text against a highlight's attributes", () => {
    const source = "x ==tea=={blue id=tea12345} tea";
    expect(pickRange(source, "tea", 0)).toEqual({ from: 4, to: 7 });
    expect(pickRange(source, "tea", 1)).toEqual({ from: source.length - 3, to: source.length });
  });

  it("does not match text against a link address", () => {
    const source = "[e](e) e";
    expect(pickRange(source, "e", 2)).toEqual({ from: 7, to: 8 });
  });

  it("maps the first item of a task list", () => {
    expect(pick("- [ ] todo item\n- [x] done item", "todo")).toBe("todo");
  });
});

describe("sourceRange: highlight notes are not Markdown", () => {
  it.each([
    'x ==a=={note="costs $5 or $10"} y',
    'x ==a=={note="run `npm` now"} y',
    'x ==a=={note="salt &amp; pepper"} y',
    'x ==a=={note="see [a](b)"} y',
  ])("maps the text around a highlight whose note looks like syntax: %s", (source) => {
    expect(pickRange(source, "a")).toEqual({ from: 4, to: 5 });
    expect(pickRange(source, "y")).toEqual({ from: source.length - 1, to: source.length });
    expect(pick(source, "x")).toBe("x");
  });
});

describe("sourceRange: selections as browsers make them", () => {
  it("maps a triple-click selection that ends at the start of the next paragraph", () => {
    const source = "one line\n\ntwo";
    const box = dom(source);
    const [first, second] = box.querySelectorAll("p");
    const range = document.createRange();
    range.setStart(first.firstChild!, 0);
    range.setEnd(second, 0);
    const r = sourceRange(box, source, range);
    expect(r && source.slice(r.from, r.to)).toBe("one line");
  });

  it("maps a selection that ends with a child index of a highlight", () => {
    const source = "a ==marked== b";
    const box = dom(source);
    const mark = box.querySelector("mark")!;
    const range = document.createRange();
    range.setStart(box.querySelector("p")!.firstChild!, 0);
    range.setEnd(mark, 1);
    const r = sourceRange(box, source, range);
    expect(r && source.slice(r.from, r.to)).toBe("a ==marked");
  });

  it("maps a selection that spans list items by element points", () => {
    const source = "- first\n- second\n- third";
    const box = dom(source);
    const ul = box.querySelector("ul")!;
    const items = box.querySelectorAll("li");
    const range = document.createRange();
    range.setStart(items[1], 0);
    range.setEnd(ul, ul.childNodes.length);
    const r = sourceRange(box, source, range);
    expect(r && source.slice(r.from, r.to)).toBe("second\n- third");
  });
});

describe("sourceRange: one huge block", () => {
  const item = (k: number) => `- item ${k} with **bold** and \`code\` text\n`;
  const list = Array.from({ length: 5000 }, (_, k) => item(k)).join("");

  it("maps inside a 200 KB list quickly", () => {
    expect(list.length).toBeGreaterThanOrEqual(200_000);
    const box = dom(list);
    const range = select(box, "item 4321 with");
    const started = performance.now();
    const r = sourceRange(box, list, range);
    expect(performance.now() - started).toBeLessThan(10_000);
    expect(r && list.slice(r.from, r.to)).toBe("item 4321 with");
  });

  it("gives up quickly on a 200 KB list that does not line up", () => {
    const source = list + "- ![a &amp; b](p.png) last\n";
    const box = dom(source);
    const range = select(box, "item 10 with");
    const started = performance.now();
    const r = sourceRange(box, source, range);
    expect(performance.now() - started).toBeLessThan(10_000);
    expect([null, "item 10 with"]).toContain(r && source.slice(r.from, r.to));
  });
});

describe("code blocks in lists and quotes, and the tools under code", () => {
  it("maps the text of a list or a quote that holds a code block", () => {
    expect(pick("- Use this:\n\n  ```lua\n  print(1)\n  ```\n\n- Then that one.", "Use")).toBe("Use");
    expect(pick("- Use this:\n\n  ```lua\n  print(1)\n  ```\n\n- Then that one.", "that one")).toBe("that one");
    expect(pick("> Quote this\n> ```js\n> x\n> ```\n> after", "after")).toBe("after");
    expect(pick("1. step\n\n    ~~~\n    code\n    ~~~\n\n2. two", "two")).toBe("two");
    // The code itself stays out of reach.
    expect(pick("- Use this:\n\n  ```lua\n  print(1)\n  ```", "print")).toBeNull();
  });

  /** The rendered note with the app's tools after each code block, as the note view draws them. */
  function withTools(source: string): HTMLElement {
    const box = dom(source);
    for (const pre of box.querySelectorAll("pre")) {
      const tools = document.createElement("div");
      tools.dataset.noteUi = "";
      tools.innerHTML = "<div><button>Run</button></div><section><pre>output text</pre></section>";
      pre.after(tools);
    }
    return box;
  }

  it("ignores the tools, at the top and inside a list, and refuses a point in them", () => {
    for (const source of [
      "Before text\n\n```lua\nprint(1)\n```\n\nAfter text",
      "- Before text\n\n  ```lua\n  print(1)\n  ```\n\n- After text",
    ]) {
      const box = withTools(source);
      const r = sourceRange(box, source, select(box, "After"));
      expect(r && source.slice(r.from, r.to), source).toBe("After");
      const across = document.createRange();
      across.setStart(...point(box, box.textContent!.indexOf("Before"), false));
      across.setEnd(...point(box, box.textContent!.indexOf("After") + 5, true));
      const both = sourceRange(box, source, across);
      expect(both && source.slice(both.from, both.to), source).toMatch(/^Before[\s\S]*After$/);
      const run = box.querySelector("button")!.firstChild as Text;
      expect(sourceOffset(box, source, run, 1), source).toBeNull();
      const output = box.querySelector("[data-note-ui] pre")!.firstChild as Text;
      expect(sourceOffset(box, source, output, 2), source).toBeNull();
    }
  });
});

describe("sourceRange: inline formulas are taken whole", () => {
  const source = "The area $x^2$ of x";
  /** A selection between two points: `[selector or text, offset]`. */
  const between = (md: string, ends: (box: HTMLElement) => [Node, number, Node, number]) => {
    const box = dom(md);
    const range = document.createRange();
    const [a, i, b, j] = ends(box);
    range.setStart(a, i);
    range.setEnd(b, j);
    const found = sourceRange(box, md, range);
    return found && md.slice(found.from, found.to);
  };
  const inside = (box: HTMLElement, nth = 0) => textNodes(box.querySelectorAll(".katex-html")[nth])[0];
  const text = (box: HTMLElement, start: string) => textNodes(box).find((n) => n.data.startsWith(start))!;

  it("from, to, across and inside a formula", () => {
    expect(between(source, (b) => [inside(b), 1, text(b, " of"), 3])).toBe("$x^2$ of");
    expect(between(source, (b) => [text(b, "The"), 4, inside(b), 1])).toBe("area $x^2$");
    expect(between(source, (b) => [inside(b), 0, inside(b), 1])).toBe("$x^2$");
    expect(between(source, (b) => [text(b, "The"), 0, text(b, " of"), 5])).toBe(source);
  });

  it("starts and ends on two formulas", () => {
    const md = "$a$ and $b$.";
    expect(between(md, (b) => [inside(b), 0, inside(b, 1), 1])).toBe("$a$ and $b$");
  });

  it("maps a block that is only a formula, and element ends around it", () => {
    for (const md of ["$a+b$", "- $a+b$", "| $a+b$ |\n| --- |\n| c |"]) {
      expect(
        between(md, (b) => [inside(b), 0, inside(b), 1]),
        md,
      ).toBe("$a+b$");
    }
    expect(between("$a+b$", (b) => [b.querySelector("p")!, 0, b.querySelector("p")!, 1])).toBe("$a+b$");
    expect(between("sum $a+b$\n\nnext", (b) => [b.querySelector("p")!, 0, b.querySelectorAll("p")[1], 0])).toBe(
      "sum $a+b$",
    );
  });

  it("takes the right one of two equal formulas, and a formula shown as source or as an error", () => {
    expect(between("$x$ then $x$", (b) => [inside(b, 1), 0, inside(b, 1), 1])).toBe("$x$");
    for (const md of ["a $\\def\\y{1}\\y$ b", "a $\\frac{$ b"]) {
      const box = dom(md);
      const el = box.querySelector("code, .katex-error")!;
      expect(
        between(md, (b) => [textNodes(b.querySelector("code, .katex-error")!)[0], 1, text(b, " b"), 2]),
        el.outerHTML,
      ).toBe(md.slice(2));
    }
  });

  it("takes inline code whole when the selection goes on past it, and refuses a start in a display formula", () => {
    expect(between("`ab` $x$", (b) => [textNodes(b.querySelector("code")!)[0], 1, inside(b), 1])).toBe("`ab` $x$");
    expect(between("$$y$$\n\nand $x$", (b) => [inside(b), 0, inside(b, 1), 1])).toBeNull();
  });
});

// The ends WebKit reports for a multi-click on a whole paragraph: the start of the next block, or past the note.
describe("sourceRange: a multi-click in WebKit", () => {
  const text = "A **bold** word ends here.";
  const around = {
    "a code block": "```py\nx = 1\n```",
    "a list": "- one",
    "a heading": "## Head",
    "a quote": "> quoted",
    "a table": "| a |\n| --- |\n| b |",
    "a formula": "$$\nx^2\n$$",
    "a video": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
  };
  /** The note inside the region that holds it, as in the app, with the paragraph to select. */
  function region(source: string, holds: string) {
    const outer = document.createElement("div");
    const box = outer.appendChild(dom(source));
    document.body.appendChild(outer);
    const p = [...box.querySelectorAll("p")].find((e) => e.textContent!.startsWith(holds))!;
    return { outer, box, p };
  }
  function selected(source: string, box: HTMLElement, range: Range) {
    const found = sourceRange(box, source, range);
    return found && source.slice(found.from, found.to);
  }
  const make = (a: Node, i: number, b: Node, j: number) => {
    const range = document.createRange();
    range.setStart(a, i);
    range.setEnd(b, j);
    return range;
  };

  for (const [name, block] of Object.entries(around)) {
    it(`maps a paragraph before ${name}, ended at its start`, () => {
      const source = `${text}\n\n${block}`;
      const { box, p } = region(source, "A ");
      const next = p.nextElementSibling!;
      const inner = next.querySelector("math mi") ?? next;
      expect(selected(source, box, make(p.firstChild!, 0, inner, 0))).toBe(text);
    });

    it(`maps the last paragraph after ${name}, ended past the note`, () => {
      const source = `${block}\n\n${text}`;
      const { outer, box, p } = region(source, "A ");
      expect(selected(source, box, make(p.firstChild!, 0, outer, outer.childNodes.length))).toBe(text);
    });
  }

  it("maps a paragraph that starts or ends with inline code", () => {
    for (const paragraph of ["Call it with `go`", "`go` calls it now.", "`go` calls `it`"]) {
      const source = `${paragraph}\n\n## Head`;
      const { box, p } = region(source, p0(paragraph));
      expect(selected(source, box, make(textNodes(p)[0], 0, box.querySelector("h2")!, 0)), paragraph).toBe(paragraph);
    }
  });

  it("still refuses a selection within one inline code, or into a code block", () => {
    const source = "run `npm test` now\n\n```\nx = 1\n```";
    const { box, p } = region(source, "run");
    const code = p.querySelector("code")!.firstChild!;
    expect(selected(source, box, make(code, 0, code, 3))).toBeNull();
    expect(selected(source, box, make(code, 0, p.lastChild!, 1))).toBeNull();
    expect(selected(source, box, make(p.firstChild!, 0, box.querySelector("pre code")!.firstChild!, 1))).toBeNull();
  });
});
const p0 = (markdown: string) => markdown.replaceAll("`", "").slice(0, 4);

describe("sourceRange: ends that can be placed stay", () => {
  it("keeps a drag that ends just past a link or a code block", () => {
    const link = "See [docs](https://x.com) for more";
    let box = dom(link);
    const texts = textNodes(box.querySelector("p")!);
    const range = document.createRange();
    range.setStart(texts[0], 0);
    range.setEnd(texts.at(-1)!, 1);
    expect(sourceRange(box, link, range)).toEqual({ from: 0, to: link.indexOf(")") + 1 });
    range.setStart(texts.at(-2)!, texts.at(-2)!.data.length);
    range.setEnd(texts.at(-1)!, 9);
    expect(sourceRange(box, link, range)).toEqual({ from: link.indexOf("for"), to: link.length });

    const fenced = "a b\n\n```\nx\n```\n\nc d";
    box = dom(fenced);
    const [a, c] = [...box.querySelectorAll("p")].map((p) => p.firstChild!);
    range.setStart(a, 0);
    range.setEnd(c, 0);
    expect(sourceRange(box, fenced, range)).toEqual({ from: 0, to: fenced.lastIndexOf("```") + 3 });
    range.setStart(a, 3);
    range.setEnd(c, 3);
    expect(sourceRange(box, fenced, range)).toEqual({ from: fenced.indexOf("```"), to: fenced.length });
  });
});
