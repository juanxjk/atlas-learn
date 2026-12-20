// The sentence around a highlight, for the front of a card.

/** A longer sentence than this is left out: a card front is a line of context, and a block can be huge. */
export const MAX_SENTENCE = 500;

const BLOCK = "p, li, blockquote, td, th, h1, h2, h3, h4, h5, h6";
/** What is never text of a sentence: code, formulas and the link addresses the renderer prints. */
const SKIPPED = "pre, code, .katex, .md-href";

let segmenter: Intl.Segmenter | null | undefined;
function sentences(): Intl.Segmenter | null {
  if (segmenter === undefined) segmenter = typeof Intl !== "undefined" && "Segmenter" in Intl ? new Intl.Segmenter(undefined, { granularity: "sentence" }) : null;
  return segmenter;
}

/** The sentence of `text` that holds character `index`, trimmed and on one line; empty if it is longer than `MAX_SENTENCE`. */
export function sentenceAt(text: string, index: number): string {
  let found = text;
  const parts = sentences();
  if (parts) {
    for (const { segment, index: from } of parts.segment(text)) {
      if (index >= from && index < from + segment.length) {
        found = segment;
        break;
      }
    }
  }
  const flat = found.replace(/\s+/g, " ").trim();
  return flat.length > MAX_SENTENCE ? "" : flat;
}

/** The sentence a rendered highlight is in: the text of its block (without code and formulas), around the highlight. */
export function sentenceOfMark(mark: Element): string {
  const block = mark.closest(BLOCK) ?? mark.parentElement;
  if (!block) return "";
  let text = "";
  let at = -1;
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.parentElement?.closest(SKIPPED)) continue;
    if (at < 0 && mark.contains(node)) at = text.length;
    text += (node as Text).data;
  }
  return sentenceAt(text, Math.max(0, at));
}
