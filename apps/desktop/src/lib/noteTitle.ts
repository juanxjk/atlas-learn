// A note needs a title to be stored, so one left empty is made from the note itself.

/** The longest title the core accepts (`MAX_TITLE` in `crates/core/src/format.rs`). */
export const MAX_NOTE_TITLE = 120;

const CONTROL = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f]/g;

/** Plain text of one Markdown line: no heading, quote, list or emphasis marks, links reduced to their text. */
function plain(line: string): string {
  return line
    .replace(/^\s*(?:>\s*)*(?:#{1,6}\s+|[-*+]\s+(?:\[[ xX]\]\s+)?|\d+[.)]\s+)?/, "")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[*_`~]+/g, "")
    .replace(CONTROL, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** The title to save: the one typed, else the first line of text in the body, else `fallback`. */
export function noteTitle(title: string, body: string, fallback: string): string {
  const cut = (text: string) => Array.from(text.normalize("NFC")).slice(0, MAX_NOTE_TITLE).join("").trim();
  const typed = cut(title.replace(CONTROL, " ").replace(/\s+/g, " "));
  if (typed) return typed;
  let fenced = false;
  for (const line of body.split("\n")) {
    if (/^\s*(```|~~~)/.test(line)) {
      fenced = !fenced;
      continue;
    }
    if (fenced || /^\s*([-*_=])(\s*\1){2,}\s*$/.test(line)) continue;
    const text = cut(plain(line));
    if (text) return text;
  }
  return cut(fallback);
}
