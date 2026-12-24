// The editable copy of a card or question, and what to save from it.
import type { Editable } from "./api";

export const MIN_OPTIONS = 2;
export const MAX_OPTIONS = 6;

export type DraftOption = { id: number; text: string; correct: boolean; explanation: string };
export type Draft = {
  front: string;
  back: string;
  prompt: string;
  options: DraftOption[];
  tags: string;
};

export function toDraft(item: Editable): Draft {
  const card = item.type === "card";
  return {
    front: card ? item.front : "",
    back: card ? item.back : "",
    prompt: card ? "" : item.prompt,
    options: card
      ? []
      : item.options.map((o, id) => ({ id, text: o.text, correct: o.correct, explanation: o.explanation ?? "" })),
    tags: item.tags.join(", "),
  };
}

export function emptyOption(options: DraftOption[]): DraftOption {
  return { id: Math.max(-1, ...options.map((o) => o.id)) + 1, text: "", correct: false, explanation: "" };
}

/** What a new card or question opens with. A question starts with the fewest options it may have. */
export function blankItem(type: Editable["type"]): Editable {
  if (type === "card") return { type, tags: [], front: "", back: "" };
  return { type, tags: [], prompt: "", options: Array.from({ length: MIN_OPTIONS }, () => ({ text: "", correct: false })) };
}

/** `original` is what the editor opened. Validation is left to the backend. */
export function fromDraft(draft: Draft, original: Editable): Editable {
  // A stored tag may hold a comma, so untouched tags are not split again.
  const tags =
    draft.tags === original.tags.join(", ")
      ? [...original.tags]
      : draft.tags.split(",").map((t) => t.trim()).filter(Boolean);
  if (original.type === "card") return { type: "card", tags, front: draft.front, back: draft.back };
  return {
    type: "multiple_choice",
    tags,
    prompt: draft.prompt,
    options: draft.options.map(({ text, correct, explanation }) =>
      explanation.trim() ? { text, correct, explanation } : { text, correct },
    ),
  };
}
