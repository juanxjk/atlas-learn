// The sentence around a highlight, for the front of a card.

/** A longer sentence than this is left out: a card front is a line of context, and a block can be huge. */
export const MAX_SENTENCE = 500;

const BLOCK = "p, li, blockquote, td, th, h1, h2, h3, h4, h5, h6";
/** What is never text of a sentence: code, formulas not asked for, the link addresses the renderer prints, videos and the tools the app adds under code. */
const SKIPPED = "pre, code, .katex, .md-href, .md-video, [data-note-ui]";

let segmenter: Intl.Segmenter | null | undefined;
function sentences(): Intl.Segmenter | null {
  if (segmenter === undefined)
    segmenter =
      typeof Intl !== "undefined" && "Segmenter" in Intl
        ? new Intl.Segmenter(undefined, { granularity: "sentence" })
        : null;
  return segmenter;
}

type Piece = { segment: string; index: number };
/** The sentences of `text` in order, or the whole text as one when the platform cannot cut it. */
function pieces(text: string): Piece[] {
  const parts = sentences();
  return parts
    ? Array.from(parts.segment(text), ({ segment, index }) => ({ segment, index }))
    : [{ segment: text, index: 0 }];
}

const literal = (text: string) => text.replace(/[\\$*~]/g, "\\$&");

/** The sentence of `pieces` that holds character `index` (a binary search), trimmed and on one line; empty if too long. */
function pick(text: string, list: Piece[], index: number, formulas?: { at: number; tex: string }[]): string {
  let low = 0;
  let high = list.length - 1;
  let found = text;
  let start = 0;
  while (low <= high) {
    const middle = (low + high) >> 1;
    const piece = list[middle];
    if (index < piece.index) high = middle - 1;
    else if (index >= piece.index + piece.segment.length) low = middle + 1;
    else {
      found = piece.segment;
      start = piece.index;
      break;
    }
  }
  if (formulas) {
    let source = "";
    let from = start;
    for (const { at, tex } of formulas) {
      if (at < start || at >= start + found.length) continue;
      source += literal(text.slice(from, at)) + tex;
      from = at + 1;
    }
    found = source + literal(text.slice(from, start + found.length));
  }
  const flat = found.replace(/\s+/g, " ").trim();
  return flat.length > MAX_SENTENCE ? "" : flat;
}

/** The sentence of `text` that holds character `index`, trimmed and on one line; empty if it is longer than `MAX_SENTENCE`. */
export function sentenceAt(text: string, index: number): string {
  return pick(text, pieces(text), index);
}

/** Stands for a formula while a block is cut into sentences: a capital letter, so a sentence may start with it. */
const FORMULA = "Ω";

/**
 * The sentence each rendered highlight is in, in the same order: the text of its block (without code), around the
 * highlight. A formula in `formulas` (its element, and how it is written) is part of it; literal `\ $ * ~` are escaped,
 * so the result reads as source. Each block is read and cut into sentences once, however many highlights it holds.
 */
export function sentencesOfMarks(marks: readonly Element[], formulas: ReadonlyMap<Node, string> = new Map()): string[] {
  const out = marks.map(() => "");
  const blocks = new Map<Element, number[]>();
  marks.forEach((mark, i) => {
    const block = mark.closest(BLOCK) ?? mark.parentElement;
    if (!block) return;
    const list = blocks.get(block);
    if (list) list.push(i);
    else blocks.set(block, [i]);
  });
  for (const [block, list] of blocks) {
    const wanted = new Set(list.map((i) => marks[i]));
    const at = new Map<Element, number>();
    let text = "";
    const written: { at: number; tex: string }[] = [];
    const seen = new Set<Node>();
    const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      let formula: Element | null = node.parentElement;
      while (formula && formula !== block && !formulas.has(formula)) formula = formula.parentElement;
      if (formula === block) formula = null;
      if (formula ? seen.has(formula) : node.parentElement?.closest(SKIPPED)) continue;
      for (let el = node.parentElement; el && el !== block; el = el.parentElement) {
        if (wanted.has(el) && !at.has(el)) at.set(el, text.length);
      }
      if (formula) {
        seen.add(formula);
        written.push({ at: text.length, tex: formulas.get(formula)! });
        text += FORMULA;
      } else text += (node as Text).data;
    }
    const cut = pieces(text);
    for (const i of list) out[i] = pick(text, cut, at.get(marks[i]) ?? 0, written);
  }
  return out;
}

/** The sentence a rendered highlight is in: the text of its block (without code), around the highlight. */
export function sentenceOfMark(mark: Element): string {
  return sentencesOfMarks([mark])[0];
}
