import { describe, expect, it } from "vitest";
import type { Editable } from "./api";
import { emptyOption, fromDraft, toDraft } from "./itemDraft";

const card: Editable = { type: "card", front: "f\r\nf", back: "b", tags: ["a, b", "c"] };
const question: Editable = {
  type: "multiple_choice",
  prompt: "p",
  tags: [],
  options: [
    { text: "yes", correct: true },
    { text: "no", correct: false, explanation: "why" },
  ],
};

describe("item drafts", () => {
  it("saves an untouched item exactly as it was", () => {
    expect(fromDraft(toDraft(card), card)).toEqual(card);
    expect(fromDraft(toDraft(question), question)).toStrictEqual(question);
  });

  it("splits tags only once they are edited", () => {
    const draft = toDraft(card);
    draft.tags = " x , y,, ";
    expect(fromDraft(draft, card).tags).toEqual(["x", "y"]);
  });

  it("leaves a blank explanation out", () => {
    const draft = toDraft(question);
    draft.options[1].explanation = "  \n";
    const saved = fromDraft(draft, question);
    expect(saved.type === "multiple_choice" && saved.options[1]).toStrictEqual({ text: "no", correct: false });
  });

  it("gives an added option its own id", () => {
    const { options } = toDraft(question);
    expect(emptyOption(options).id).toBe(2);
    expect(emptyOption([options[1]]).id).toBe(2);
    expect(emptyOption([]).id).toBe(0);
  });
});
