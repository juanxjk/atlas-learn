// @vitest-environment jsdom
import { Marked } from "marked";
import { describe, expect, it, vi } from "vitest";
import { type Edit, erase, paint, paintWords } from "$lib/highlights/highlightEdits";
import { parseMarkers } from "$lib/markdown/highlightSyntax";
import { render } from "$lib/markdown/markdown";

const drawn = (s: string) => Object.assign(document.createElement("div"), { innerHTML: render(s) });
const text = (s: string) => drawn(s).textContent;
/** Each character shown that is no space, with the formatting it is in: an element split in two is still the same. */
function looks(s: string): string {
  const walker = document.createTreeWalker(drawn(s), NodeFilter.SHOW_TEXT);
  let out = "";
  for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
    const format = ["strong", "em", "del"].filter((tag) => n.parentElement!.closest(tag)).join(",");
    for (const c of n.data) if (/\S/.test(c)) out += `${c}${format};`;
  }
  return out;
}
/** What each highlight covers on screen, by its number. */
const covered = (body: string) => {
  const box = drawn(body);
  return parseMarkers(body).map((_, i) =>
    [...box.querySelectorAll(`mark[data-i="${i}"]`)].map((e) => e.textContent).join(""),
  );
};
const done = (source: string, edit: Edit) => {
  if (!edit.ok) throw new Error(edit.reason);
  expect(text(edit.body)).toBe(text(source));
  expect(looks(edit.body)).toBe(looks(source));
  for (const shown of covered(edit.body)) expect(shown.trim()).not.toBe("");
  return edit;
};
const between = (source: string, first: string, last: string) =>
  paint(source, source.indexOf(first), source.indexOf(last) + last.length);
const squashed = (parts: string[]) => parts.join("").replace(/\s/g, "");

describe("a selection across formatting is highlighted whole", () => {
  it.each([
    ["**big bold** text here", "bold", "text", "boldtext"],
    ["*one two* three", "two", "three", "twothree"],
    ["~~old price~~ new one", "price", "new", "pricenew"],
    ["a **b c** d **e f** g", "c", "e", "cde"],
    ["_x y_ z", "y", "z", "yz"],
    ["**Note:** see **this now** please", "see", "this", "seethis"],
    ["> **big\n> bold** text", "bold", "text", "boldtext"],
    ["- **big bold** text\n- *more here* now", "bold", "more", "boldtextmore"],
    ["| **a b** c | d |\n|---|---|\n| e | f |", "b", "c", "bc"],
  ])("in %j", (source, first, last, expected) => {
    const edit = done(source, between(source, first, last));
    expect(squashed(covered(edit.body))).toBe(expected);
  });

  it("when the eraser leaves part of a highlight inside it", () => {
    for (const source of ["==**big bold** text==", "==**Link:** see (tea) **now.** ok=="]) {
      for (let from = 2; from < source.length - 3; from++) {
        const edit = erase(source, from, from + 1);
        if (edit.ok) done(source, edit);
      }
    }
  });
});

describe("a time is held whole", () => {
  it.each([
    ["see [1:30] the part", "see", "1:", "see[1:30]"],
    ["see [1:30]text here", "see", "[1", "see[1:30]text"],
    ["a **at [1:30]** b", "at", "30", "at[1:30]"],
    ["go [1:30]: now", "30", "now", "[1:30]:now"],
  ])("in %j", (source, first, last, expected) => {
    expect(squashed(covered(done(source, between(source, first, last)).body))).toBe(expected);
  });

  it("by the eraser too", () => {
    const body = "==see [1:30] now==";
    const edit = done(body, erase(body, body.indexOf("30"), body.indexOf("30") + 2));
    expect(covered(edit.body)).toEqual(["see", "now"]);
  });
});

describe("what a marker cannot hold is left out", () => {
  it.each([
    ["write to <a@b.com> now", "a@b", "writeto"],
    ["www.example.com is here", "here", "ishere"],
  ])("of %j", (source, last, expected) => {
    expect(squashed(covered(done(source, between(source, source[0], last)).body))).toBe(expected);
  });

  it("is still refused when nothing else was selected", () => {
    for (const source of ["<a@b.com>", "www.example.com"]) expect(paint(source, 0, source.length).ok).toBe(false);
  });

  it("is said when the rest of the selection is highlighted", () => {
    const source = "**Note.**, see (tea)**Link:** now\n\nand this line";
    const edit = done(source, paint(source, source.indexOf(", see"), source.length));
    expect(edit.partial).toBe(true);
    expect(covered(edit.body)).toContain("and this line");
  });

  it("word by word, leaving out only the words that cannot be", () => {
    const source = "tea www.example.com cup";
    let n = 0;
    const edit = paintWords(source, 0, source.length, "", () => `word000${n++}`);
    expect(done(source, edit).body).toContain("==tea==");
  });
});

describe("a long line of unclosed marks", () => {
  // Markdown itself reads such a line in quadratic time; an edit reads it once, not once for every check.
  it.each(["**a* ", "a_"])(
    "of %j is painted in about the time it takes to show it",
    (unit) => {
      const line = unit.repeat(Math.ceil(19_000 / unit.length)).slice(0, 19_000);
      const lexer = vi.spyOn(Marked.prototype, "lexer");
      let shown = Infinity;
      let painted = Infinity;
      // A slow or busy machine gets more tries at the same limit: the best times count. Each is a new line, read anew.
      for (let run = 0; run < 4 && !(painted < shown * 3 + 500); run++) {
        const source = `${line} end${run}`;
        let start = performance.now();
        render(source);
        shown = Math.min(shown, performance.now() - start);
        lexer.mockClear();
        start = performance.now();
        const edit = paint(source, line.length + 1, source.length);
        if (edit.ok) render(edit.body);
        painted = Math.min(painted, performance.now() - start);
        // Only the painted line is new, and it is read once however many checks look at it.
        expect(lexer).toHaveBeenCalledTimes(1);
      }
      lexer.mockRestore();
      expect(painted).toBeLessThan(shown * 3 + 500);
    },
    120_000,
  );
});

describe("the edit beside formatting that starts or ends with punctuation", () => {
  const words = "continue into";
  const take = (source: string) => [source.indexOf(words), source.indexOf(words) + words.length] as const;

  it.each([
    ["**bold words (see this)**", "The "],
    ["**bold words see this.**", "The "],
    ["*bold words (see this)*", "The "],
    ["__bold words (see this)__", "The "],
    ["~~bold words (see this)~~", "The "],
    ["***bold words (see this)***", "The "],
    ["**bold words (see this)**", ""],
  ])("erases and repaints after %j", (marked, before) => {
    const source = `==${before}${marked} continue into plain text here.==`;
    const rest = `${before}${marked.replace(/[*_~]/g, "")}`.replace(/\s/g, "");

    const erased = done(source, erase(source, ...take(source)));
    expect(squashed(covered(erased.body))).toBe(`${rest}plaintexthere.`);

    const painted = done(source, paint(source, ...take(source), "green"));
    expect(squashed(covered(painted.body))).toBe(`${rest}continueintoplaintexthere.`);
    expect(parseMarkers(painted.body).filter((m) => m.color === "green")).toHaveLength(1);
  });

  it.each(["**(see this) bold**", "*(see this) bold*", "**(see this)**"])("erases before %j", (marked) => {
    const source = `==continue into ${marked} words.==`;
    const shown = `${marked.replace(/[*]/g, "")}words.`.replace(/\s/g, "");
    expect(squashed(covered(done(source, erase(source, ...take(source))).body))).toBe(shown);
    expect(squashed(covered(done(source, paint(source, ...take(source), "green")).body))).toBe(`continueinto${shown}`);
  });

  it("keeps the note's id on the first piece and copies it to the other", () => {
    const source = "==The **bold words (see this)** continue into plain text here.=={green id=abcd}";
    const edit = done(source, erase(source, ...take(source)));
    const [first, second] = parseMarkers(edit.body);
    expect(first.id).toBe("abcd");
    expect(edit.copies).toEqual([{ from: "abcd", to: second.id }]);
  });
});

describe("found by the review", () => {
  it.each(["tea __$x$ cup__ x", "__~~old~~ new__ text"])("highlights no marks alone word by word in %j", (source) => {
    let n = 0;
    const edit = paintWords(source, 0, source.length, "", () => `word000${n++}`);
    if (edit.ok) done(source, edit);
  });

  it.each(["==**tea**=={id=aaaa} x", "==~~tea~~=={id=aaaa} x", "==**tea:**=={id=aaaa} x"])(
    "keeps the id when painting inside %j",
    (body) => {
      const from = body.indexOf("tea");
      const edit = paint(body, from, from + (body.includes("tea:") ? 4 : 3), "green", new Set(["aaaa"]));
      expect(edit.ok && edit.body).toContain("id=aaaa");
    },
  );

  it.each([
    ["**big\r\nbold** text", "bold", "text", "boldtext"],
    ["**big bold** text\r\nmore\r\n\r\n**big bold** text", "bold** text", "text", "boldtext"],
    ["| a |\n|---|\n| **a \\| big b** c |", "big", "c", "bigbc"],
    ["**Note: _read this_** now please", "this", "now", "thisnow"],
    ["*see _this book_*, then go", "book", "then", "book"],
  ])("shows the whole highlight in %j", (source, first, last, expected) => {
    const from = source.lastIndexOf(first);
    const edit = done(source, paint(source, from, source.lastIndexOf(last) + last.length));
    expect(squashed(covered(edit.body))).toBe(expected);
  });

  it("highlights the words of lines that start with a time", () => {
    const source = "[0:10] The cell divides\n".repeat(12);
    let n = 0;
    const edit = paintWords(source, 0, source.length, "", () => `word00${n++}`);
    expect(edit.ok && edit.count).toBe(36);
  });

  it("says when an address was left out", () => {
    const source = "Read this:\n\nwww.example.com\n\nand that";
    expect(done(source, paint(source, 0, source.length)).partial).toBe(true);
  });

  it("still highlights a mark that is text", () => {
    const source = "5 * 3";
    done(source, paint(source, 2, 3));
  });
});

describe("a selection that runs past formatting ending in punctuation", () => {
  it.each([
    ["Read **(the main page)** www.site.com first", "main", ".com", "mainpage)"],
    ["Read **(the main page)** www.site.com first", "main", "first", "mainpage)first"],
    ["Read _x y_ www.site.com first", "y", "first", "yfirst"],
    ["Read **big *bold*** **x y**", "big", "x y", "bigboldxy"],
  ])("in %j from %j to %j", (source, first, last, expected) => {
    expect(squashed(covered(done(source, between(source, first, last)).body))).toBe(expected);
  });
});
