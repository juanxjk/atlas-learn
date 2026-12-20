// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { render } from "./markdown";
import { MAX_SENTENCE, sentenceAt, sentenceOfMark } from "./sentences";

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
