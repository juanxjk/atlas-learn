// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { MARK_CLASS, type MarkReport, type Run, assign, clearMarks, contextAround, fold, markPhrases, occurrences, offsetsOf, paint, placeAt, reachPunctuation } from "./markPhrases";
import { render } from "./markdown";

function show(source: string) {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
}
const marked = (box: HTMLElement) => [...box.querySelectorAll(`mark.${MARK_CLASS}`)].map((m) => m.textContent);

describe("marking learned phrases", () => {
  it("wraps every whole-word occurrence and keeps the text as it was", () => {
    const box = show("The house is near the House. Housework is not a house.");
    const before = box.textContent;
    markPhrases(box, ["house"]);
    // The mark is drawn over the full stops that touch it; the stored phrase is still the word.
    expect(marked(box)).toEqual(["house", "House.", "house."]);
    // Each highlight says which stored phrase it is, whatever its case in the text.
    expect([...box.querySelectorAll<HTMLElement>("mark")].map((m) => m.dataset.phrase)).toEqual(["house", "house", "house"]);
    expect(box.textContent).toBe(before);
  });

  it("counts what it highlights", () => {
    const box = show("one two three four");
    expect(markPhrases(box, ["two", "three"])).toEqual({ covered: 2, total: 4 });
    expect(markPhrases(box, [])).toEqual({ covered: 0, total: 4 });
    expect(marked(box)).toEqual([]);
  });

  it("marks again without piling up marks, and clears them", () => {
    const box = show("alpha beta gamma");
    markPhrases(box, ["alpha"]);
    markPhrases(box, ["beta"]);
    expect(marked(box)).toEqual(["beta"]);
    clearMarks(box);
    expect(marked(box)).toEqual([]);
    expect(box.textContent?.trim()).toBe("alpha beta gamma");
  });

  it("shows the smaller of two overlapping highlights, the bigger one on the rest, and counts the text once", () => {
    const box = show("I live in New York today");
    expect(markPhrases(box, ["new york", "york"])).toEqual({ covered: 2, total: 6 });
    // Both apply everywhere, so the smaller stays on top: "York" is the short one, "New " is what is left of the long one.
    expect(marked(box)).toEqual(["New ", "York"]);
    const [rest, small] = [...box.querySelectorAll<HTMLElement>("mark")];
    expect([rest.dataset.phrase, small.dataset.phrase]).toEqual(["new york", "york"]);
    // Each mark knows the whole stretch its match covers, even where only a piece of it shows.
    const whole = box.textContent!.indexOf("New York");
    expect([rest.dataset.from, rest.dataset.to]).toEqual([String(whole), String(whole + 8)]);
    expect([small.dataset.from, small.dataset.to]).toEqual([String(whole + 4), String(whole + 8)]);
    expect(box.textContent?.trim()).toBe("I live in New York today");
    clearMarks(box);
    expect(box.querySelector("mark")).toBeNull();
    expect(box.textContent?.trim()).toBe("I live in New York today");
  });

  it("leaves code, formulas and link addresses alone", () => {
    const box = show("house `house` $house$ [house](https://house.test/house)\n\n```\nhouse\n```");
    const counted = markPhrases(box, ["house"]);
    // Only the word in the prose and the link text are marked; the address is not.
    expect(marked(box)).toEqual(["house", "house"]);
    expect(box.querySelector("code")?.querySelector("mark")).toBeNull();
    expect(box.querySelector(".katex")?.querySelector("mark")).toBeNull();
    expect(box.querySelector(".md-href")?.querySelector("mark")).toBeNull();
    expect(counted.covered).toBe(2);
  });

  it("never reads content or phrases as HTML", () => {
    const attack = '<img src=x onerror=alert(1)> <script>alert(1)</script> [x](javascript:alert(1))';
    const box = show(`${attack} house`);
    markPhrases(box, ["house", "<img src=x onerror=alert(1)>", "script"]);
    expect(box.querySelector("img, script, a, [onerror], [href]")).toBeNull();
    expect(box.textContent).toContain("<script>alert(1)</script>");
    for (const mark of box.querySelectorAll("mark")) expect(mark.children.length).toBe(0);
  });

  it("marks Japanese by character sequence", () => {
    const box = show("私は学校に行きます。学生です。");
    markPhrases(box, ["学校"], "ja");
    expect(marked(box)).toEqual(["学校"]);
  });

  it("gives every mark its class", () => {
    const box = show("a house and a garden");
    markPhrases(box, ["house", "garden"]);
    expect(box.querySelectorAll("mark.phrase-mark").length).toBe(2);
  });

  it("clearMarks removes the marks", () => {
    const box = show("a house and a garden");
    const before = box.textContent;
    markPhrases(box, ["house", "garden"]);
    clearMarks(box);
    expect(box.querySelector("mark")).toBeNull();
    expect(box.textContent).toBe(before);
  });
});

describe("highlights with a note", () => {
  it("marks the last piece of a highlight that has a note, and no other", () => {
    const box = show("a big red bus and a bus");
    markPhrases(box, ["big red bus", "red"], "en", undefined, undefined, undefined, new Map([["big red bus", "a long bus"]]));
    const marks = [...box.querySelectorAll<HTMLElement>("mark")];
    // "big " (piece of the long one), "red" (the short one on top), "bus" (its last piece).
    expect(marks.map((m) => [m.textContent, m.dataset.note !== undefined])).toEqual([
      ["big ", false],
      ["red", false],
      [" bus", true],
    ]);
  });

  it("carries the note on every piece of the highlight", () => {
    const box = show("a big red bus here");
    markPhrases(box, ["big red bus", "red"], "en", undefined, undefined, undefined, new Map([["big red bus", "nota"]]));
    const titles = [...box.querySelectorAll<HTMLElement>("mark")].map((m) => [m.dataset.phrase, m.dataset.noteText ?? ""]);
    expect(titles).toEqual([["big red bus", "nota"], ["red", ""], ["big red bus", "nota"]]);
  });

  it("puts the icon on the last piece that shows when the end of the highlight is covered", () => {
    const box = show("bread with butter");
    markPhrases(box, ["bread with butter", "butter"], "en", undefined, undefined, undefined, new Map([["bread with butter", "pão com manteiga"]]));
    const marks = [...box.querySelectorAll<HTMLElement>("mark")];
    expect(marks.map((m) => [m.textContent, m.dataset.note !== undefined])).toEqual([
      ["bread with ", true],
      ["butter", false],
    ]);
    // The note is on the piece of the highlight that shows, and not on the one that covers it.
    expect(marks.map((m) => m.dataset.noteText ?? "")).toEqual(["pão com manteiga", ""]);
  });

  it("marks nothing when no phrase has a note", () => {
    const box = show("a house");
    markPhrases(box, ["house"]);
    expect(box.querySelector("mark")!.dataset.note).toBeUndefined();
  });
});

describe("which highlight shows where two overlap", () => {
  const rank = (orders: Record<string, number>, everywhere: Record<string, boolean>) => (m: { phrase: string }) => ({
    order: orders[m.phrase],
    everywhere: everywhere[m.phrase] ?? true,
  });
  const m = (phrase: string, start: number, end: number) => ({ phrase, start, end, first: 0, last: 0 });

  it("lets a bigger, newer highlight that applies in some places only cover the smaller one", () => {
    const { runs, hiddenBy } = paint([m("bus", 4, 7), m("big bus", 0, 7)], rank({ bus: 0, "big bus": 1 }, { "big bus": false }));
    expect(runs.map((r) => [r.match.phrase, r.start, r.end])).toEqual([["big bus", 0, 7]]);
    expect([...hiddenBy]).toEqual([["bus", "big bus"]]);
  });

  it("leaves the smaller one on top when the bigger one is older, or repeats everywhere", () => {
    for (const [orders, everywhere] of [
      [{ bus: 1, "big bus": 0 }, { "big bus": false }],
      [{ bus: 0, "big bus": 1 }, {}],
    ] as const) {
      const { runs, hiddenBy } = paint([m("bus", 4, 7), m("big bus", 0, 7)], rank({ ...orders }, { ...everywhere }));
      expect(runs.map((r) => [r.match.phrase, r.start, r.end])).toEqual([["big bus", 0, 4], ["bus", 4, 7]]);
      expect(hiddenBy.size).toBe(0);
    }
  });

  it("covers only where they overlap when two cross, and the newer wins a tie in size", () => {
    const { runs } = paint([m("ab", 0, 4), m("cd", 2, 6)], rank({ ab: 0, cd: 1 }, {}));
    expect(runs.map((r) => [r.match.phrase, r.start, r.end])).toEqual([["ab", 0, 2], ["cd", 2, 6]]);
  });

  it("joins neighbouring pieces of the same match into one run, and splits a match covered in the middle", () => {
    const { runs } = paint([m("long", 0, 10), m("mid", 4, 6)], rank({ long: 0, mid: 1 }, {}));
    expect(runs.map((r) => [r.match.phrase, r.start, r.end])).toEqual([["long", 0, 4], ["mid", 4, 6], ["long", 6, 10]]);
  });

  it("is drawn on the page: a bigger, newer place-highlight covers the smaller, which is listed as hidden", () => {
    const box = show("a big red bus stop");
    const bigStart = box.textContent!.indexOf("big red bus");
    const place = placeAt(box, "big red bus", "en", bigStart, bigStart + 11)!;
    const report = { hiddenBy: new Map<string, string>(), healed: [] };
    markPhrases(box, ["bus", "big red bus"], "en", new Map([["big red bus", [place]]]), undefined, report);
    expect(marked(box)).toEqual(["big red bus"]);
    expect([...report.hiddenBy]).toEqual([["bus", "big red bus"]]);
  });
});

describe("colored highlights", () => {
  it("gives a mark the color of its phrase, and none to a phrase without one", () => {
    const box = show("a bus and a house");
    markPhrases(box, ["bus", "house"], "en", undefined, new Map([["bus", "green"]]));
    const [bus, house] = [...box.querySelectorAll<HTMLElement>("mark")];
    expect(bus.dataset.color).toBe("green");
    expect(house.dataset.color).toBeUndefined();
  });
});

describe("phrases marked in some places only", () => {
  const text = "I wait for the bus. The bus is late. Then the bus comes.";
  /** The place the nth `bus` of `box` is, as the interface would store it. */
  function placeOfNth(box: HTMLElement, nth: number, phrase = "bus") {
    let at = -1;
    for (let i = 0; i <= nth; i++) at = box.textContent!.indexOf(phrase, at + 1);
    return placeAt(box, phrase, "en", at, at + phrase.length)!;
  }

  it("wraps only the place that was marked, and says which stored place it is", () => {
    const box = show(text);
    const second = placeOfNth(box, 1);
    expect(second.nth).toBe(1);
    markPhrases(box, ["bus"], "en", new Map([["bus", [second]]]));
    expect(marked(box)).toEqual(["bus"]);
    const mark = box.querySelector<HTMLElement>("mark")!;
    expect(mark.dataset.place).toBe("0");
    // It is the second `bus`: the sentence around it is the one that says it is late.
    expect(mark.parentElement!.textContent).toContain("is late");
    expect(box.textContent?.trim()).toBe(text);
  });

  it("marks two places and leaves the third alone", () => {
    const box = show(text);
    const places = [placeOfNth(box, 0), placeOfNth(box, 2)];
    markPhrases(box, ["bus"], "en", new Map([["bus", places]]));
    expect(box.querySelectorAll("mark").length).toBe(2);
    expect([...box.querySelectorAll<HTMLElement>("mark")].map((m) => m.dataset.place)).toEqual(["0", "1"]);
  });

  it("finds the right copy after text was inserted before it, by its context", () => {
    const box = show(text);
    const second = placeOfNth(box, 1);
    const edited = show("Another bus passes by. " + text);
    markPhrases(edited, ["bus"], "en", new Map([["bus", [second]]]));
    expect(marked(edited)).toEqual(["bus"]);
    expect(edited.querySelector("mark")!.parentElement!.textContent).toContain("is late");
  });

  it("still finds it when the text on one side was edited", () => {
    const box = show(text);
    const second = placeOfNth(box, 1);
    const edited = show("I wait for the bus. The bus will be very late. Then the bus comes.");
    markPhrases(edited, ["bus"], "en", new Map([["bus", [second]]]));
    expect(marked(edited)).toEqual(["bus"]);
    expect(edited.querySelector("mark")!.parentElement!.textContent).toContain("very late");
  });

  it("loses the place when both sides changed, and never falls back to the number alone", () => {
    const box = show(text);
    const second = placeOfNth(box, 1);
    const edited = show("A new start. The red bus stopped. Some other end. Then a bus came.");
    markPhrases(edited, ["bus"], "en", new Map([["bus", [second]]]));
    expect(marked(edited)).toEqual([]);
  });

  it("gives identical passages to the nearest match number", () => {
    const box = show("the bus. the bus. the bus.");
    const third = placeOfNth(box, 2);
    // The first two copies read the same on the right, and the third is the last: only one side
    // tells them apart, and it picks the third.
    markPhrases(box, ["bus"], "en", new Map([["bus", [third]]]));
    const marks = [...box.querySelectorAll("mark")];
    expect(marks.length).toBe(1);
    const before = box.textContent!.slice(0, box.textContent!.indexOf("bus", 14));
    expect(before.length).toBeGreaterThan(14);
    const text = box.querySelector("p")!.textContent!;
    expect(marks[0].previousSibling?.textContent).toBe(text.slice(0, text.lastIndexOf("bus")));
  });

  it("reports a place that was found again with out-of-date surroundings, and nothing for a current one", () => {
    const box = show(text);
    const second = placeOfNth(box, 1);
    const fresh: MarkReport = { hiddenBy: new Map(), healed: [] };
    markPhrases(box, ["bus"], "en", new Map([["bus", [second]]]), undefined, fresh);
    expect(fresh.healed).toEqual([]);
    // The text after it was edited: found by the text before, and the stored text after is stale.
    const edited = show(text.replace("is late", "is very late"));
    const report: MarkReport = { hiddenBy: new Map(), healed: [] };
    markPhrases(edited, ["bus"], "en", new Map([["bus", [second]]]), undefined, report);
    expect(marked(edited)).toEqual(["bus"]);
    expect(report.healed.length).toBe(1);
    expect(report.healed[0].phrase).toBe("bus");
    expect(report.healed[0].old).toEqual(second);
    expect(report.healed[0].next).toMatchObject({ nth: 1, before: second.before, after: expect.stringContaining("is very late") });
    // Once the stored place is the current one, nothing is reported again.
    const again: MarkReport = { hiddenBy: new Map(), healed: [] };
    markPhrases(edited, ["bus"], "en", new Map([["bus", [report.healed[0].next]]]), undefined, again);
    expect(again.healed).toEqual([]);
    expect(marked(edited)).toEqual(["bus"]);
  });

  it("does not write down a place found by a side that other copies share", () => {
    // The same line five times: the text before each copy is the same for the later ones.
    const line = "Example: the bus here.";
    const lines = Array.from({ length: 5 }, () => line);
    const box = show(lines.join("\n\n"));
    const fourth = placeOfNth(box, 3);
    // The fourth line was edited: the text after the copy changed, and the text before is shared.
    const edited = show(lines.map((l, i) => (i === 3 ? "Example: the bus there." : l)).join("\n\n"));
    const report: MarkReport = { hiddenBy: new Map(), healed: [] };
    markPhrases(edited, ["bus"], "en", new Map([["bus", [fourth]]]), undefined, report);
    // It is found by the text before, which other copies have too: it may be a neighbour, so it is not made permanent.
    expect(report.healed).toEqual([]);
  });

  it("counts only what is drawn", () => {
    const box = show("a bus then a bus then a bus");
    const place = placeOfNth(box, 1);
    const all = markPhrases(box, ["bus"], "en");
    expect(all.covered).toBe(3);
    const one = markPhrases(box, ["bus"], "en", new Map([["bus", [place]]]));
    expect(one.covered).toBe(1);
  });

  it("keeps other phrases marked everywhere", () => {
    const box = show("the bus and the house and the bus and the house");
    markPhrases(box, ["bus", "house"], "en", new Map([["bus", [placeOfNth(box, 0)]]]));
    expect(marked(box)).toEqual(["bus", "house", "house"]);
  });

  it("counts a phrase's occurrences, drawn or not, and does not count code", () => {
    const box = show("a bus and a bus and `a bus` in code");
    expect(occurrences(box, "bus")).toBe(2);
    markPhrases(box, ["bus"]);
    expect(occurrences(box, "bus")).toBe(2);
  });

  it("works from a selection: offsets, and null where the text is not a match", () => {
    const box = show("see the bus now");
    document.body.append(box);
    const node = box.querySelector("p")!.firstChild!;
    const range = document.createRange();
    range.setStart(node, 8);
    range.setEnd(node, 11);
    const { from, to } = offsetsOf(box, range);
    expect(box.textContent!.slice(from, to)).toBe("bus");
    expect(placeAt(box, "bus", "en", from, to)).toMatchObject({ nth: 0, before: "see the ", after: " now " });
    expect(placeAt(box, "bus", "en", 0, 3)).toBeNull();
    box.remove();
  });

  it("folds context so the same words match however they are written", () => {
    expect(fold("  The\n  Bus ")).toBe(" the bus ");
    expect(fold("ｂｕｓ")).toBe("bus");
    expect(contextAround("0123456789", 4, 6)).toEqual({ before: "0123", after: "6789" });
    expect(fold("x".repeat(100)).length).toBe(64);
  });

  it("never keeps half an emoji in the context, which cannot be sent as JSON", () => {
    const text = "x".repeat(39) + "😀" + " bus " + "😀" + "y".repeat(39);
    const at = text.indexOf("bus");
    const { before, after } = contextAround(text, at, at + 3);
    for (const side of [before, after]) {
      expect(() => JSON.parse(JSON.stringify(side))).not.toThrow();
      // No lone surrogate: every high one is followed by a low one, and the other way round.
      expect(/[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/.test(side)).toBe(false);
    }
    expect(fold("😀".repeat(40)).length % 2).toBe(0);
  });

  it("assigns by both sides first, then one, then the nearest number", () => {
    const matches = [
      { nth: 0, before: "before one", after: "after one!" },
      { nth: 1, before: "shared left", after: "after two!" },
      { nth: 2, before: "shared left", after: "after tri!" },
    ];
    const place = (nth: number, before: string, after: string) => ({ nth, before, after });
    expect([...assign([place(2, "shared left", "after two!")], matches)]).toEqual([[1, 0]]);
    expect([...assign([place(2, "shared left", "something else")], matches)]).toEqual([[2, 0]]);
    expect([...assign([place(0, "no such text", "none whatever")], matches)]).toEqual([]);
    // Two places never take the same match.
    expect(assign([place(0, "shared left", "after two!"), place(1, "shared left", "after two!")], matches).size).toBe(2);
  });

  it("never finds a place by an empty side or a few characters alone", () => {
    const matches = [
      { nth: 0, before: "", after: "first copy follows" },
      { nth: 1, before: "other words here", after: "" },
    ];
    const place = (nth: number, before: string, after: string) => ({ nth, before, after });
    // The note's start is empty for any copy that starts it: that is not a reason to take it.
    expect([...assign([place(5, "", "text that was edited")], matches)]).toEqual([]);
    expect([...assign([place(5, "text that was edited", "")], matches)]).toEqual([]);
    // A short side is shared by too many copies.
    expect([...assign([place(0, "a ", "text that was edited")], [{ nth: 0, before: "a ", after: "changed" }])]).toEqual([]);
    // Both sides the same is still a match, even when one of them is the note's edge.
    expect([...assign([place(0, "", "first copy follows")], matches)]).toEqual([[0, 0]]);
  });
});



describe("reachPunctuation", () => {
  const match = (start: number, end: number) => ({ phrase: "p", start, end }) as never;
  const reach = (text: string, start: number, end: number) => {
    const runs = [{ match: match(start, end), start, end }] as Run[];
    reachPunctuation(text, runs);
    return text.slice(runs[0].start, runs[0].end);
  };
  it("covers the punctuation that touches the match", () => {
    expect(reach("What would you like? Yes", 11, 19)).toBe("you like?");
    expect(reach("Waiter: Hello", 0, 6)).toBe("Waiter:");
    expect(reach('He said "hello", then.', 9, 14)).toBe('"hello",');
    expect(reach("Really?!", 0, 6)).toBe("Really?!");
  });
  it("leaves punctuation inside a word alone", () => {
    expect(reach("a well-known fact", 2, 6)).toBe("well");
    expect(reach("don't stop", 0, 3)).toBe("don");
    expect(reach("it is 3.5 now", 6, 7)).toBe("3");
  });
  it("does not run into the next run", () => {
    const runs = [{ match: match(0, 3), start: 0, end: 3 }, { match: match(5, 8), start: 5, end: 8 }] as Run[];
    reachPunctuation("one, two.", runs);
    expect(runs.map((r) => [r.start, r.end])).toEqual([[0, 4], [5, 9]]);
  });
});

describe("a line with formatting in it", () => {
  it("is drawn as one bar: the space between a bold name and the text after it joins the second mark", () => {
    const box = show("**Waiter:** Of course.");
    markPhrases(box, ["Waiter", "Of course"]);
    const marks = [...box.querySelectorAll(`mark.${MARK_CLASS}`)];
    expect(marks.map((m) => m.textContent)).toEqual(["Waiter:", " Of course."]);
    expect(box.textContent!.trim()).toBe("Waiter: Of course.");
  });
  it("leaves two separate highlights in the same text apart", () => {
    const box = show("one two three");
    markPhrases(box, ["one", "two"]);
    expect([...box.querySelectorAll(`mark.${MARK_CLASS}`)].map((m) => m.textContent)).toEqual(["one", "two"]);
  });
});

it("tells the two joined marks which sides meet, so the style can close the seam", () => {
  const box = show("**Waiter:** Of course.");
  markPhrases(box, ["Waiter", "Of course"]);
  const [first, second] = [...box.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)];
  expect(first.dataset.join).toBe("next");
  expect(second.dataset.join).toBe("prev");
});

describe("edge cases of the drawing", () => {
  const texts = (box: HTMLElement) => [...box.querySelectorAll(`mark.${MARK_CLASS}`)].map((m) => m.textContent);
  const run = (text: string, start: number, end: number): Run => ({ match: { phrase: "p", start, end } as never, start, end });

  describe("punctuation", () => {
    it("reaches fullwidth CJK punctuation and several marks in a row", () => {
      expect(reachOf("你好。再见", 0, 2)).toBe("你好。");
      expect(reachOf("「你好」", 1, 3)).toBe("「你好」");
      expect(reachOf("wait...", 0, 4)).toBe("wait...");
    });
    it("does not reach when the punctuation is followed by a letter or digit (a word, a decimal, an abbreviation)", () => {
      expect(reachOf("e.g.x", 0, 1)).toBe("e");
      expect(reachOf("v1.2", 0, 2)).toBe("v1");
      expect(reachOf("a/b", 0, 1)).toBe("a");
    });
    it("does not reach over symbols that are not punctuation, or over spaces", () => {
      expect(reachOf("cost $5 now", 0, 4)).toBe("cost");
      expect(reachOf("hello , world", 0, 5)).toBe("hello");
      expect(reachOf("a + b", 0, 1)).toBe("a");
    });
    it("handles an empty text and a match at either end", () => {
      expect(reachOf("", 0, 0)).toBe("");
      expect(reachOf("(hi)", 1, 3)).toBe("(hi)");
      expect(reachOf("hi", 0, 2)).toBe("hi");
    });
    it("a mark cut in pieces by another highlight only grows at its two outer ends", () => {
      const big = { phrase: "big", start: 0, end: 12 } as never;
      const small = { phrase: "small", start: 4, end: 7 } as never;
      const runs: Run[] = [
        { match: big, start: 0, end: 4 },
        { match: small, start: 4, end: 7 },
        { match: big, start: 7, end: 12 },
      ];
      const text = "(one two th) more";
      reachPunctuation(text, runs);
      expect(runs.map((r) => [r.start, r.end])).toEqual([[0, 4], [4, 7], [7, 12]]);
      const edge = { phrase: "e", start: 1, end: 4 } as never;
      const pieces: Run[] = [{ match: edge, start: 1, end: 2 }, { match: small, start: 2, end: 3 }, { match: edge, start: 3, end: 4 }];
      reachPunctuation("(abc), x", pieces);
      expect(pieces.map((r) => [r.start, r.end])).toEqual([[0, 2], [2, 3], [3, 6]]);
    });
    it("never grows past a neighbouring run, nor into punctuation another highlight already covers", () => {
      const a = { phrase: "a", start: 0, end: 3 } as never;
      const b = { phrase: "b", start: 3, end: 4 } as never;
      const runs: Run[] = [{ match: a, start: 0, end: 3 }, { match: b, start: 3, end: 4 }];
      reachPunctuation("abc,", runs);
      expect(runs.map((r) => [r.start, r.end])).toEqual([[0, 3], [3, 4]]);
    });
    it("keeps the text of the page and the stored span (data-from/to) as they were", () => {
      const box = show("What would you like? Yes.");
      const before = box.textContent;
      markPhrases(box, ["like"]);
      const mark = box.querySelector<HTMLElement>(`mark.${MARK_CLASS}`)!;
      expect(mark.textContent).toBe("like?");
      expect(box.textContent).toBe(before);
      expect(Number(mark.dataset.to) - Number(mark.dataset.from)).toBe(4);
    });
    it("does not paint over punctuation inside a link or code, which are not marked", () => {
      const box = show("See [the docs](https://x.y/a?b=1) and `code.` here.");
      markPhrases(box, ["docs", "code", "here"]);
      expect(texts(box)).toEqual(["docs", "here."]);
    });
  });

  describe("joining a line with formatting", () => {
    const marked = (source: string, phrases: string[]) => {
      const box = show(source);
      markPhrases(box, phrases);
      return box;
    };
    it("joins in a list item, and never across list items or table cells", () => {
      const list = marked("- **A:** one\n- **B:** two", ["A", "one", "B", "two"]);
      expect(texts(list)).toEqual(["A:", " one", "B:", " two"]);
      const joined = [...list.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)].map((m) => m.dataset.join ?? "");
      // Within each item the two halves meet; the items stay apart.
      expect(joined).toEqual(["next", "prev", "next", "prev"]);
      const table = marked("| a | b |\n|---|---|\n| **x** | y |", ["x", "y"]);
      expect([...table.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)].every((m) => !m.dataset.join)).toBe(true);
    });
    it("does not join marks of different colours, nor across a line break or a paragraph", () => {
      const box = show("**A:** one\n\n**B:** two");
      markPhrases(box, ["A", "one", "B", "two"], undefined, undefined, new Map([["A", "blue"], ["one", "green"], ["B", "blue"], ["two", "blue"]]) as never);
      const joined = [...box.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)].map((m) => m.dataset.join ?? "");
      expect(joined[0] ?? "").toBe("");
      expect(joined[1] ?? "").not.toContain("prev");
      const split = marked("**A:**  \none", ["A", "one"]);
      expect([...split.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)].every((m) => !m.dataset.join)).toBe(true);
    });
    it("leaves the page text as it was and is the same after marking again and after clearing", () => {
      const box = show("**Waiter:** Of course. **Anna:** Yes.");
      const plain = box.textContent;
      markPhrases(box, ["Waiter", "Of course"]);
      const first = box.innerHTML;
      expect(box.textContent).toBe(plain);
      clearMarks(box);
      expect(box.innerHTML).toBe(show("**Waiter:** Of course. **Anna:** Yes.").innerHTML);
      markPhrases(box, ["Waiter", "Of course"]);
      expect(box.innerHTML).toBe(first);
      markPhrases(box, ["Waiter", "Of course"]);
      expect(box.innerHTML).toBe(first);
    });
    it("keeps the offsets of the later text right after a gap moved into a mark", () => {
      const box = marked("**Waiter:** Of course. Would you like tea?", ["Waiter", "Of course"]);
      const second = [...box.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)][1];
      const text = box.textContent ?? "";
      expect(text.slice(Number(second.dataset.from), Number(second.dataset.to))).toBe("Of course");
      const found = placeAt(box, "tea", "en", text.indexOf("tea"), text.indexOf("tea") + 3);
      expect(found).not.toBeNull();
    });
    it("joins nothing when the bold has nothing highlighted after it", () => {
      const box = marked("**Waiter:** Of course.", ["Waiter"]);
      expect(texts(box)).toEqual(["Waiter:"]);
      expect(box.querySelector("[data-join]")).toBeNull();
    });
  });
});

function reachOf(text: string, start: number, end: number): string {
  const runs: Run[] = [{ match: { phrase: "p", start, end } as never, start, end }];
  reachPunctuation(text, runs);
  return text.slice(runs[0].start, runs[0].end);
}

describe("punctuation next to a word, only part of it kept", () => {
  it("keeps the opening mark of a pair inside a sentence, and the closing ones before a quote", () => {
    expect(reachOf("hola,¿qué tal", 6, 9)).toBe("¿qué");
    expect(reachOf("hola,¿qué tal", 0, 4)).toBe("hola,");
    const text = 'say "tea","coffee" now';
    const runs: Run[] = [
      { match: { phrase: "tea", start: 5, end: 8 } as never, start: 5, end: 8 },
      { match: { phrase: "coffee", start: 11, end: 17 } as never, start: 11, end: 17 },
    ];
    reachPunctuation(text, runs);
    expect(runs.map((r) => text.slice(r.start, r.end))).toEqual(['"tea",', '"coffee"']);
  });
  it("a single mark inside a word stays out", () => {
    expect(reachOf("don't", 0, 3)).toBe("don");
    expect(reachOf("well-known", 0, 4)).toBe("well");
  });
  it("joins when the bold part comes second", () => {
    const box = show("one **A**");
    markPhrases(box, ["one", "A"]);
    const marks = [...box.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)];
    expect(marks.map((m) => m.textContent)).toEqual(["one ", "A"]);
    expect(marks[0].dataset.join).toBe("next");
    expect(marks[1].dataset.join).toBe("prev");
  });
});

describe("a place after the text around it was edited", () => {
  const original = "The customer at the counter says: I would like tea with sugar.\n\nThe customer at the counter says: I would like tea with milk.";
  const placeOf = (source: string, phrase: string, nth: number) => {
    const box = show(source);
    const text = box.textContent ?? "";
    let from = -1;
    for (let i = 0; i <= nth; i++) from = text.indexOf(phrase, from + 1);
    return placeAt(box, phrase, "en", from, from + phrase.length)!;
  };
  const markedAfter = (edited: string, place: ReturnType<typeof placeOf>) => {
    const box = show(edited);
    markPhrases(box, ["tea"], "en", new Map([["tea", [place]]]));
    return [...box.querySelectorAll("mark")].map((m) => m.parentElement?.textContent?.slice(-20));
  };

  it("does not jump to another line that shares the text before it when its own word is changed", () => {
    const place = placeOf(original, "tea", 0);
    expect(markedAfter(original.replace("tea with sugar", "coffee with sugar"), place)).toEqual([]);
  });

  it("does not jump to another line that shares the text after it", () => {
    const text = "Anna orders tea with lemon today.\n\nBob orders tea with lemon today.";
    const place = placeOf(text, "tea", 1);
    // Bob's line changed before the word, Anna's line is the only one left with the same words after it.
    expect(markedAfter("Anna orders tea with lemon today.\n\nBob orders coffee with lemon today.", place)).toEqual([]);
  });

  it("still follows the word when only the text next to it was edited, and the text is not repeated", () => {
    const text = "The old customer at the counter says: I would like tea with sugar.\n\nThe waiter in the kitchen writes: two cakes for table nine.";
    const place = placeOf(text, "tea", 0);
    expect(markedAfter(text.replace("with sugar", "with brown sugar"), place)).toEqual(["ea with brown sugar."]);
    expect(markedAfter(text.replace("I would", "we would"), place).length).toBe(1);
  });
});
