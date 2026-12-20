// Words and their learning status, for the counter and the cards: pure functions.
import type { HighlightStatus } from "./api";

/**
 * The text of a highlight folded as the core folds it for a card's key (`fold_text` in `highlight_cards.rs`): without
 * inline formatting marks and escapes, NFKC, lowercase, one kind of apostrophe and hyphen, no invisible characters, one
 * space. Two highlights with the same folded text are the same word.
 */
export function foldWord(text: string): string {
  let plain = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "\\") {
      if (i + 1 < text.length) plain += text[++i];
    } else if (c !== "*" && c !== "~") plain += c;
  }
  return plain
    .normalize("NFKC")
    .replace(/\p{Cf}/gu, "")
    .replace(/[\u2019\u2018\u02bc]/g, "'")
    .replace(/[\u2010\u2011]/g, "-")
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .join(" ");
}

/** How many different words are known and how many still to learn: a word counts once, as known if any of its highlights is. */
export function countByStatus(highlights: { text: string; status: HighlightStatus }[]): { known: number; study: number } {
  const words = new Map<string, HighlightStatus>();
  for (const { text, status } of highlights) {
    if (!status) continue;
    const word = foldWord(text);
    if (!word) continue;
    if (words.get(word) !== "known") words.set(word, status);
  }
  let known = 0;
  let study = 0;
  for (const status of words.values()) {
    if (status === "known") known++;
    else study++;
  }
  return { known, study };
}
