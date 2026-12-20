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

/** The front of a card for a highlighted word: the word in bold, its sentence below as a quotation. */
export function phraseFront(phrase: string, sentence: string): string {
  const bold = `**${escapeMarkdown(phrase)}**`;
  const quoted = escapeMarkdown(sentence);
  return quoted ? `${bold}\n\n> ${quoted}` : bold;
}
