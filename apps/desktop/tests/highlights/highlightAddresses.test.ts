// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { paint, paintEvery } from "$lib/highlights/highlightEdits";
import { render } from "$lib/markdown/markdown";
import { parseMarkers } from "$lib/markdown/highlightSyntax";

const whole = (body: string) => paint(body, 0, body.length);
const body = (edit: ReturnType<typeof paint>) => (edit.ok ? edit.body : edit.reason);
/** The addresses a reader can follow or see as links, and how many highlights are drawn. */
function drawn(source: string) {
  const root = document.createElement("div");
  root.innerHTML = render(source);
  return {
    links: [...root.querySelectorAll(".md-href")].map((e) => e.textContent),
    marks: root.querySelectorAll("mark").length,
  };
}

describe("highlighting next to addresses", () => {
  it.each([
    ["(https://a.com) now", "(https://a.com) ==now=="],
    ["see (https://a.com) now", "==see== (https://a.com) ==now=="],
    ['see "https://a.com" now', '==see== "https://a.com" ==now=='],
    ["see **(https://a.com) now**", "==see== **(https://a.com) ==now**=="],
    ["see (https://a.com). Then", "==see== (https://a.com). ==Then=="],
    ["(see https://a.com), now", "==(see== https://a.com), ==now=="],
    ["https://a.com/x), now", "https://a.com/x), ==now=="],
    ["https://w.org/A_(b)<br>now", "https://w.org/A_(b)<br>==now=="],
    ["https://a.com<br>now", "https://a.com<br>==now=="],
    ["x https://a.com/(tea) tea", "==x== https://a.com/(tea) ==tea=="],
    ['<a href="https://a.com">tea</a>', '<a href="https://a.com">==tea</a>=='],
    ["[https://a.com](https://b.com), tea", null],
    ["<https://a.com>, tea", null],
  ])("paints all of %j", (source, expected) => {
    const edit = whole(source);
    expect(edit.ok).toBe(true);
    if (expected) expect(body(edit)).toBe(expected);
    else expect(body(edit)).toContain("tea==");
  });

  it.each([
    "x https://a.com/(tea) tea",
    "x https://a.com/a)tea tea",
    "[x](https://a.com/a_(b_(tea))) tea",
    "[x](https://a.com/a_(b_(c_(tea)))) tea",
    '[x](https://a.com/tea "a) tea") tea',
    "[x](<https://a.com/a tea>) tea",
  ])("leaves the address of %j alone when every word is highlighted", (source) => {
    const edit = paintEvery(source, "tea");
    expect(body(edit)).toBe(source.replace(/tea$/, "==tea=="));
  });

  it("draws the same text around a tag with an address", () => {
    const source = '<a href="https://a.com">tea</a>';
    const text = (s: string) => Object.assign(document.createElement("div"), { innerHTML: render(s) }).textContent;
    expect(text(body(whole(source)))).toBe(text(source));
  });

  it("does not take a stray `<` for a tag", () => {
    const source = "if a <b, see https://a.com, then tea and c> d";
    expect(body(paintEvery(source, "tea"))).toBe(source.replace("tea", "==tea=="));
    expect(body(whole(source))).toContain("then tea and c>");
    expect(body(whole(source))).toMatch(/==[^=]*then tea and c>/);
  });

  it.each(["(https://a.com/[docs](http://u.v)), now", "see https://a.com/[docs](http://u.v), now"])(
    "puts no marker in the address of %j",
    (source) => {
      const edit = whole(source);
      expect(edit.ok).toBe(true);
      expect(drawn(body(edit)).links).toEqual(drawn(source).links);
      expect(body(edit)).toContain("), ==now==");
    },
  );

  it("keeps the link as it was drawn", () => {
    for (const source of [
      "(https://a.com) now",
      "https://a.com/x), now",
      "https://w.org/A_(b) now",
      "[x](https://a.com/a_(b_(c))) now",
    ]) {
      const edit = whole(source);
      expect(edit.ok).toBe(true);
      const after = drawn(body(edit));
      expect(after.links).toEqual(drawn(source).links);
      expect(after.marks).toBeGreaterThan(0);
    }
  });

  it.each([
    ["[x](u/a_() ==tea==)", 1],
    ["[x](u) ==tea==)", 1],
    ["[x](u ==tea==)", 1],
    ["[x](u ) ==tea==)", 1],
    ['[x](u "==tea==)") ', 0],
    ["[x](u '==tea==') ", 0],
    ["[x](<a ==tea==>) ", 0],
    ["[x](a_(b_(c_==tea==))) ", 0],
    ["[x](a_(==tea==) ", 0],
    ["](==tea==", 1],
  ] as const)("reads %j with %i highlight", (source, count) => {
    expect(parseMarkers(source)).toHaveLength(count);
  });

  it.each(["](", "](<", '](a "', "](a (", "](a ", "](   ", "](\\"])("reads %j repeated quickly", (unit) => {
    const long = (unit.repeat(Math.ceil(200_000 / unit.length)).slice(0, 199_990) + " ==a==").padEnd(200_000, " ");
    const start = performance.now();
    parseMarkers(long);
    expect(performance.now() - start).toBeLessThan(2000);
  });

  it("highlights every word of a line full of addresses quickly", () => {
    const long = "tea https://a.com/(x) ".repeat(900);
    const start = performance.now();
    expect(paintEvery(long, "tea").ok).toBe(true);
    expect(performance.now() - start).toBeLessThan(1500);
  });

  const shownText = (s: string) => Object.assign(document.createElement("div"), { innerHTML: render(s) }).textContent;

  it.each([
    ["詳細はhttps://a.com", "==詳細は==https://a.com"],
    ["看https://a.com", "==看==https://a.com"],
    ["詳しくはHTTP://a.com を", "==詳しくは==HTTP://a.com ==を=="],
    ["**詳細は**https://a.com", "==**詳細は**==https://a.com"],
    ["**Link:**https://a.com now", "==**Link:**==https://a.com ==now=="],
    ["**詳細：**https://a.com", "==**詳細：**==https://a.com"],
    ["**Link:** https://a.com now", "**==Link:==** https://a.com ==now=="],
    ["see **Link:** https://a.com", "==see== **==Link:==** https://a.com"],
    ["a **(x)** https://a.com", "==a== **==(x)==** https://a.com"],
    ["_**Note.**_ https://a.com", "_**==Note.==**_ https://a.com"],
    ["a <b x= https://a.com now", "==a <b== x= https://a.com ==now=="],
    ["a <b x = https://a.com now", "==a <b x== = https://a.com ==now=="],
    ['a <b, x="1" y = https://a.com, z> d', '==a <b, x="1" y== = https://a.com, ==z> d=='],
    ["tea= https://a.com now", "tea= https://a.com ==now=="],
    ["詳細は**https://a.com**", "==詳細は==**https://a.com**"],
    ["Link:**https://a.com** now", "==Link:==**https://a.com** ==now=="],
    ["**tea** and **Link:** https://a.com", "==**tea** and== **==Link:==** https://a.com"],
    ["*(a)* and *(b)* https://a.com", "*==(a)==* ==and== *==(b)==* https://a.com"],
  ])("paints %j without changing the text shown", (source, expected) => {
    const edit = whole(source);
    expect(body(edit)).toBe(expected);
    expect(shownText(body(edit))).toBe(shownText(source));
  });

  it.each(["[ https://a.com/[docs](http://u.v), now", "x [a https://a.com/[docs](http://u.v)), now"])(
    "puts no marker in the address of %j, after a `[` left open",
    (source) => {
      const edit = whole(source);
      expect(edit.ok).toBe(true);
      expect(drawn(body(edit)).links).toEqual(drawn(source).links);
      expect(body(edit)).toContain("), ==now==");
    },
  );

  it.each([
    ["詳細= https://a.com", 0, 14],
    ["a=詳細", 2, 4],
    ["x=-5", 2, 4],
  ])("never highlights part of a word against a `=` (%j)", (source, from, to) => {
    expect(body(paint(source, from, to))).toBe("none");
  });

  it.each(["*(a)* ", "*(a ", "**x:** ", "a)** "])("paints a long line of %j quickly", (unit) => {
    const long = unit.repeat(Math.floor(19_000 / unit.length));
    const start = performance.now();
    whole(long);
    expect(performance.now() - start).toBeLessThan(1500);
  });

  it("still reads a link label that holds brackets of its own", () => {
    const edit = whole("[https://a.com/a[1]](u) tea");
    expect(edit.ok).toBe(true);
    expect(body(edit)).toContain("tea==");
  });
});
