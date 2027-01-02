// Words and their learning status, for the counter and the cards: pure functions.
import type { HighlightStatus } from "../api";
import { splitFormulas } from "../markdown/highlightSyntax";

/** A stretch of text outside formulas without the inline formatting marks and escapes. */
function unmarked(part: string): string {
  let plain = "";
  for (let i = 0; i < part.length; i++) {
    const c = part[i];
    if (c === "\\") {
      if (i + 1 < part.length) plain += part[++i];
    } else if (c !== "*" && c !== "~") plain += c;
  }
  return plain;
}

const oneLine = (text: string) => text.replace(/\s+/g, " ").trim();

/**
 * The text of a highlight as a person reads it: without inline formatting marks and escapes, with its formulas as they
 * are written, on one line.
 */
export function plainWord(text: string): string {
  return oneLine(
    splitFormulas(text)
      .map((p) => (p.tex ? p.text : unmarked(p.text)))
      .join(""),
  );
}

const foldPlain = (part: string) =>
  part
    .normalize("NFKC")
    .replace(/\p{Cf}/gu, "")
    .replace(/[\u2019\u2018\u02bc]/g, "'")
    .replace(/[\u2010\u2011]/g, "-")
    .toLowerCase();

/**
 * The text of a highlight folded as the core folds it for a card's key (`fold_text` in `highlight_cards.rs`): without
 * inline formatting marks and escapes, NFKC, lowercase, one kind of apostrophe and hyphen, no invisible characters, one
 * space. Formulas are not folded. Two highlights with the same folded text are the same word.
 */
export function foldWord(text: string): string {
  return oneLine(
    splitFormulas(text)
      .map((p) => (p.tex ? p.text : foldPlain(unmarked(p.text))))
      .join(""),
  );
}

/** How many different words are known and how many still to learn: a word counts once, as known if any of its highlights is. */
export function countByStatus(highlights: { text: string; status: HighlightStatus }[]): {
  known: number;
  study: number;
} {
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

/** A highlighted word as the cards dialog shows it: one row and one card for every highlight of the same word. */
export type CardWord = {
  /** The numbers, in the note, of the highlights of this word. */
  indexes: number[];
  /** The one that carries the note and the card: the first with a note, else the first with an id, else the first. */
  index: number;
  shown: string;
  /** The highlight as written, for the card front. */
  source: string;
  /** The sentence as {@link sentencesOfMarks} gives it: literal marks escaped, formulas as written. */
  sentence: string;
  note: string;
  /** Known if any of its highlights is, else to learn if any is. */
  status: HighlightStatus;
};

/** The highlights of a note grouped by word, in reading order, for the cards dialog. */
export function cardWords(
  highlights: { text: string; id: string; note: string; status: HighlightStatus; sentence: string }[],
  only?: ReadonlySet<number>,
): CardWord[] {
  const groups = new Map<string, number[]>();
  highlights.forEach((h, i) => {
    const word = foldWord(h.text);
    if (!word) return;
    groups.set(word, [...(groups.get(word) ?? []), i]);
  });
  const out: CardWord[] = [];
  for (const indexes of groups.values()) {
    if (only && !indexes.some((i) => only.has(i))) continue;
    const index = indexes.find((i) => highlights[i].note) ?? indexes.find((i) => highlights[i].id) ?? indexes[0];
    const statuses = indexes.map((i) => highlights[i].status);
    const status: HighlightStatus = statuses.includes("known") ? "known" : statuses.includes("study") ? "study" : "";
    const h = highlights[index];
    out.push({ indexes, index, shown: plainWord(h.text), source: h.text, sentence: h.sentence, note: h.note, status });
  }
  return out;
}
