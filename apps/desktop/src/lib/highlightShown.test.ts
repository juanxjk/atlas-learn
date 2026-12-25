// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { paint } from "./highlightEdits";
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
