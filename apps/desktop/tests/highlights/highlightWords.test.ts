import { describe, expect, it } from "vitest";
import { cardWords, countByStatus, foldWord } from "$lib/highlights/highlightWords";

describe("foldWord", () => {
  it("folds a highlight's text as the core does for a card's key", () => {
    // The same cases as `the_folded_text_and_key_are_stable` in highlight_cards.rs.
    expect(foldWord("  Caf\u00e9  **au** lait ")).toBe("café au lait");
    expect(foldWord("CAFE\u0301")).toBe("café");
    expect(foldWord("don\u2019t")).toBe("don't");
    expect(foldWord("a\u200bb")).toBe("ab");
    expect(foldWord("\\*star\\*")).toBe("*star*");
  });
});

describe("countByStatus", () => {
  it("counts each word once, known if any of its highlights is, and leaves out highlights with no status", () => {
    expect(
      countByStatus([
        { text: "Tea", status: "study" },
        { text: "tea", status: "known" },
        { text: "cup", status: "study" },
        { text: "Cup", status: "study" },
        { text: "cake", status: "" },
        { text: "milk", status: "known" },
      ]),
    ).toEqual({ known: 2, study: 1 });
    expect(countByStatus([])).toEqual({ known: 0, study: 0 });
  });
});

describe("cardWords", () => {
  const h = (text: string, id = "", note = "", status: "" | "study" | "known" = "") => ({
    text,
    id,
    note,
    status,
    sentence: `about ${text}`,
  });

  it("groups the highlights of a word, with the one that has a note carrying the card", () => {
    const words = cardWords([
      h("Tea"),
      h("cup", "cccc"),
      h("tea", "aaaa", "chá", "study"),
      h("TEA", "bbbb", "", "known"),
      h("**milk**"),
    ]);
    expect(words).toEqual([
      {
        indexes: [0, 2, 3],
        index: 2,
        shown: "tea",
        source: "tea",
        sentence: "about tea",
        note: "chá",
        status: "known",
      },
      { indexes: [1], index: 1, shown: "cup", source: "cup", sentence: "about cup", note: "", status: "" },
      { indexes: [4], index: 4, shown: "milk", source: "**milk**", sentence: "about **milk**", note: "", status: "" },
    ]);
  });

  it("takes the first with an id when none has a note, and keeps only the words asked for", () => {
    const words = cardWords([h("tea"), h("tea", "aaaa", "", "study"), h("cup")], new Set([0]));
    expect(words).toEqual([
      { indexes: [0, 1], index: 1, shown: "tea", source: "tea", sentence: "about tea", note: "", status: "study" },
    ]);
  });
});
