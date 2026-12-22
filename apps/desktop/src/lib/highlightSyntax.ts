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

/** A line's blockquote markers (`>`, after up to three spaces, with one space or tab after it), at most `limit`, and the rest of the line. */
function quoted(line: string, limit = Infinity): { quotes: number; rest: string } {
  let quotes = 0;
  let rest = line;
  for (let m = /^ {0,3}>[ \t]?/.exec(rest); m && quotes < limit; m = /^ {0,3}>[ \t]?/.exec(rest)) {
    quotes++;
    rest = rest.slice(m[0].length);
  }
  return { quotes, rest };
}

/** Skips the spaces and tabs of `s` from `i`, at column `col`: a tab goes on to the next multiple of four past `origin`. */
function skipSpaces(s: string, i: number, col: number, origin = 0): { i: number; col: number } {
  for (; i < s.length; i++) {
    if (s[i] === " ") col++;
    else if (s[i] === "\t") col += 4 - ((col - origin) % 4);
    else break;
  }
  return { i, col };
}

const LIST_MARKER = /^(?:[-+*]|\d{1,9}[.)])(?=[ \t]|$)/;
const MAX_ITEMS = 100;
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
const HTML_TAG = /^(?:<[a-z][a-z0-9-]*(?:[ \t]+[a-z:_][a-z0-9_.:-]*(?:[ \t]*=[ \t]*(?:"[^"]*"|'[^']*'|[^ \t"'=<>`]+))?)*[ \t]*\/?>|<\/[a-z][a-z0-9-]*[ \t]*>)[ \t]*$/;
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
  return (run !== null && (run[1][0] !== "`" || !s.slice(t + run[1].length).includes("`"))) || HEADING.test(s.slice(t)) || RULE.test(s.slice(t));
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

/** A line that starts at `col` with `text`, cut at column `at` as marked cuts it: spaces before, or the text cut short. */
function cutAt(col: number, text: string, at: number): string {
  if (col >= at) return " ".repeat(col - at) + text;
  if (!text.includes("\t")) return text.slice(at - col);
  let spread = "";
  for (const c of text) spread += c === "\t" ? " ".repeat(4 - ((col + spread.length) % 4)) : c;
  return spread.slice(at - col);
}

/** The characters of the source that are code, formulas or escaped, where `==` means nothing. */
export function masks(body: string): { code: Uint8Array; escaped: Uint8Array } {
  const n = body.length;
  const code = new Uint8Array(n);
  const escaped = new Uint8Array(n);
  // Lines of HTML blocks, shown as they are: no inline code or formula in them.
  const raw = new Uint8Array(n + 1);
  // The lines that start a new block rather than go on with the text above: inline code never runs over one.
  const starts = new Uint8Array(n + 1);
  // Fenced code blocks, line by line. A fence at the start of a line closes only with a fence that starts a line. One in a
  // quote or a list item (`> ~~~`, `- ~~~`, or indented under a list item) closes with a fence indented at most three
  // past the item's text, after as many `>`. It also ends with its quote or its item: at a line with fewer `>`, or one
  // that is not blank and starts left of the item's text. That line is then read again as a line of its own.
  // In doubt, a fence opens late and ends early: the worst that does is show code as text, never hide a highlight.
  let at = 0;
  // `lead`: the spaces before the first `>` of the line that opened it. A quote in a list item is indented with the
  // item's text, and a `>` further left starts another quote.
  let fence: { char: string; size: number; quotes: number; lead: number; content: number; top: boolean } | null = null;
  // The column where the text of each list item still open starts, innermost last, in the quotes they were read in (and
  // the spaces before the first of those `>`).
  let items: number[] = [];
  let itemQuotes = 0;
  let quoteLead = -1;
  // The line before was text that goes on (a paragraph), so a list marker in the same item may only be more of it, and
  // where that item's text starts: a marker left of it ends the item and starts the next.
  let text = false;
  let textCol = 0;
  let textQuotes = 0;
  // The column and the text of the line before, for whether a line left of an item's text goes on with it (`endsLazy`).
  let lastCol = 0;
  let lastText = "";
  let lastBlank = true;
  // An item with nothing after its marker, as on the line before: a blank line after it ends it.
  let empty = false;
  // An HTML block going on (see `htmlStart`), in the quotes and the item text where it started: it ends with them.
  let html: { end: string; overBlank: boolean; quotes: number; col: number } | null = null;
  while (at <= n) {
    let end = body.indexOf("\n", at);
    if (end < 0) end = n;
    const line = body.slice(at, end);
    if (fence) {
      const { quotes, rest } = quoted(line, fence.quotes);
      const lead = skipSpaces(rest, 0, 0);
      const inQuote = quotes === fence.quotes && (quotes === 0 || /^ */.exec(line)![0].length >= fence.lead);
      // A line left of the item's text goes on in its code as marked takes it: when the line before could go on.
      const lazy = () =>
        !fence!.top &&
        !lastBlank &&
        [...items.filter((c) => c > lead.col), fence!.content].every((c) => !endsLazy(cutAt(lastCol, lastText, c))) &&
        !(lead.col - Math.max(0, ...items.filter((c) => c <= lead.col)) <= 3 && startsBlock(rest.slice(lead.i)));
      if (inQuote && (fence.top || lead.col >= fence.content || BLANK.test(rest) || lazy())) {
        code.fill(1, at, Math.min(n, end + 1));
        lastCol = lead.col;
        lastText = rest.slice(lead.i);
        lastBlank = BLANK.test(rest);
        const close = /^(`{3,}|~{3,})\s*$/.exec(rest.slice(lead.i));
        const indented = fence.top ? /^ {0,3}$/.test(rest.slice(0, lead.i)) : lead.col <= fence.content + 3;
        if (close && close[1][0] === fence.char && close[1].length >= fence.size && indented) fence = null;
        text = false;
        starts[at] = 1;
        at = end + 1;
        continue;
      }
      fence = null;
    }
    if (html) {
      const { quotes, rest } = quoted(line, html.quotes);
      if (quotes < html.quotes || (!BLANK.test(rest) && skipSpaces(rest, 0, 0).col < html.col)) html = null;
      else {
        raw.fill(1, at, end + 1);
        lastBlank = BLANK.test(rest);
        if (BLANK.test(rest) ? html.end === "" && !html.overBlank : html.end !== "" && lowerAscii(line).includes(html.end)) html = null;
        else html.overBlank = false;
        text = false;
        starts[at] = 1;
        at = end + 1;
        continue;
      }
    }
    const { quotes, rest } = quoted(line);
    // A deeper quote starts its own text, and its own lists. A line after a list in a quote may go on in its item, where
    // marked takes a block start in at any indent.
    // A `>` left of the one that started a quote in a list item starts another quote.
    const lineLead = /^ */.exec(line)![0].length;
    const deeper = quotes > itemQuotes || (quotes > 0 && quotes === itemQuotes && lineLead < quoteLead);
    const quotedItem = quotes < itemQuotes && items.length > 0;
    const keep = quotedItem && text && !startsBlock(rest.slice(skipSpaces(rest, 0, 0).i));
    if (deeper) text = false;
    if ((quotes !== itemQuotes && !keep) || deeper) {
      quoteLead = quotes > itemQuotes && items.length > 0 && items[items.length - 1] <= lineLead ? lineLead : -1;
      items = [];
      itemQuotes = quotes;
    }
    let textBefore: boolean = text;
    lastBlank = BLANK.test(rest);
    if (BLANK.test(rest)) {
      text = false;
      if (empty) items.pop();
      empty = false;
    } else {
      // A line that starts left of an item's text ends that item, unless it is more of the item's paragraph: then it
      // starts no list, code or HTML. A block start ends the paragraph, by its place in the item the line stays in.
      let { i, col } = skipSpaces(rest, 0, 0);
      const stays = items.filter((c) => c <= col);
      const within = stays[stays.length - 1] ?? 0;
      const leaving = stays.length < items.length;
      const lazy: boolean =
        leaving &&
        textBefore &&
        items.slice(stays.length).every((c) => !endsLazy(cutAt(lastCol, lastText, c))) &&
        !(col - within <= 3 && startsBlock(rest.slice(i)));
      if (leaving && !lazy) {
        items = stays;
        textBefore = false;
      }
      // List markers, each opening an item whose text starts after one to four spaces (one column past the marker when
      // more follow, or none). A marker four or more past the text of the item it is in is text, and a rule is no marker.
      // Tabs are counted from the text of the item a marker is in.
      let listy = false;
      // A tab after the marker of an item in an item: its columns are not sure, so no fence opens on the line.
      let unsure = false;
      empty = false;
      while (!lazy) {
        const parent = items[items.length - 1] ?? 0;
        // Items nested deeper than any note needs are text, so a line of markers costs no more than a few.
        const marker = col - parent <= 3 && items.length < MAX_ITEMS ? LIST_MARKER.exec(rest.slice(i)) : null;
        const more = textBefore && !listy && col >= textCol && quotes === textQuotes;
        if (!marker || RULE.test(rest.slice(i)) || (more && !INTERRUPTING_MARKER.test(rest.slice(i)))) break;
        const width = marker[0].length;
        const after = skipSpaces(rest, i + width, col + width, parent);
        if (parent > 0 && rest.slice(i + width, after.i).includes("\t")) unsure = true;
        empty = after.i === rest.length;
        const plain = after.i === rest.length || after.col - (col + width) > 4;
        items.push(plain ? col + width + 1 : after.col);
        listy = true;
        ({ i, col } = after);
        if (plain) break;
      }
      const content = items[items.length - 1] ?? 0;
      const after = rest.slice(i);
      // Four or more past the text it is in: no fence, and indented code unless it is more of a paragraph.
      const deep = col - content >= 4;
      const indented: boolean = deep && (listy || !textBefore);
      const run: RegExpExecArray | null = lazy ? null : /^(`{3,}|~{3,})/.exec(after);
      const fenced: boolean = run !== null && (run[1][0] !== "`" || !after.slice(run[1].length).includes("`"));
      if (run && fenced) {
        if (quotes === 0 && !listy && i <= 3 && /^ *$/.test(rest.slice(0, i)) && items.length === 0) {
          fence = { char: run[1][0], size: run[1].length, quotes: 0, lead: 0, content: 0, top: true };
        } else if (!deep && !unsure && (quotes > 0 || items.length > 0)) {
          fence = { char: run[1][0], size: run[1].length, quotes, lead: /^ */.exec(line)![0].length, content, top: false };
        }
      }
      const block = fenced || deep || lazy ? null : htmlStart(after, textBefore);
      if (block) {
        raw.fill(1, at, end + 1);
        if (block.end !== null) html = { end: block.end, overBlank: block.overBlank, quotes, col: content };
      }
      // A fence, even one not taken as such, starts a block of its own.
      text =
        lazy ||
        (deep && !indented && !(quotedItem && startsBlock(after))) ||
        (!fenced && !deep && !block && after !== "" && !HEADING.test(after) && !RULE.test(after) && after[0] !== ">");
      lastCol = skipSpaces(rest, 0, 0).col;
      lastText = rest.slice(skipSpaces(rest, 0, 0).i);
      if (!textBefore || listy || deeper) starts[at] = 1;
      if (!textBefore || listy || quotes !== textQuotes) {
        textCol = content;
        textQuotes = quotes;
      }
    }
    if (!text) starts[at] = 1;
    if (fence) code.fill(1, at, Math.min(n, end + 1));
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

/**
 * Every highlight id written anywhere in `body` as `id=`, whether or not a marker is read there (the twin of
 * `named_ids` in the core). What is kept for a highlight goes only when its id has left the text.
 */
export function namedIds(body: string): Set<string> {
  const ids = new Set<string>();
  for (const m of body.matchAll(/(?<![\p{L}\p{N}])id=([a-z0-9]+)/gu)) if (HIGHLIGHT_ID.test(m[1])) ids.add(m[1]);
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
