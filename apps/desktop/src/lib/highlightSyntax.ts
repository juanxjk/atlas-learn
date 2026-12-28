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
/** A web address: a marker may close right against it, as in text of a script without spaces. */
export const WEB_ADDRESS = /^https?:\/\//i;

/** Skips the spaces and tabs of `s` from `i`, at column `col`: a tab goes on to the next multiple of four. */
function skipSpaces(s: string, i: number, col: number): { i: number; col: number } {
  for (; i < s.length; i++) {
    if (s[i] === " ") col++;
    else if (s[i] === "\t") col += 4 - (col % 4);
    else break;
  }
  return { i, col };
}

const LIST_MARKER = /^(?:[-+*]|\d{1,9}[.)])(?=[ \t]|$)/;
const MAX_CONTAINERS = 32;
// After a line of text, only these start a list: the line is text going on otherwise (`2) x`, `-` alone).
const INTERRUPTING_MARKER = /^(?:[-+*]|1[.)])[ \t]+[^ \t]/;
const RULE = /^(?:(?:-[ \t]*){3,}|(?:_[ \t]*){3,}|(?:\*[ \t]*){3,})$/;
const HEADING = /^#{1,6}(?:\s|$)/;
const BLANK = /^\s*$/;
// HTML blocks, as marked reads them: block tags start one anywhere, any other lone tag only where no text goes on.
const HTML_BLOCK_TAGS =
  "address|article|aside|base|basefont|blockquote|body|caption|center|col|colgroup|dd|details|dialog|dir|div|dl|dt|fieldset|figcaption|figure|footer|form|frame|frameset|h[1-6]|head|header|hr|html|iframe|legend|li|link|main|menu|menuitem|meta|nav|noframes|ol|optgroup|option|p|param|search|section|summary|table|tbody|td|tfoot|th|thead|title|tr|track|ul";
// All three are matched against the line in ASCII lower case, as marked matches them without regard to case.
const HTML_BLOCK = new RegExp(`^</?(?:${HTML_BLOCK_TAGS})(?:[ \\t]|/?>|$)`);
const HTML_LONE_BLOCK = new RegExp(`^</?(?:${HTML_BLOCK_TAGS})$`);
const HTML_TAG =
  /^(?:<[a-z][a-z0-9-]*(?:[ \t]+[a-z:_][a-z0-9_.:-]*(?:[ \t]*=[ \t]*(?:"[^"]*"|'[^']*'|[^ \t"'=<>`]+))?)*[ \t]*\/?>|<\/[a-z][a-z0-9-]*[ \t]*>)[ \t]*$/;
/** The 26 ASCII capitals in lower case, nothing else (a Kelvin sign is no `k`). */
const lowerAscii = (s: string) => s.replace(/[A-Z]/g, (c) => c.toLowerCase());

/**
 * HTML that starts a line, or null. `end` is the lower-cased text that ends it, an empty string for a blank line, or null
 * when it ends on this line; `overBlank` when a block tag alone on its line also goes on over the blank line after it.
 */
function htmlStart(line: string, textBefore: boolean): { end: string | null; overBlank: boolean } | null {
  if (line[0] !== "<") return null;
  const lower = lowerAscii(line);
  const raw = /^<(script|pre|style|textarea)(?:[ \t>]|$)/.exec(lower);
  const [end, from] = raw
    ? [`</${raw[1]}>`, 1]
    : lower.startsWith("<!--")
      ? ["-->", 2]
      : lower.startsWith("<?")
        ? ["?>", 2]
        : lower.startsWith("<![cdata[")
          ? ["]]>", 9]
          : /^<![a-z]/.test(lower)
            ? [">", 2]
            : ["", 0];
  if (end !== "") return { end: lower.includes(end, from) ? null : end, overBlank: false };
  if (HTML_BLOCK.test(lower)) return { end: "", overBlank: HTML_LONE_BLOCK.test(lower) };
  return !textBefore && HTML_TAG.test(lower) ? { end: "", overBlank: false } : null;
}

/** Whether a line that starts with `s` ends a paragraph: a fence, a heading, HTML, a quote, a list marker or a rule. */
function startsBlock(s: string): boolean {
  const run = /^(`{3,}|~{3,})/.exec(s);
  if (run && (run[1][0] !== "`" || !s.slice(run[1].length).includes("`"))) return true;
  return HEADING.test(s) || s[0] === ">" || LIST_MARKER.test(s) || RULE.test(s) || htmlStart(s, true) !== null;
}

/** A fence, a heading or a rule at the start of `s`, after at most three spaces. */
function fenceHeadingOrRule(s: string): boolean {
  const t = /^ {0,3}/.exec(s)![0].length;
  const run = /^(`{3,}|~{3,})/.exec(s.slice(t));
  return (
    (run !== null && (run[1][0] !== "`" || !s.slice(t + run[1].length).includes("`"))) ||
    HEADING.test(s.slice(t)) ||
    RULE.test(s.slice(t))
  );
}

/**
 * Whether a line of an item's text, cut where the item's text starts (as marked cuts it), keeps a less indented line from
 * going on with it: it looks like indented code, a fence, a heading, block HTML or a rule, with or without the list
 * markers and `>` before it.
 */
function endsLazy(cut: string): boolean {
  const lead = skipSpaces(cut, 0, 0);
  if (lead.col >= 4 || fenceHeadingOrRule(cut) || (lead.i <= 3 && htmlStart(cut.slice(lead.i), true))) return true;
  return fenceHeadingOrRule(cut.replace(/^(?: {0,3}(?:(?:[*+-]|\d{1,9}[.)])[ \t]+|>[ \t]?))+/, ""));
}

/** `text`, which starts at column `col`, with each tab written as the spaces it stands for. */
function spread(text: string, col: number): string {
  if (!text.includes("\t")) return text;
  let out = "";
  for (const c of text) out += c === "\t" ? " ".repeat(4 - ((col + out.length) % 4)) : c;
  return out;
}

/** Where the inline formula (`$...$`) that starts at `i` ends, or -1: the rule `markdown.ts` draws formulas by. */
export function formulaAt(text: string, i: number): number {
  const m = /^\$((?:\\.|[^$\\\n])+?)\$/.exec(text.slice(i, i + 2100));
  return m ? i + m[0].length : -1;
}

/**
 * The text of a highlight cut into its inline formulas and the rest. An escaped `\$` and a `$$` start no formula.
 */
export function splitFormulas(text: string): { tex: boolean; text: string }[] {
  const out: { tex: boolean; text: string }[] = [];
  let from = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "\\" || (text[i] === "$" && text[i + 1] === "$")) {
      i++;
      continue;
    }
    const end = text[i] === "$" ? formulaAt(text, i) : -1;
    if (end < 0) continue;
    if (i > from) out.push({ tex: false, text: text.slice(from, i) });
    out.push({ tex: true, text: text.slice(i, end) });
    from = end;
    i = end - 1;
  }
  if (from < text.length) out.push({ tex: false, text: text.slice(from) });
  return out;
}

/**
 * Where link addresses end. The function given back takes the position after a `](` and returns the one after the `)`
 * that closes the link, or 0 when there is none. It reads as Marked does: an address without spaces, its brackets in
 * pairs to any depth, or `<...>`, then an optional title. An address with a bracket left open ends at its first `)`.
 * Every answer comes from tables filled once, so a long run of `](` is read once.
 */
function linkEnds(s: string): (from: number) => number {
  const n = s.length;
  const table = () => new Int32Array(n + 3).fill(n);
  // From each position: the next one that is no space, the next space, the next `)` of any kind, where the address
  // that starts there stops, and the next `>` or `<`.
  const [solid, space, paren, stop, angle] = [table(), table(), table(), table(), table()];
  // The next unescaped `"`, `'` and `)` on the line, which close a title.
  const closers: Record<string, Int32Array> = { '"': table(), "'": table(), "(": table() };
  const escaped = new Uint8Array(n + 1);
  for (let i = 1; i <= n; i++) escaped[i] = s[i - 1] === "\\" && !escaped[i - 1] ? 1 : 0;
  for (let i = n - 1; i >= 0; i--) {
    const c = s[i];
    const line = c === "\n" || c === "\r";
    const blank = SPACE.test(c);
    solid[i] = blank && !line ? solid[i + 1] : i;
    space[i] = blank ? i : space[i + 1];
    paren[i] = c === ")" ? i : paren[i + 1];
    angle[i] = line ? n : c === ">" || c === "<" ? i : angle[i + 1];
    for (const open in closers)
      closers[open][i] = line ? n : c === (open === "(" ? ")" : open) && !escaped[i] ? i : closers[open][i + 1];
    if (blank || c === ")") stop[i] = i;
    else if (c === "\\" && i + 1 < n && !SPACE.test(s[i + 1])) stop[i] = stop[i + 2];
    else if (c === "(") stop[i] = s[stop[i + 1]] === ")" ? stop[stop[i + 1] + 1] : stop[i + 1];
    else stop[i] = stop[i + 1];
  }
  /** After the address: spaces, maybe a title, spaces and the `)`. */
  const close = (after: number) => {
    let i = solid[after];
    if (s[i] === ")") return i + 1;
    if (i === after || !(s[i] in closers)) return 0;
    const end = closers[s[i]][i + 1];
    if (end >= n) return 0;
    i = solid[end + 1];
    return s[i] === ")" ? i + 1 : 0;
  };
  return (from) => {
    const start = solid[from];
    if (s[start] === "<" && s[angle[start + 1]] === ">") {
      const end = close(angle[start + 1] + 1);
      if (end) return end;
    }
    const end = close(stop[start]);
    if (end) return end;
    return paren[start] < space[start] ? paren[start] + 1 : 0;
  };
}

/**
 * The characters of the source that are code, formulas or escaped, where `==` means nothing. `formula` tells the
 * inline formulas (`$...$`) apart, which a highlight may hold whole: for each of their characters, where the formula
 * starts plus one, and 0 for every other character.
 */
export function masks(body: string): {
  code: Uint8Array;
  escaped: Uint8Array;
  formula: Int32Array;
  bare: [number, number][];
} {
  const n = body.length;
  const code = new Uint8Array(n);
  const escaped = new Uint8Array(n);
  const formula = new Int32Array(n);
  // Lines of HTML blocks, shown as they are: no inline code or formula in them.
  const raw = new Uint8Array(n + 1);
  // The lines that start a new block rather than go on with the text above: inline code never runs over one.
  const starts = new Uint8Array(n + 1);
  // Blocks, line by line, as Markdown reads them: a stack of the quotes and list items still open, the outermost first.
  // Each line goes on in as many of them as it can, may open more, and then holds one leaf: code, HTML or text.
  // An item's `width` is how far its text is indented past the text of what holds it; a quote has width 0.
  let at = 0;
  let stack: { quote: boolean; width: number; empty: boolean }[] = [];
  let fence: { char: string; size: number } | null = null;
  let html: { end: string; overBlank: boolean; depth: number } | null = null;
  // The line before was text that goes on (a paragraph); and how it looked inside each container, as Marked reads one
  // level at a time: how far its first character is past that level's text, and the text from there.
  let text = false;
  let last: { indent: number; text: string }[] = [];
  while (at <= n) {
    // A line ends with `\n`, `\r\n` or a lone `\r`, as Marked reads it.
    let end = at;
    while (end < n && body[end] !== "\n" && body[end] !== "\r") end++;
    const next = end + (body[end] === "\r" && body[end + 1] === "\n" ? 2 : 1);
    const line = body.slice(at, end);
    const lineEnd = Math.min(n, next);
    // `i` is the next character that is no space or tab, at column `col`; the open container's text starts at `base`.
    let { i, col } = skipSpaces(line, 0, 0);
    let base = 0;
    const quoteHere = () => col - base <= 3 && line[i] === ">";
    const enterQuote = () => {
      base = col + 1 + (line[i + 1] === " " || line[i + 1] === "\t" ? 1 : 0);
      ({ i, col } = skipSpaces(line, i + 1, col + 1));
    };
    const views: typeof last = [];
    const view = () => views.push({ indent: col - base, text: line.slice(i) });
    view();
    // Whether Marked keeps a line left of an item's text in the item: nothing blank above it, it starts no block, and
    // the line above is no code, fence, heading, HTML or rule. Each answer is kept: nested items mostly ask the same.
    let block: boolean | null = null;
    let asked: { text: string; pad: number; lazy: boolean } | null = null;
    const stays = (depth: number, width: number) => {
      const above = last[Math.min(depth, last.length - 1)];
      if (above === undefined || BLANK.test(above.text)) return false;
      if (col - base <= 3 && (block ??= startsBlock(line.slice(i)))) return false;
      // Marked cuts the line above by the item's width, even into its characters.
      const pad = Math.max(0, above.indent - width);
      const cut = Math.max(0, width - above.indent);
      const text = cut === 0 ? above.text : spread(above.text, above.indent).slice(cut);
      if (asked === null || asked.text !== text || asked.pad !== pad)
        asked = { text, pad, lazy: !endsLazy(" ".repeat(pad) + text) };
      return asked.lazy;
    };
    let matched = 0;
    for (const c of stack) {
      if (c.quote) {
        if (!quoteHere()) break;
        enterQuote();
        block = null;
      } else {
        const none = BLANK.test(line.slice(i));
        if (!none && col - base >= c.width) base += c.width;
        else if (none ? c.empty : !stays(matched, c.width)) break;
      }
      matched++;
      view();
    }
    let s = line.slice(i);
    const blank = BLANK.test(s);
    const all = matched === stack.length;
    if (fence) {
      if (all) {
        code.fill(1, at, lineEnd);
        const close = /^(`{3,}|~{3,})\s*$/.exec(s);
        if (close && close[1][0] === fence.char && close[1].length >= fence.size && col - base <= 3) fence = null;
        last = views;
        text = false;
        starts[at] = 1;
        at = next;
        continue;
      }
      fence = null;
    }
    if (html) {
      if (matched < html.depth) html = null;
      else {
        raw.fill(1, at, end + 1);
        if (blank ? html.end === "" && !html.overBlank : html.end !== "" && lowerAscii(line).includes(html.end))
          html = null;
        else html.overBlank = false;
        last = views;
        text = false;
        starts[at] = 1;
        at = next;
        continue;
      }
    }
    const textBefore = text;
    // A line that leaves a quote is more of its paragraph unless it starts a block.
    const lazyText: boolean = !all && stack[matched].quote && text && !blank && !(col - base <= 3 && startsBlock(s));
    if (!all && !lazyText) {
      stack.length = matched;
      text = false;
    }
    // New containers. A rule is no list marker, and only some markers end a paragraph.
    let opened = false;
    while (!lazyText && col - base <= 3 && stack.length < MAX_CONTAINERS) {
      if (line[i] === ">") {
        stack.push({ quote: true, width: 0, empty: false });
        enterQuote();
      } else {
        const rest = line.slice(i);
        const marker = LIST_MARKER.exec(rest);
        if (!marker || RULE.test(rest) || (text && !INTERRUPTING_MARKER.test(rest))) break;
        const width = marker[0].length;
        const markerEnd = col + width;
        const after = skipSpaces(line, i + width, markerEnd);
        const empty = after.i === line.length;
        const textCol = empty || after.col - markerEnd > 4 ? markerEnd + 1 : after.col;
        stack.push({ quote: false, width: textCol - base, empty });
        base = textCol;
        ({ i, col } = after);
      }
      opened = true;
      view();
      text = false;
    }
    if (!opened && all && stack.length > 0 && !blank) stack[stack.length - 1].empty = false;
    s = line.slice(i);
    if (BLANK.test(s)) text = false;
    else if (col - base >= 4 && !text) code.fill(1, at, lineEnd);
    else {
      const run = col - base <= 3 && !lazyText ? /^(`{3,}|~{3,})/.exec(s) : null;
      const fenced = run !== null && (run[1][0] !== "`" || !s.slice(run[1].length).includes("`"));
      const block = fenced || lazyText || col - base > 3 ? null : htmlStart(s, text);
      if (run && fenced) {
        fence = { char: run[1][0], size: run[1].length };
        code.fill(1, at, lineEnd);
        text = false;
      } else if (block) {
        raw.fill(1, at, end + 1);
        if (block.end !== null) html = { end: block.end, overBlank: block.overBlank, depth: stack.length };
        text = false;
      } else text = lazyText || col - base > 3 || (!HEADING.test(s) && !RULE.test(s));
    }
    last = views;
    if (!textBefore || opened || !text) starts[at] = 1;
    at = next;
  }
  // Where the next code block, HTML or new block starts, from each character on: inline code never runs into one.
  const nextBlock = new Uint32Array(n + 2).fill(n + 1);
  for (let i = n; i >= 0; i--) nextBlock[i] = code[i] || raw[i] || starts[i] ? i : nextBlock[i + 1];
  // Inline code, then formulas (`$$...$$` and `$...$`), outside what is already code and outside HTML.
  for (let i = 0; i < n; i++) {
    if (code[i] || raw[i]) continue;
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
        if (k < 0 || k + size > nextBlock[i + 1]) break;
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
        const end = formulaAt(body, i);
        if (end > i) {
          code.fill(1, i, end);
          formula.fill(i + 1, i, end);
          i = end - 1;
        }
      }
    }
  }
  // Link addresses, `<autolinks>` and bare addresses: `==` in them is part of the address.
  /** Marks an address. One that runs into a formula is an address: none of that formula can be held by a highlight. */
  const address = (from: number, to: number) => {
    code.fill(1, from, to);
    let end = to;
    for (let i = from; i < end && i < to; i++) {
      const own = formula[i];
      while (own && formula[end] === own) end++;
    }
    formula.fill(0, from, end);
  };
  if (body.includes("](")) {
    const linkEnd = linkEnds(body);
    for (let k = body.indexOf("]("); k >= 0; k = body.indexOf("](", k)) {
      const end = formula[k] ? 0 : linkEnd(k + 2);
      if (end) address(k, end);
      k = end || k + 1;
    }
  }
  const bare: [number, number][] = [];
  for (const re of [/<[a-z][a-z0-9+.-]*:[^>\s]*>/gi, /\bhttps?:\/\/[^\s<>)]*/gi]) {
    re.lastIndex = 0;
    for (let m = re.exec(body); m; m = re.exec(body)) {
      const inside = formula[m.index];
      if (inside) {
        // TeX, not an address: look again after the formula.
        let end = m.index;
        while (formula[end] === inside) end++;
        re.lastIndex = end;
        continue;
      }
      const to = m.index + m[0].length;
      // Bare: it does not start in code, a link's address or an autolink.
      if (m[0][0] !== "<" && !code[m.index]) bare.push([m.index, to]);
      address(m.index, to);
    }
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
  return { code, escaped, formula, bare };
}

/** An id is a short opaque key for the note of a highlight, which is kept apart from the text. */
export const HIGHLIGHT_ID = /^[a-z0-9]{4,16}$/;

/**
 * Every highlight id written anywhere in `body` as `id=`, whether or not a marker is read there (the twin of
 * `named_ids` in the core). What is kept for a highlight goes only when its id has left the text.
 */
export function namedIds(body: string): Set<string> {
  const ids = new Set<string>();
  for (const m of body.matchAll(/(?<![\p{L}\p{N}])id=(?=([a-z0-9]+))/gu)) if (HIGHLIGHT_ID.test(m[1])) ids.add(m[1]);
  return ids;
}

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
  const { code, escaped, formula } = masks(body);
  const n = body.length;
  // For each position, the first one at or after it where a search for a closer stops: a line break, code or a display
  // formula, or a valid closer. It depends only on the position, so this holds for every opener, and a note is read once.
  const stop = new Int32Array(n + 1).fill(-1);
  const closes = new Uint8Array(n);
  for (let j = n - 2; j >= 0; j--) {
    const c = body[j];
    let here = false;
    if (c === "\n" || c === "\r") here = true;
    // A highlight holds an inline formula whole: an `==` in it is TeX.
    else if (formula[j]) here = false;
    else if (code[j] && !escaped[j]) here = true;
    else if (c === "=" && body[j + 1] === "=" && !escaped[j] && !escaped[j + 1]) {
      const before = body[j - 1];
      const next = body[j + 2];
      // A run of three or more, a space before, or a letter after is not a closer. The letter of a web address is no
      // bar, unless the text and the address would read as one word without the marker (`==tea==https://…`).
      const address = next !== undefined && !/\w/.test(before ?? "") && WEB_ADDRESS.test(body.slice(j + 2, j + 10));
      here = !(
        before === "=" ||
        SPACE.test(before ?? "") ||
        next === "=" ||
        (next !== undefined && WORD.test(next) && !address)
      );
      if (here) closes[j] = 1;
    }
    stop[j] = here ? j : stop[j + 1];
  }
  let i = 0;
  while (i < n - 1) {
    if (body[i] !== "=" || body[i + 1] !== "=" || code[i] || escaped[i] || escaped[i + 1]) {
      i++;
      continue;
    }
    // An opener is not part of a longer run of `=`, does not follow a letter or digit, and is followed by text.
    const after = body[i + 2];
    if (
      body[i - 1] === "=" ||
      after === undefined ||
      after === "=" ||
      SPACE.test(after) ||
      (i > 0 && WORD.test(body[i - 1]))
    ) {
      i++;
      continue;
    }
    const close = i + 3 < n ? stop[i + 3] : -1;
    if (close < 0 || !closes[close]) {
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
