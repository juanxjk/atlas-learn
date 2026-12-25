// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { changeMarker, colorMarkers, paint, paintEvery, paintWords, removeMarkers } from "./highlightEdits";
import { render } from "./markdown";

const whole = (s: string) => paint(s, 0, s.length);
const drawn = (s: string) => Object.assign(document.createElement("div"), { innerHTML: render(s) });
const text = (s: string) => drawn(s).textContent;
const formatting = (s: string) => [...drawn(s).querySelectorAll("strong,em,del")].map((e) => `${e.tagName}:${e.textContent}`).join("|");
const marked = (s: string) => [...drawn(s).querySelectorAll("mark")].map((e) => e.textContent).join("|");

describe("painting keeps what is shown", () => {
  it.each([
    ["see \\*note\\*", ["see \\*note\\*"]],
    ["snake\\_case\\_", ["snake\\_case\\_"]],
    ["Price: 5\\*, note \\*see below\\*", null],
    ["Use \\*args and \\*\\*kwargs\\*\\*", null],
    ["tea\\https://a.com now", null],
    ["see ~~注意~~は~~https://a.com~~", null],
    ["~~旧~~：~~https://a.com~~ 新版", null],
    ["x, ~~-https://a.com~~ y", null],
    ["**a** b,**https://a.com** y", null],
    ["**注意**、これは**「重要」**", null],
    ["*a*, b*(c)*", null],
    ["_a_ x_(b)_", null],
    ["**A**は**「B」**、**C**は**「D」**", null],
    ["==tea==https://a.com now", null],
    ["(==tea==https://a.com)", null],
    ["_(x)_https://a.com/x_(y) now", null],
    ["see [**Docs.**](u) now", null],
    ["[**Link:**](u)", null],
    ["f(*x*) = *a*b*(c)*", null],
    ["**`npm`:**https://a.com tea", null],
    ["**Use `npm`.**https://a.com tea", null],
    ['<img src="https://a.com/x.png" alt="a > b"> tea', null],
    ['<a href="https://a.com" title="a > b">tea</a> now', null],
    ["[https://a.com/\\[x](u)詳細", null],
  ] as const)("in %j", (source, expected) => {
    const edit = whole(source);
    if (!edit.ok) {
      expect(edit.reason).toBe("none");
      return;
    }
    expect(text(edit.body)).toBe(text(source));
    expect(formatting(edit.body)).toBe(formatting(source));
    if (expected) expect(marked(edit.body)).not.toBe("");
  });
});

describe("an edit that would change formatting is refused", () => {
  const source = "**Note.**, see (tea)**Link:** now";
  const from = source.indexOf(", see");

  it("when the part with the comma is painted", () => {
    const to = source.indexOf(" now");
    for (const color of ["", "green"] as const) expect(paint(source, from, to, color)).toEqual({ ok: false, reason: "invalid" });
  });

  it("but not the whole of it, which keeps it", () => {
    const edit = whole(source);
    expect(edit.ok && formatting(edit.body)).toBe(formatting(source));
  });

  it("still takes off highlights of a note that already changes it", () => {
    const damaged = "**Note.**==, see (tea)==**==Link:==** now";
    const edit = removeMarkers(damaged, [0, 1]);
    expect(edit.ok && edit.body).toBe(source);
    expect(changeMarker(damaged, 0, { color: "blue" }).ok).toBe(true);
  });
});

describe("a highlight with a color against a `=`", () => {
  it.each([
    ["x=5", 0, 1, "==x=={green}=5"],
    ["word= 5", 0, 4, "==word=={green}= 5"],
    ["x=5", 2, 3, "none"],
    ["a=b=c", 0, 1, "==a=={green}=b=c"],
  ])("paints %j from %i to %i", (source, from, to, expected) => {
    const edit = paint(source, from, to, "green");
    expect(edit.ok ? edit.body : edit.reason).toBe(expected);
    if (edit.ok) expect(text(edit.body)).toBe(text(source));
  });

  it("is not written with no attribute block", () => {
    expect(paint("x=5", 0, 1)).toEqual({ ok: false, reason: "none" });
    expect(colorMarkers("==x=={green}=5", [0], "")).toEqual({ ok: false, reason: "invalid" });
  });

  it("is painted on every occurrence and word by word", () => {
    const every = paintEvery("x=5 and x= 6", "x", "green");
    expect(every.ok && every.body).toBe("==x=={green}=5 and ==x=={green}= 6");
    let n = 0;
    const words = paintWords("tea cup= 5", 0, 7, "", () => `id0${n++}`);
    expect(words.ok && words.body).toBe("==tea=={id=id00} ==cup=={id=id01}= 5");
  });
});
