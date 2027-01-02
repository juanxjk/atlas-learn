// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "$lib/markdown/markdown";
import { MAX_SENTENCE, sentenceAt, sentenceOfMark, sentencesOfMarks } from "$lib/highlights/sentences";

describe("sentenceAt", () => {
  it("takes the sentence that holds the position", () => {
    const text = "I like tea. The cup is hot! Do you?";
    expect(sentenceAt(text, text.indexOf("cup"))).toBe("The cup is hot!");
    expect(sentenceAt(text, 0)).toBe("I like tea.");
  });

  it("leaves out a sentence that is too long and joins lines", () => {
    expect(sentenceAt("a".repeat(MAX_SENTENCE + 1), 3)).toBe("");
    expect(sentenceAt("one \t  two", 0)).toBe("one two");
  });
});

describe("sentenceOfMark", () => {
  it("reads the block of a rendered highlight without code or formulas", () => {
    const box = document.createElement("div");
    box.innerHTML = render("First line.\n\nUse `code` with ==hot tea== now. Then stop.");
    document.body.append(box);
    const mark = box.querySelector("mark.hl")!;
    expect(sentenceOfMark(mark)).toBe("Use with hot tea now.");
    box.remove();
  });
});

describe("sentencesOfMarks", () => {
  it("gives each highlight the sentence that sentenceOfMark gives, in order", () => {
    const box = document.createElement("div");
    box.innerHTML = render("I like ==tea==. The ==cup== is hot!\n\n- A ==list== item. Next.\n- ==Two==");
    document.body.append(box);
    const marks = [...box.querySelectorAll("mark.hl")];
    expect(sentencesOfMarks(marks)).toEqual(marks.map(sentenceOfMark));
    expect(sentencesOfMarks(marks)).toEqual(["I like tea.", "The cup is hot!", "A list item.", "Two"]);
    box.remove();
  });

  it("reads a paragraph with 2,000 highlights quickly", () => {
    const box = document.createElement("div");
    box.innerHTML = render(Array.from({ length: 2000 }, (_, i) => `Word ==w${i}== here.`).join(" "));
    document.body.append(box);
    const marks = [...box.querySelectorAll("mark.hl")];
    expect(marks).toHaveLength(2000);
    const started = performance.now();
    const found = sentencesOfMarks(marks);
    expect(performance.now() - started).toBeLessThan(2000);
    expect(found[0]).toBe("Word w0 here.");
    expect(found[1999]).toBe("Word w1999 here.");
    box.remove();
  });
});
