// Changing the highlights of a note by changing its Markdown source. Every function takes the source and
// returns the new source; none touches the page. A highlight is `==text==` with an optional `{color note="…"}`.
import { type HighlightColor, MAX_MARKERS, MAX_NOTE, formatAttributes, masks, parseMarkers } from "./highlightSyntax";

export type Edit = { ok: true; body: string; count: number } | { ok: false; reason: "none" | "limit" | "touching" | "invalid" };

/** A highlight in the "plain" text: the source with every marker's `==` and attribute block taken out. */
interface Span {
  a: number;
  b: number;
  color: HighlightColor;
  note: string;
}

/** The plain text of a source, its highlights as spans of it, and a way to carry a source position over to it. */
function toPlain(body: string) {
  const markers = parseMarkers(body);
  const cuts: [number, number][] = [];
  for (const m of markers) cuts.push([m.from, m.textFrom], [m.textTo, m.to]);
  let plain = "";
  let at = 0;
  for (const [from, to] of cuts) {
    plain += body.slice(at, from);
    at = to;
  }
  plain += body.slice(at);
  const map = (index: number) => {
    let removed = 0;
    for (const [from, to] of cuts) {
      if (index <= from) break;
      removed += Math.min(index, to) - from;
    }
    return index - removed;
  };
  const spans: Span[] = markers.map((m) => ({ a: map(m.textFrom), b: map(m.textTo), color: m.color, note: m.note }));
  return { plain, map, spans };
}

const PREFIX = /^[ \t]*(?:>[ \t]*)*(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)?(?:\[[ xX]\][ \t]+)?(?:#{1,6}[ \t]+)?/;

/**
 * The pieces of [from, to) of the plain text that a highlight can cover: one per line and per table cell, without
 * the spaces around it, the marks that start a list item, quote or heading, code and formulas.
 */
function pieces(plain: string, from: number, to: number): [number, number][] {
  const { code } = masks(plain);
  const out: [number, number][] = [];
  let lineStart = from === 0 ? 0 : plain.lastIndexOf("\n", from - 1) + 1;
  while (lineStart <= to && lineStart <= plain.length) {
    let lineEnd = plain.indexOf("\n", lineStart);
    if (lineEnd < 0) lineEnd = plain.length;
    const line = plain.slice(lineStart, lineEnd).replace(/\r$/, "");
    const lineTo = lineStart + line.length;
    const isTable = /^\s*\|/.test(line);
    // Rows that hold no text: a table's separator, a rule, a setext underline.
    const separator = (/^[\s|:-]+$/.test(line) && line.includes("-") && (line.includes("|") || /^\s*-{3,}\s*$/.test(line))) || /^\s*([-*_]\s*){3,}$/.test(line) || /^\s*(=+|-+)\s*$/.test(line);
    if (!separator && lineStart < to && lineTo >= from) {
      let a = Math.max(from, lineStart);
      if (a === lineStart) a += PREFIX.exec(line)?.[0].length ?? 0;
      const b = Math.min(to, lineTo);
      const cells: [number, number][] = [];
      if (isTable) {
        let cellStart = a;
        for (let i = a; i <= b; i++) {
          if (i === b || (plain[i] === "|" && plain[i - 1] !== "\\")) {
            cells.push([cellStart, i]);
            cellStart = i + 1;
          }
        }
      } else cells.push([a, b]);
      for (const [ca, cb] of cells) {
        // Without code and formulas: what is left between them.
        let i = ca;
        while (i < cb) {
          while (i < cb && code[i]) i++;
          const start = i;
          while (i < cb && !code[i]) i++;
          if (i > start) out.push([start, i]);
        }
      }
    }
    if (lineEnd >= plain.length) break;
    lineStart = lineEnd + 1;
  }
  const trimmedPieces: [number, number][] = [];
  for (const [a0, b0] of out) {
    let a = a0;
    let b = b0;
    while (a < b && /\s/.test(plain[a])) a++;
    while (b > a && /\s/.test(plain[b - 1])) b--;
    // A hard break written as a backslash at the end of a line is not text.
    if (b > a && plain[b - 1] === "\\" && (b === plain.length || plain[b] === "\n" || plain[b] === "\r")) b--;
    if (b > a) trimmedPieces.push(hoist(plain, a, b));
  }
  return trimmedPieces;
}

const count = (text: string, part: string) => (part ? text.split(part).length - 1 : 0);
const MARKS = "*_~";

/**
 * Moves the ends of a piece outward over the formatting marks (`**`, `*`, `_`, `~~`) that sit right against it when
 * the piece holds the other half of them, so a highlight never starts inside bold text and ends outside it: the
 * markers stay balanced with the formatting.
 */
function hoist(plain: string, from: number, to: number): [number, number] {
  let a = from;
  let b = to;
  for (;;) {
    let k = a;
    while (k > 0 && MARKS.includes(plain[k - 1])) k--;
    if (k === a || count(plain.slice(a, b), plain.slice(k, a)) % 2 === 0) break;
    a = k;
  }
  for (;;) {
    let k = b;
    while (k < plain.length && MARKS.includes(plain[k])) k++;
    if (k === b || count(plain.slice(a, b), plain.slice(b, k)) % 2 === 0) break;
    b = k;
  }
  return [a, b];
}

const clean = (note: string) => note.replace(/\s+/g, " ").trim();
const noteOf = (note: string) => [...clean(note)].slice(0, MAX_NOTE).join("");

/** The source again from the plain text and the highlights of it, or why it cannot be. */
function build(plain: string, spans: Span[]): Edit {
  const ordered = spans.filter((s) => s.b > s.a).sort((x, y) => x.a - y.a || x.b - y.b);
  const merged: Span[] = [];
  for (const span of ordered) {
    const last = merged[merged.length - 1];
    if (last && span.a < last.b) return { ok: false, reason: "invalid" };
    if (last && span.a === last.b) {
      // Two highlights with nothing between cannot be written; with the same look they are one.
      if (last.color === span.color && last.note === span.note) {
        last.b = span.b;
        continue;
      }
      return { ok: false, reason: "touching" };
    }
    merged.push({ ...span });
  }
  if (merged.length > MAX_MARKERS) return { ok: false, reason: "limit" };
  let body = "";
  let at = 0;
  for (const span of merged) {
    body += plain.slice(at, span.a) + "==" + plain.slice(span.a, span.b) + "==" + formatAttributes(span.color, span.note);
    at = span.b;
  }
  body += plain.slice(at);
  // What was written must read back as exactly these highlights.
  const back = parseMarkers(body);
  const same =
    back.length === merged.length &&
    back.every((m, i) => body.slice(m.textFrom, m.textTo) === plain.slice(merged[i].a, merged[i].b) && m.color === merged[i].color && m.note === clean(merged[i].note));
  return same ? { ok: true, body, count: merged.length } : { ok: false, reason: "invalid" };
}

/** The highlights with the part [a, b) taken out of them: a highlight it cuts through becomes two. */
function carve(spans: Span[], a: number, b: number): Span[] {
  const out: Span[] = [];
  for (const span of spans) {
    if (span.b <= a || span.a >= b) out.push(span);
    else {
      if (span.a < a) out.push({ ...span, b: a });
      if (span.b > b) out.push({ ...span, a: b });
    }
  }
  return out;
}

/** Trims the spaces off the ends of the spans of the plain text, and drops one when nothing is left. */
function tidy(plain: string, spans: Span[]): Span[] {
  const out: Span[] = [];
  for (const span of spans) {
    let { a, b } = span;
    while (a < b && /\s/.test(plain[a])) a++;
    while (b > a && /\s/.test(plain[b - 1])) b--;
    if (b > a) out.push({ ...span, a, b });
  }
  return out;
}

function paintPlain(plain: string, spans: Span[], ranges: [number, number][], color: HighlightColor, note: string): Edit {
  let next = spans;
  const fresh: Span[] = [];
  for (const [from, to] of ranges) {
    for (const [a, b] of pieces(plain, from, to)) fresh.push({ a, b, color, note: noteOf(note) });
  }
  fresh.sort((x, y) => x.a - y.a);
  if (fresh.length === 0) return { ok: false, reason: "none" };
  for (const span of fresh) {
    next = carve(next, span.a, span.b);
    next.push(span);
  }
  return build(plain, tidy(plain, next));
}

/**
 * Highlights the source range [from, to) in a color and with a note. What it covers of other highlights is
 * taken from them, as a marker pen paints: the new one wins and the old one keeps the rest.
 */
export function paint(body: string, from: number, to: number, color: HighlightColor = "", note = ""): Edit {
  return paintAll(body, [[from, to]], color, note);
}

/** The same for several ranges at once. */
export function paintAll(body: string, ranges: [number, number][], color: HighlightColor = "", note = ""): Edit {
  const { plain, map, spans } = toPlain(body);
  return paintPlain(plain, spans, ranges.map(([from, to]) => [map(from), map(to)] as [number, number]), color, note);
}

/** Takes the highlighting off the source range [from, to): a highlight it cuts through keeps what is outside. */
export function erase(body: string, from: number, to: number): Edit {
  const { plain, map, spans } = toPlain(body);
  const a = map(from);
  const b = map(to);
  if (!spans.some((s) => s.a < b && s.b > a)) return { ok: false, reason: "none" };
  return build(plain, tidy(plain, carve(spans, a, b)));
}

/** Takes a whole highlight off, by its number in the note. */
export function removeMarker(body: string, index: number): Edit {
  return removeMarkers(body, [index]);
}

/** Takes several whole highlights off at once. */
export function removeMarkers(body: string, indexes: number[]): Edit {
  const { plain, spans } = toPlain(body);
  const gone = new Set(indexes);
  if (![...gone].some((i) => spans[i])) return { ok: false, reason: "none" };
  return build(plain, spans.filter((_, i) => !gone.has(i)));
}

/** Changes the color and the note of a highlight, by its number. `undefined` leaves one as it is. */
export function changeMarker(body: string, index: number, change: { color?: HighlightColor; note?: string }): Edit {
  const { plain, spans } = toPlain(body);
  if (!spans[index]) return { ok: false, reason: "none" };
  const next = spans.map((s, i) => (i === index ? { ...s, color: change.color ?? s.color, note: change.note === undefined ? s.note : noteOf(change.note) } : s));
  return build(plain, next);
}

/** Changes the color of several highlights at once. */
export function colorMarkers(body: string, indexes: number[], color: HighlightColor): Edit {
  const { plain, spans } = toPlain(body);
  const chosen = new Set(indexes);
  if (![...chosen].some((i) => spans[i])) return { ok: false, reason: "none" };
  return build(plain, spans.map((s, i) => (chosen.has(i) ? { ...s, color } : s)));
}

const WORDISH = /[\p{L}\p{N}\p{M}]/u;
const SCRIPTLESS = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u;

/** Where `text` is in the plain text, as whole words, outside code and formulas, on one line. */
function matchesIn(plain: string, text: string): [number, number][] {
  const needle = text.trim();
  if (!needle || needle.includes("\n")) return [];
  const { code } = masks(plain);
  const found: [number, number][] = [];
  const word = (c: string | undefined) => c !== undefined && WORDISH.test(c) && !SCRIPTLESS.test(c);
  // Case-insensitive without changing lengths (lowercasing "İ" would).
  const finder = new RegExp(needle.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
  for (const hit of plain.matchAll(finder)) {
    const at = hit.index;
    const end = at + hit[0].length;
    if (word(plain[at - 1]) && word(plain[at])) continue;
    if (word(plain[end]) && word(plain[end - 1])) continue;
    if (code.subarray(at, end).some((c) => c)) continue;
    found.push([at, end]);
  }
  return found;
}

/** Where a source position is in the plain text (the source without any marker syntax): it does not move when a highlight is added before it. */
export function plainPosition(body: string, index: number): number {
  let removed = 0;
  for (const m of parseMarkers(body)) {
    for (const [from, to] of [[m.from, m.textFrom], [m.textTo, m.to]]) {
      if (index > from) removed += Math.min(index, to) - from;
    }
  }
  return index - removed;
}

/** How many times `text` is in the note as whole words outside code and formulas, highlighted or not. */
export function countOccurrences(body: string, text: string): number {
  return matchesIn(toPlain(body).plain, text).length;
}

/** Highlights every occurrence of `text` in the note (whole words, outside code and formulas). */
export function paintEvery(body: string, text: string, color: HighlightColor = "", note = ""): Edit {
  const { plain, spans } = toPlain(body);
  return paintPlain(plain, spans, matchesIn(plain, text), color, note);
}
