import { splitFormulas } from "./highlightSyntax";

/**
 * Makes text show as itself when it is read as Markdown: no formula, emphasis, code, link, HTML, highlight, heading,
 * list or table. Line breaks and runs of spaces become one space, so the text stays one line and cannot start a block
 * (an indented code block, a second paragraph).
 */
export function escapeMarkdown(text: string): string {
  const flat = text.replace(/\s+/g, " ").trim();
  return flat
    .replace(/[\\`*_[\]<>#|$&~=]/g, "\\$&")
    .replace(/^([-+])/, "\\$1")
    .replace(/^(\d+)([.)])/, "$1\\$2");
}

/** Escapes what is not a formula in a highlight's text, or in a sentence, so that a card draws the formulas. */
function escapeAround(text: string): string {
  const parts = splitFormulas(text).map((p) => {
    if (p.tex) return p.text;
    const plain = p.text.replace(/\\(.)|[*~]/gsu, "$1");
    // The spaces at the ends stay: they part the text from a formula.
    const inner = plain.trim();
    if (!inner) return plain ? " " : "";
    return (/^\s/.test(plain) ? " " : "") + escapeMarkdown(inner) + (/\s$/.test(plain) ? " " : "");
  });
  return parts.join("").trim();
}

/** The front of a card for a highlighted word: the word in bold, its sentence below as a quotation. Both are plain text. */
export function phraseFront(phrase: string, sentence: string): string {
  return front(escapeMarkdown(phrase), escapeMarkdown(sentence));
}

const front = (word: string, sentence: string, bold = true) => {
  const shown = bold ? `**${word}**` : word;
  return sentence ? `${shown}\n\n> ${sentence}` : shown;
};

/**
 * {@link phraseFront} for a highlight as it is written in a note, and a sentence of `sentencesOfMarks`: in both, `\x` is
 * the character itself and `$...$` a formula, which the card draws.
 */
export function sourceFront(phrase: string, sentence: string): string {
  // Markdown would pair the bold's stars with a star in a formula and break it.
  const bold = !splitFormulas(phrase).some((p) => p.tex && p.text.includes("*"));
  return front(escapeAround(phrase), escapeAround(sentence), bold);
}
