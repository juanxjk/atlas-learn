// Highlights written in the text of a note: `==text==`, or `==text=={blue id=k7f2m9qa}`. The note of a highlight is not
// in the text: it is kept in the database under the id, so it never leaves with the text.
// Pure functions on the Markdown source; nothing here touches the page. See docs/editor.md.

export const HIGHLIGHT_COLORS = ["yellow", "green", "blue", "pink", "orange", "purple"] as const;
export type HighlightColor = (typeof HIGHLIGHT_COLORS)[number] | "";

/** The most characters of a note on a highlight. */
export const MAX_NOTE = 500;
/** The most highlights a note gets when one is added. */
export const MAX_MARKERS = 2000;

/** A highlight found in a note's source. All positions are indexes into that source. */
export interface Marker {
  /** Where the opening `==` starts, and where the whole marker (with its attribute block) ends. */
  from: number;
  to: number;
  /** The highlighted text, without the `==`. */
  textFrom: number;
  textTo: number;
  /** The attribute block `{...}`, or `attrFrom === attrTo` when there is none. */
  attrFrom: number;
  attrTo: number;
  color: HighlightColor;
  /** The key of the note of this highlight, kept in the database; empty when it has none. */
  id: string;
}

const COLOR_NAME = new RegExp(`^(?:${HIGHLIGHT_COLORS.join("|")})$`);
// A letter or digit of a script that uses spaces: `a==b` is not a highlight. Han, kana and Hangul have no spaces, so they do not count.
const WORD = /^(?![\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}])[\p{L}\p{N}]$/u;
const SPACE = /\s/;

/** A line's blockquote markers (`>`, after up to three spaces, with one space after it), at most `limit`, and the rest of the line. */
function quoted(line: string, limit = Infinity): { quotes: number; rest: string } {
  let quotes = 0;
  let rest = line;
  for (let m = /^ {0,3}> ?/.exec(rest); m && quotes < limit; m = /^ {0,3}> ?/.exec(rest)) {
    quotes++;
    rest = rest.slice(m[0].length);
  }
  return { quotes, rest };
}

const LIST_MARKER = /^[ \t]*(?:[-+*]|\d{1,9}[.)])(?=[ \t]|$)/;

/** An opening fence after any list markers: where its run starts, its character and length. A backtick fence has no backtick after it. */
function fenceAfterMarkers(rest: string): { listy: boolean; col: number; char: string; size: number } | null {
  let col = 0;
  let listy = false;
  for (let m = LIST_MARKER.exec(rest); m; m = LIST_MARKER.exec(rest.slice(col))) {
    listy = true;
    col += m[0].length;
  }
  col += /^[ \t]*/.exec(rest.slice(col))![0].length;
  const run = /^(`{3,}|~{3,})/.exec(rest.slice(col));
  if (!run || (run[1][0] === "`" && rest.slice(col + run[1].length).includes("`"))) return null;
  return { listy, col, char: run[1][0], size: run[1].length };
}

/** The characters of the source that are code, formulas or escaped, where `==` means nothing. */
export function masks(body: string): { code: Uint8Array; escaped: Uint8Array } {
  const n = body.length;
  const code = new Uint8Array(n);
  const escaped = new Uint8Array(n);
  // Fenced code blocks, line by line. A fence at the start of a line closes only with a fence that starts a line. One in a
  // quote or a list item (`> ~~~`, `- ~~~`, or indented under a list) closes with a fence indented up to three more than
  // it, after as many `>`, or when a line has fewer `>`: the quote ended, and the code with it.
  let at = 0;
  let fence: { char: string; size: number; quotes: number; col: number; top: boolean } | null = null;
  // Whether a list was seen and not ended by a blank line and a line that starts at the margin: an indented fence belongs to it.
  let listGoesOn = false;
  let blankBefore = true;
  while (at <= n) {
    let end = body.indexOf("\n", at);
    if (end < 0) end = n;
    const line = body.slice(at, end);
    if (fence) {
      const { quotes, rest } = quoted(line, fence.quotes);
      if (quotes === fence.quotes) {
        code.fill(1, at, Math.min(n, end + 1));
        const close = fence.top ? /^( {0,3})(`{3,}|~{3,})\s*$/.exec(line) : /^([ \t]*)(`{3,}|~{3,})\s*$/.exec(rest);
        if (close && close[2][0] === fence.char && close[2].length >= fence.size && (fence.top || close[1].length <= fence.col + 3)) fence = null;
        at = end + 1;
        continue;
      }
      fence = null;
    }
    const top = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    const { quotes, rest } = quoted(line);
    if (top && (top[1][0] !== "`" || !line.slice(top[0].length).includes("`"))) {
      fence = { char: top[1][0], size: top[1].length, quotes: 0, col: 0, top: true };
    } else if (!top) {
      const inner = fenceAfterMarkers(rest);
      if (inner && (quotes > 0 || inner.listy || listGoesOn)) fence = { char: inner.char, size: inner.size, quotes, col: inner.col, top: false };
    }
    if (fence) code.fill(1, at, Math.min(n, end + 1));
    const blank = rest.trim() === "";
    if (!blank) {
      if (LIST_MARKER.test(rest)) listGoesOn = true;
      else if (blankBefore && !/^[ \t]/.test(rest)) listGoesOn = false;
    }
    blankBefore = blank;
    at = end + 1;
  }
  // Indented code: four spaces or a tab after a blank line, unless the text above is a list, whose items are indented too.
  {
    let inList = false;
    let previousBlank = true;
    let inCode = false;
    let at = 0;
    while (at <= n) {
      let end = body.indexOf("\n", at);
      if (end < 0) end = n;
      const line = body.slice(at, end);
      const blank = line.trim() === "";
      const indented = /^( {4}|\t)/.test(line);
      if (!blank && !indented) {
        inList = /^ {0,3}(?:[-*+]|\d{1,9}[.)])\s/.test(line);
        inCode = false;
      } else if (!blank && indented && !inList && (previousBlank || inCode) && !code[at]) {
        inCode = true;
        code.fill(1, at, Math.min(n, end + 1));
      } else if (blank && inCode) {
        // A blank line inside indented code belongs to it when more code follows; harmless to mask either way.
        code.fill(1, at, Math.min(n, end + 1));
      }
      previousBlank = blank;
      at = end + 1;
    }
  }
  // Inline code, then formulas (`$$...$$` and `$...$`), outside what is already code.
  for (let i = 0; i < n; i++) {
    if (code[i]) continue;
    const c = body[i];
    if (c === "\\") {
      i++;
      continue;
    }
    if (c === "`") {
      let size = 1;
      while (body[i + size] === "`") size++;
      const run = "`".repeat(size);
      let j = i + size;
      let found = -1;
      while (j < n) {
        const k = body.indexOf(run, j);
        if (k < 0) break;
        if (body[k + size] !== "`" && body[k - 1] !== "`") {
          found = k;
          break;
        }
        j = k + 1;
      }
      if (found >= 0) {
        code.fill(1, i, found + size);
        i = found + size - 1;
      } else i += size - 1;
    } else if (c === "$") {
      if (body[i + 1] === "$") {
        const k = body.indexOf("$$", i + 2);
        if (k >= 0) {
          code.fill(1, i, k + 2);
          i = k + 1;
        } else i++;
      } else {
        const m = /^\$((?:\\.|[^$\\\n])+?)\$/.exec(body.slice(i, i + 2100));
        if (m) {
          code.fill(1, i, i + m[0].length);
          i += m[0].length - 1;
        }
      }
    }
  }
  // Link addresses, `<autolinks>` and bare addresses: `==` in them is part of the address.
  for (const re of [/\]\([^)\n]*\)/g, /<[a-z][a-z0-9+.-]*:[^>\s]*>/gi, /\bhttps?:\/\/[^\s<>)]*/gi]) {
    for (const m of body.matchAll(re)) code.fill(1, m.index, m.index + m[0].length);
  }
  // A backslash escapes the next character: `\==` is not a marker.
  for (let i = 0; i < n - 1; i++) {
    if (code[i]) continue;
    if (body[i] === "\\") {
      escaped[i] = 1;
      escaped[i + 1] = 1;
      i++;
    }
  }
  return { code, escaped };
}

/** An id is a short opaque key for the note of a highlight, which is kept apart from the text. */
export const HIGHLIGHT_ID = /^[a-z0-9]{4,16}$/;

/** The attribute block that starts at `at` (a `{`), or `null` when it is not a valid one. */
function attributes(body: string, at: number): { end: number; color: HighlightColor; id: string } | null {
  if (body[at] !== "{") return null;
  let i = at + 1;
  let color: HighlightColor = "";
  let id = "";
  let seenColor = false;
  let seenId = false;
  for (;;) {
    while (body[i] === " ") i++;
    if (body[i] === "}") return { end: i + 1, color, id };
    if (body.startsWith("id=", i)) {
      if (seenId) return null;
      const token = /^[a-z0-9]+/.exec(body.slice(i + 3, i + 3 + 17))?.[0] ?? "";
      if (!HIGHLIGHT_ID.test(token)) return null;
      id = token;
      seenId = true;
      i += 3 + token.length;
      continue;
    }
    const word = /^[a-z]+/.exec(body.slice(i, i + 12))?.[0];
    if (!word || !COLOR_NAME.test(word) || seenColor) return null;
    color = word as HighlightColor;
    seenColor = true;
    i += word.length;
  }
}

/** Every highlight of a note, in reading order. Anything that is not a valid marker is plain text. */
export function parseMarkers(body: string): Marker[] {
  const found: Marker[] = [];
  if (!body.includes("==")) return found;
  const { code, escaped } = masks(body);
  const n = body.length;
  let i = 0;
  while (i < n - 1) {
    if (body[i] !== "=" || body[i + 1] !== "=" || code[i] || escaped[i] || escaped[i + 1]) {
      i++;
      continue;
    }
    // An opener is not part of a longer run of `=`, does not follow a letter or digit, and is followed by text.
    const after = body[i + 2];
    if (body[i - 1] === "=" || after === undefined || after === "=" || SPACE.test(after) || (i > 0 && WORD.test(body[i - 1]))) {
      i++;
      continue;
    }
    let close = -1;
    for (let j = i + 3; j < n - 1; j++) {
      const c = body[j];
      if (c === "\n") break;
      if (code[j] && !escaped[j]) {
        // Code or a formula inside is not allowed in a highlight.
        close = -2;
        break;
      }
      if (c === "=" && body[j + 1] === "=" && !escaped[j] && !escaped[j + 1]) {
        const before = body[j - 1];
        const next = body[j + 2];
        if (before === "=" || SPACE.test(before) || next === "=" || (next !== undefined && WORD.test(next))) {
          // A run of three or more, a space before, or a letter after is not a closer.
          if (next === "=") while (body[j + 1] === "=") j++;
          continue;
        }
        close = j;
        break;
      }
    }
    if (close < 0) {
      i++;
      continue;
    }
    const attrs = attributes(body, close + 2);
    const textFrom = i + 2;
    const end = attrs ? attrs.end : close + 2;
    found.push({
      from: i,
      to: end,
      textFrom,
      textTo: close,
      attrFrom: close + 2,
      attrTo: end,
      color: attrs?.color ?? "",
      id: attrs?.id ?? "",
    });
    i = end;
  }
  return found;
}

/** `{blue id=k7f2m9qa}` for a color and an id, or an empty string when there is neither. */
export function formatAttributes(color: HighlightColor, id: string): string {
  const parts: string[] = [];
  if (color) parts.push(color);
  if (id) parts.push(`id=${id}`);
  return parts.length ? `{${parts.join(" ")}}` : "";
}

/** The source of a note with every id taken out, for copying: the markers, their text and colors stay. */
export function stripIds(body: string): string {
  const markers = parseMarkers(body).filter((m) => m.id !== "");
  if (markers.length === 0) return body;
  let out = "";
  let at = 0;
  for (const m of markers) {
    out += body.slice(at, m.attrFrom) + formatAttributes(m.color, "");
    at = m.attrTo;
  }
  return out + body.slice(at);
}

/** A new id that no highlight of the note uses yet. */
export function newHighlightId(taken: ReadonlySet<string>): string {
  const alphabet = "abcdefghijklmnopqrstuvwxyz0123456789";
  for (;;) {
    const bytes = crypto.getRandomValues(new Uint8Array(8));
    const id = [...bytes].map((b) => alphabet[b % alphabet.length]).join("");
    if (!taken.has(id)) return id;
  }
}
