// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it } from "vitest";
import FormulaText from "$lib/highlights/FormulaText.svelte";
import {
  countOccurrences,
  erase,
  paint,
  paintEvery,
  paintWords,
  splitMarker,
  wordCount,
} from "$lib/highlights/highlightEdits";
import { masks, parseMarkers } from "$lib/markdown/highlightSyntax";
import { foldWord, plainWord } from "$lib/highlights/highlightWords";
import { sourceFront } from "$lib/markdown/escapeMarkdown";
import { render } from "$lib/markdown/markdown";
import { sentencesOfMarks } from "$lib/highlights/sentences";
import { formulaSources } from "$lib/markdown/sourceMap";

const SENTENCE = "The form $ax + b = 0$, with $a \\neq 0$. It gives $x = -\\frac{b}{a}$.";
const body = (edit: ReturnType<typeof paint>) => (edit.ok ? edit.body : edit.reason);
const all = (text: string) => body(paint(text, 0, text.length));
/** Paints the source range that runs from the start of `from` to the end of `to`. */
const over = (text: string, from: string, to = from) =>
  body(paint(text, text.indexOf(from), text.indexOf(to) + to.length));

describe("painting over inline formulas", () => {
  it("makes one highlight of a sentence with formulas, and erasing gives the source back", () => {
    const painted = all(SENTENCE);
    expect(painted).toBe(`==${SENTENCE}==`);
    expect(body(erase(painted, 0, painted.length))).toBe(SENTENCE);
  });

  it.each([
    ["The $n$th term", "The", "$n$", "==The $n$th== term"],
    ["a 2$x$ b", "$x$", "b", "a ==2$x$ b=="],
    ["see $\\url{https://x.y/z}$, now", "see", "now", "==see $\\url{https://x.y/z}$, now=="],
    ["a $x$, b", "$x$", "$x$", "a ==$x$,== b"],
    ["a ($x$) b", "$x$", "$x$", "a ==($x$)== b"],
    ["$a$$b$", "$a$", "$a$", "==$a$==$b$"],
    ["_$a_1$ b_ c", "$a_1$", "b", "_==$a_1$ b==_ c"],
    ["**$x$** y", "$x$", "$x$", "**==$x$==** y"],
    ["a $$x$$ b", "a", "b", "==a== $$x$$ ==b=="],
  ])("paints %s from %s to %s", (text, from, to, expected) => {
    expect(over(text, from, to)).toBe(expected);
  });

  it("never writes a marker across a table cell", () => {
    const table = "| costs $5 | or $10 |\n| --- | --- |";
    for (const m of parseMarkers(all(table))) expect(all(table).slice(m.textFrom, m.textTo)).not.toContain("|");
  });

  it("takes a formula whole when erasing part of it", () => {
    const text = "==a $x+y$ b==";
    expect(body(erase(text, text.indexOf("+"), text.indexOf("+") + 1))).toBe("==a== $x+y$ ==b==");
  });

  it("breaks words at formulas", () => {
    const text = "==area $x^2$ grows=={id=aaaa}";
    expect(body(splitMarker(text, 0))).toBe("==area=={id=aaaa} $x^2$ ==grows==");
    expect(splitMarker("==area $x^2$==", 0).ok).toBe(false);
    let n = 0;
    expect(body(paintWords("area $x^2$ grows", 0, 16, "", () => `id${n++}x`))).toBe(
      "==area=={id=id0x} $x^2$ ==grows=={id=id1x}",
    );
    expect(wordCount("$a+b$")).toBe(0);
    expect(wordCount("area $x^2$")).toBe(1);
  });

  it("highlights all of a word outside formulas, and whole formulas as written", () => {
    expect(countOccurrences("Tea and $tea$", "tea")).toBe(1);
    expect(countOccurrences("$X$ and $x$", "$x$")).toBe(1);
    expect(countOccurrences("a $x$ b, a $x$ b", "a $x$ b")).toBe(2);
    expect(body(paintEvery("$n$ and the $n$th", "$n$"))).toBe("==$n$== and the $n$th");
  });

  it("keeps the text of random notes and never cuts a formula", () => {
    const parts = ["$x$", "$a*b$", "$", "a", "b", " ", " ", ".", ",", "*", "_", "\n", "`c`", "| ", "2"];
    let seed = 3;
    const r = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
    for (let k = 0; k < 4_000; k++) {
      const text = Array.from({ length: 2 + Math.floor(r() * 12) }, () => parts[Math.floor(r() * parts.length)]).join(
        "",
      );
      const from = Math.floor(r() * text.length);
      const to = from + 1 + Math.floor(r() * (text.length - from));
      const edit = paint(text, from, to);
      if (!edit.ok) continue;
      let plain = "";
      let at = 0;
      const { formula } = masks(edit.body);
      for (const m of parseMarkers(edit.body)) {
        plain += edit.body.slice(at, m.from) + edit.body.slice(m.textFrom, m.textTo);
        at = m.to;
        for (const edge of [m.from, m.to])
          expect(
            formula[edge] && formula[edge - 1] === formula[edge],
            `${JSON.stringify(text)} ${from} ${to}`,
          ).toBeFalsy();
      }
      expect(plain + edit.body.slice(at), JSON.stringify(text)).toBe(text);
    }
  });
});

describe("formulas in cards and lists", () => {
  it("keeps formulas as written and folds only the rest", () => {
    expect(plainWord("**Area** $\\frac{a}{b}*c$")).toBe("Area $\\frac{a}{b}*c$");
    expect(foldWord("Area $X$")).toBe("area $X$");
    expect(foldWord("$ℝ$ ℝ")).toBe("$ℝ$ r");
    expect(foldWord("costs \\$A\\$")).toBe("costs $a$");
  });

  it("draws formulas on a card front, and keeps escaped dollars as text", () => {
    const front = render(sourceFront("**the** $x^2$", "costs \\$5 or \\$6 for $x$."));
    const box = document.createElement("div");
    box.innerHTML = front;
    expect(box.querySelectorAll("strong .katex")).toHaveLength(1);
    expect(box.querySelectorAll("blockquote .katex")).toHaveLength(1);
    expect(box.querySelector("blockquote")!.textContent).toContain("costs $5 or $6 for");
    expect(render(sourceFront("$\\href{javascript:alert(1)}{y}$ <script>", ""))).not.toMatch(/<script|<a /);
  });

  it("puts the formulas in the sentence of a highlight", () => {
    const source = "First one here. Second costs \\$5 with ==$x$== inside 3.5 of it. Third.";
    const box = document.createElement("div");
    box.innerHTML = render(source);
    const marks = [...box.querySelectorAll("mark")];
    expect(sentencesOfMarks(marks, formulaSources(box, source))).toEqual([
      "Second costs \\$5 with $x$ inside 3.5 of it.",
    ]);
  });
});

describe("what the review found", () => {
  it.each(["$A^* x = b$", "$x^* \\in X$", "$p^* = 2$", "$V^{**}$", "$a**b$", "$T^*M$"])(
    "draws %s on a card front",
    (formula) => {
      const box = document.createElement("div");
      box.innerHTML = render(sourceFront(`see ${formula}`, "it is here."));
      expect(box.querySelectorAll(".katex")).toHaveLength(1);
      box.querySelector(".katex")!.remove();
      expect(box.textContent).not.toContain("*");
    },
  );

  it.each(["Price list https://x.y/?$top=5 says $9 each", "see [x](a$b) c$ d", "see <a:$b> c$ d e"])(
    "paints around an address that runs into a formula: %s",
    (text) => {
      expect(paint(text, 0, text.length).ok).toBe(true);
    },
  );

  it("does not take letters into an address", () => {
    const text = "$x$https://x.y/ z";
    expect(body(paint(text, 0, text.length))).not.toContain("https:==");
  });

  it("joins a painted highlight with a touching one of the same color, keeping its id", () => {
    const text = "==tea=={id=aaaa} and ==pot/cup==";
    expect(body(paint(text, 0, text.indexOf("pot") + 3, "", new Set(["aaaa"])))).toBe("==tea and pot/cup=={id=aaaa}");
  });

  // Under the 2,000 matches that are refused at once, in a note as long as the interface allows.
  it.each([
    ["$x$ ", "$x$"],
    ["$](x$ ", "$](x$"],
    ["point $y$ ", "point"],
  ])("highlights all of 1,900 %j quickly", (unit, needle) => {
    const units = unit.repeat(1_900);
    const text = units.slice(0, 20_000) + "z".repeat(Math.max(0, 20_000 - units.length));
    const start = performance.now();
    paintEvery(text, needle);
    expect(performance.now() - start).toBeLessThan(1500);
  });

  it("splits 1,900 words quickly", () => {
    const text = `==$x$ ${"a ".repeat(1_900)}b==`;
    const start = performance.now();
    expect(splitMarker(text, 0).ok).toBe(true);
    expect(performance.now() - start).toBeLessThan(1500);
  });
});

describe("highlight text in a list", () => {
  it("draws the formulas and shows the rest as plain text", () => {
    const target = document.createElement("div");
    const view = mount(FormulaText, {
      target,
      props: { source: "**Form** $ax+b=0$, costs \\$5 <img src=x> $\\frac{b}{a}$." },
    });
    flushSync();
    expect(target.querySelectorAll(".katex")).toHaveLength(2);
    expect(target.querySelector("img")).toBeNull();
    target.querySelectorAll(".katex").forEach((e) => e.replaceWith("F"));
    expect(target.textContent!.trim()).toBe("Form F, costs $5 <img src=x> F.");
    unmount(view);
  });
});
