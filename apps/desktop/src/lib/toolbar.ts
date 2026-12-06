// Text changes behind the editor's formatting buttons.
export type Format = "bold" | "italic" | "heading" | "list" | "code" | "formula";

export type Change = { from: number; to: number; insert: string; anchor: number; head: number };

export const formats: { id: Format; label: string }[] = [
  { id: "bold", label: "Bold" },
  { id: "italic", label: "Italic" },
  { id: "heading", label: "Heading" },
  { id: "list", label: "List" },
  { id: "code", label: "Code" },
  { id: "formula", label: "Formula" },
];

/** Puts marks around the selection and keeps the inner text selected. */
function wrap(doc: string, from: number, to: number, open: string, close = open): Change {
  const text = doc.slice(from, to);
  const anchor = from + open.length;
  return { from, to, insert: open + text + close, anchor, head: anchor + text.length };
}

/** Like `wrap`, leaving surrounding spaces and line breaks outside the marks. */
function inline(doc: string, from: number, to: number, mark: string): Change {
  const text = doc.slice(from, to);
  if (!text.trim()) return wrap(doc, from, to, mark);
  return wrap(doc, from + text.length - text.trimStart().length, to - (text.length - text.trimEnd().length), mark);
}

/** Starts every selected line with a mark. */
function prefix(doc: string, from: number, to: number, mark: string): Change {
  // lastIndexOf treats -1 as 0, which would skip an empty first line.
  const start = from === 0 ? 0 : doc.lastIndexOf("\n", from - 1) + 1;
  const found = doc.indexOf("\n", to);
  const end = found === -1 ? doc.length : found;
  const lines = doc.slice(start, end);
  const insert = lines.split("\n").map((line) => mark + line).join("\n");
  return { from: start, to: end, insert, anchor: start + insert.length, head: start + insert.length };
}

/** A fenced block around the selection, starting and ending on its own lines. */
export function codeBlock(doc: string, from: number, to: number, language = ""): Change {
  const before = from === 0 || doc[from - 1] === "\n" ? "" : "\n";
  const after = to === doc.length || doc[to] === "\n" ? "" : "\n";
  return wrap(doc, from, to, `${before}\`\`\`${language}\n`, `\n\`\`\`${after}`);
}

export function format(kind: Format, doc: string, from: number, to: number): Change {
  switch (kind) {
    case "bold":
      return inline(doc, from, to, "**");
    case "italic":
      return inline(doc, from, to, "*");
    case "formula":
      return inline(doc, from, to, "$");
    case "heading":
      return prefix(doc, from, to, "## ");
    case "list":
      return prefix(doc, from, to, "- ");
    case "code": {
      const block = doc.slice(from, to).includes("\n") || from === to;
      return block ? codeBlock(doc, from, to) : wrap(doc, from, to, "`");
    }
  }
}
