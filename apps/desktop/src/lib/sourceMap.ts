// Maps a point of a rendered note (as `render` in markdown.ts draws it) back to an index in its Markdown source.
// The rendered text of each block is aligned with the block's source twice, as early and as late as it can
// go; a boundary is only given where both agree, so the answer is exact or `null`, never a guess.
import { Marked, type TokenizerAndRendererExtension } from "marked";
import { type Marker, parseMarkers } from "./highlightSyntax";
import { videoBlock } from "./markdown";

// The same formula syntax as markdown.ts, so that the tokens line up with what was rendered.
function math(name: string, level: "block" | "inline", rule: RegExp, display: boolean): TokenizerAndRendererExtension {
  return {
    name,
    level,
    start: (src) => (display ? /\n\$\$/ : /\$/).exec(src)?.index,
    tokenizer(src) {
      const match = rule.exec(src);
      if (match) return { type: name, raw: match[0], tex: match[1] };
    },
    renderer: () => "",
  };
}

const lexer = new Marked({
  extensions: [
    videoBlock,
    math("blockMath", "block", /^\$\$([\s\S]+?)\$\$(?:\n|$)/, true),
    math("inlineMath", "inline", /^\$((?:\\.|[^$\\\n])+?)\$/, false),
  ],
});

/** The tokens of the last source: each selection in a note reads them again. */
let last: { source: string; tokens: Tok[] } | null = null;
function read(source: string): Tok[] {
  if (last?.source !== source)
    last = {
      source,
      tokens: (lexer.lexer(source) as unknown as Tok[]).filter((t) => t.type !== "space" && t.type !== "def"),
    };
  return last.tokens;
}

interface Tok {
  type: string;
  raw: string;
  text?: string;
  task?: boolean;
  tokens?: Tok[];
  items?: Tok[];
  header?: { tokens: Tok[] }[];
  rows?: { tokens: Tok[] }[][];
}

/** A stretch of source drawn as something that is not its text: code, a formula, a link address. */
interface Span {
  from: number;
  to: number;
  /** An inline formula: a selection that enters it takes all of it. */
  formula?: boolean;
  /** Inline code: a selection that goes on past it takes all of it, and a highlight leaves it out. */
  code?: boolean;
}
/** A stretch of source drawn as a known text: an entity or an image's description. */
interface Repl extends Span {
  text: string;
}

interface Block {
  ok: boolean;
  /** The rendered text of the block; each opaque element is one placeholder character. */
  t: string;
  marker: Uint8Array;
  node: Int32Array;
  /** Where the boundary before (s) and after (e) each character lands: earliest (F) and latest (B) alignment. */
  sF: Int32Array;
  eF: Int32Array;
  sB: Int32Array;
  eB: Int32Array;
}

interface TextInfo {
  block: Block;
  start: number;
  /** Characters that come from the source; a space the renderer added before a link address is left out. */
  len: number;
}

interface Mapping {
  norm: string;
  /** Index in the original source of each index of `norm` (which has `\r\n` turned into `\n`). */
  orig: Int32Array;
  texts: Map<Text, TextInfo>;
  /** Mapped text nodes and opaque elements, in document order. */
  items: Node[];
  /** Where each drawn inline formula is in `norm`. */
  formulas: Map<Node, Span>;
  /** Where each drawn inline code is in `norm`. */
  codes: Map<Node, Span>;
}

const OPAQUE = "pre, code, .katex, .katex-display, .katex-error, .md-href, .md-video, math, svg";
/** What the app adds to a rendered note (the tools under a code block): not the note's text, so never mapped. */
const ADDED = "[data-note-ui]";
// Whitespace between these elements is layout from the renderer, not text of the note.
const STRUCTURE = new Set(["UL", "OL", "LI", "TABLE", "THEAD", "TBODY", "TFOOT", "TR", "BLOCKQUOTE", "DIV"]);
const PUNCT = /[!-/:-@[-`{-~]/;
const ENTITY = /&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});/g;
const BLANK = /^\s*$/;

let decoder: HTMLTextAreaElement | null = null;
function decode(entity: string): string {
  decoder ??= document.createElement("textarea");
  decoder.innerHTML = entity;
  return decoder.value;
}

function normalize(source: string): { norm: string; orig: Int32Array } {
  if (!source.includes("\r")) {
    const orig = new Int32Array(source.length + 1);
    for (let i = 0; i <= source.length; i++) orig[i] = i;
    return { norm: source, orig };
  }
  const orig: number[] = [];
  const out: string[] = [];
  for (let i = 0; i < source.length; i++) {
    orig.push(i);
    if (source[i] === "\r") {
      out.push("\n");
      if (source[i + 1] === "\n") i++;
    } else out.push(source[i]);
  }
  orig.push(source.length);
  return { norm: out.join(""), orig: Int32Array.from(orig) };
}

/**
 * The source characters that can be syntax rather than text: 1 where they may also be text (a star, a space),
 * 2 where they never are (highlight markers and their attributes, a task box, a table delimiter row).
 */
function skippable(norm: string, markers: Marker[]): Uint8Array {
  const n = norm.length;
  const skip = new Uint8Array(n);
  for (let i = 0; i < n; i++) {
    const c = norm[i];
    if (c === "*" || c === "_" || c === "~" || c === "|" || c === " " || c === "\t" || c === "\n") skip[i] = 1;
    else if (c === "\\" && (norm[i + 1] === "\n" || PUNCT.test(norm[i + 1] ?? ""))) skip[i] = 1;
  }
  const prefix =
    /^((?:[ \t]*(?:>|[-+*](?=[ \t]|$)|\d{1,9}[.)](?=[ \t]|$)))*[ \t]*)(\[[ xX]\](?=[ \t]))?[ \t]*(#{1,6}(?=[ \t]|$))?/;
  const ruleLine = /^[ \t>]*(?:=+|-+|(?:[*_-][ \t]*){3,}|\|?[ \t]*:?-+:?[ \t]*(?:\|[ \t]*:?-+:?[ \t]*)*\|?)[ \t]*$/;
  let at = 0;
  while (at <= n) {
    let end = norm.indexOf("\n", at);
    if (end < 0) end = n;
    const line = norm.slice(at, end);
    if (ruleLine.test(line)) skip.fill(2, at, end);
    else {
      const m = prefix.exec(line);
      if (m) {
        skip.fill(1, at, at + m[0].length);
        if (m[2]) skip.fill(2, at + m[1].length, at + m[1].length + 3);
        if (m[3]) {
          const closing = /[ \t]+#+[ \t]*$/.exec(line);
          if (closing) skip.fill(1, at + closing.index, end);
        }
      }
    }
    at = end + 1;
  }
  for (const m of markers) {
    skip.fill(2, m.from, m.textFrom);
    skip.fill(2, m.textTo, m.to);
  }
  return skip;
}

function blockFits(token: Tok, node: Node): boolean {
  const tag = node.nodeType === Node.ELEMENT_NODE ? (node as Element).tagName : "#text";
  switch (token.type) {
    case "paragraph":
      return tag === "P";
    case "heading":
      return /^H[1-6]$/.test(tag);
    case "code":
      return tag === "PRE";
    case "list":
      return tag === "UL" || tag === "OL";
    case "blockquote":
      return tag === "BLOCKQUOTE";
    case "table":
      return tag === "TABLE";
    case "hr":
      return tag === "HR";
    case "html":
      return tag === "#text";
    case "blockMath":
      return tag !== "#text";
    case "videoBlock":
      return tag === "DIV";
    default:
      return false;
  }
}

const failed = (): Block => ({
  ok: false,
  t: "",
  marker: new Uint8Array(0),
  node: new Int32Array(0),
  sF: new Int32Array(0),
  eF: new Int32Array(0),
  sB: new Int32Array(0),
  eB: new Int32Array(0),
});

function build(box: HTMLElement, source: string): Mapping {
  const { norm, orig } = normalize(source);
  const texts = new Map<Text, TextInfo>();
  const items: Node[] = [];
  const formulas = new Map<Node, Span>();
  const codes = new Map<Node, Span>();
  const mapping: Mapping = { norm, orig, texts, items, formulas, codes };

  // The source as the renderer reads it: the `==` of each highlight and its attributes are not Markdown.
  // Same length as `norm`, so indexes carry over.
  const markers = parseMarkers(norm);
  let plain = norm;
  if (markers.length > 0) {
    const parts: string[] = [];
    let at = 0;
    for (const m of markers) {
      parts.push(norm.slice(at, m.from), "\uE000".repeat(m.textFrom - m.from), norm.slice(m.textFrom, m.textTo));
      parts.push("\uE000".repeat(m.to - m.textTo));
      at = m.to;
    }
    parts.push(norm.slice(at));
    plain = parts.join("");
  }
  let tokens: Tok[];
  try {
    tokens = read(plain);
  } catch {
    return mapping;
  }
  const nodes = [...box.childNodes].filter(
    (c) =>
      (c.nodeType === Node.ELEMENT_NODE && !(c as Element).matches(ADDED)) ||
      (c.nodeType === Node.TEXT_NODE && !BLANK.test((c as Text).data)),
  );
  const pairable = nodes.length === tokens.length && tokens.every((t, i) => blockFits(t, nodes[i]));
  const skip = skippable(norm, markers);

  let cursor = 0;
  for (let b = 0; b < nodes.length; b++) {
    const el = nodes[b];
    const block = failed();
    const before = texts.size;
    // Gather the rendered text, even when the block cannot be mapped, so its points are known to be null.
    const parts: string[] = [];
    const markers: number[] = [];
    const owners: [number, number][] = [];
    let length = 0;
    let count = 0;
    const take = (text: Text) => {
      let len = text.data.length;
      const next = text.nextSibling;
      if (next instanceof Element && next.classList.contains("md-href") && text.data.endsWith(" ")) len--;
      texts.set(text, { block, start: length, len });
      items.push(text);
      parts.push(text.data.slice(0, len));
      owners.push([length, count++]);
      length += len;
    };
    const elements: Element[] = [];
    const opaque = (e: Element) => {
      elements.push(e);
      items.push(e);
      markers.push(length);
      parts.push("￿");
      owners.push([length, count++]);
      length += 1;
    };
    const walk = (parent: Node) => {
      for (const child of parent.childNodes) {
        if (child.nodeType === Node.TEXT_NODE) {
          const text = child as Text;
          if (text.data === "" || (BLANK.test(text.data) && STRUCTURE.has((parent as Element).tagName))) continue;
          take(text);
        } else if (child.nodeType === Node.ELEMENT_NODE) {
          if ((child as Element).matches(ADDED)) continue;
          if ((child as Element).matches(OPAQUE)) opaque(child as Element);
          else walk(child);
        }
      }
    };
    if (el.nodeType === Node.TEXT_NODE) take(el as Text);
    else if ((el as Element).matches(OPAQUE)) opaque(el as Element);
    else walk(el);
    if (!pairable) continue;

    const token = tokens[b];
    const from = plain.indexOf(token.raw, cursor);
    if (from < 0) {
      // Nothing after this can be placed either.
      break;
    }
    const to = from + token.raw.length;
    cursor = to;
    // A block with neither text nor a formula has nothing to map.
    if (texts.size === before && markers.length === 0) continue;

    const t = parts.join("");
    block.t = t;
    block.marker = new Uint8Array(t.length);
    for (const m of markers) block.marker[m] = 1;
    block.node = new Int32Array(t.length);
    for (let k = 0; k < owners.length; k++) {
      const [start, id] = owners[k];
      const end = k + 1 < owners.length ? owners[k + 1][0] : t.length;
      block.node.fill(id, start, end);
    }
    align(block, norm, plain, skip, token, from, to)?.forEach((span, i) => {
      if (span.formula) formulas.set(elements[i], span);
      if (span.code) codes.set(elements[i], span);
    });
  }
  return mapping;
}

/** Finds the opaque and replaced stretches of a block in the source, in reading order. */
function spans(
  token: Tok,
  plain: string,
  skip: Uint8Array,
  from: number,
  to: number,
): { opaque: Span[]; repl: Repl[] } | null {
  const opaque: Span[] = [];
  const repl: Repl[] = [];
  let cursor = from;
  const locate = (raw: string): number => {
    const at = plain.indexOf(raw, cursor);
    if (at < 0 || at + raw.length > to) return -1;
    cursor = at + raw.length;
    return at;
  };
  // A code block in a list item or a quote comes from the lexer without the indent or the `>` its lines have in the
  // source: its lines are found in order, each after any spaces, tabs and `>`.
  const locateLines = (raw: string): Span | null => {
    const lines = raw.replace(/\n+$/, "").split("\n");
    const pattern = new RegExp(
      lines.map((line) => line.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("\\n[ \\t>]*"),
      "g",
    );
    pattern.lastIndex = cursor;
    const found = pattern.exec(plain);
    if (!found || found.index + found[0].length > to) return null;
    cursor = found.index + found[0].length;
    return { from: found.index, to: cursor };
  };
  const visit = (tok: Tok): boolean => {
    switch (tok.type) {
      case "codespan":
      case "inlineMath":
      case "code":
      case "blockMath": {
        const at = locate(tok.raw);
        if (at >= 0) {
          opaque.push({
            from: at,
            to: at + tok.raw.length,
            formula: tok.type === "inlineMath",
            code: tok.type === "codespan",
          });
          return true;
        }
        const lines = tok.type === "code" ? locateLines(tok.raw) : null;
        if (!lines) return false;
        opaque.push(lines);
        return true;
      }
      case "link": {
        const at = locate(tok.raw);
        const text = tok.text ?? "";
        if (at < 0) return false;
        let lead: number;
        if (tok.raw.startsWith(`[${text}]`) || tok.raw.startsWith(`<${text}>`)) lead = 1;
        else if (tok.raw === text) lead = 0;
        else return false;
        skip.fill(2, at, at + lead);
        opaque.push({ from: at + lead + text.length, to: at + tok.raw.length });
        return true;
      }
      case "image": {
        const at = locate(tok.raw);
        if (at < 0) return false;
        repl.push({ from: at, to: at + tok.raw.length, text: decode(tok.text ?? "") });
        return true;
      }
    }
    for (const child of tok.tokens ?? []) if (!visit(child)) return false;
    for (const item of tok.items ?? []) if (!visit(item)) return false;
    for (const cell of tok.header ?? []) for (const child of cell.tokens) if (!visit(child)) return false;
    for (const row of tok.rows ?? [])
      for (const cell of row) for (const child of cell.tokens) if (!visit(child)) return false;
    return true;
  };
  if (!visit(token)) return null;
  // Entities, outside the stretches already found.
  ENTITY.lastIndex = 0;
  const regions = [...opaque, ...repl].sort((a, b) => a.from - b.from);
  let r = 0;
  const body = plain.slice(from, to);
  for (let m = ENTITY.exec(body); m; m = ENTITY.exec(body)) {
    const at = from + m.index;
    while (r < regions.length && regions[r].to <= at) r++;
    if (r < regions.length && regions[r].from < at + m[0].length) continue;
    let slashes = 0;
    while (plain[at - 1 - slashes] === "\\") slashes++;
    if (slashes % 2) continue;
    repl.push({ from: at, to: at + m[0].length, text: decode(m[0]) });
  }
  return { opaque, repl };
}

/** Maps a block; returns its opaque stretches, one for each opaque element, when it could. */
function align(
  block: Block,
  norm: string,
  plain: string,
  skip: Uint8Array,
  token: Tok,
  from: number,
  to: number,
): Span[] | undefined {
  const found = spans(token, plain, skip, from, to);
  const { t, marker, node } = block;
  const n = t.length;
  const markerCount = marker.reduce((a, b) => a + b, 0);
  if (!found || found.opaque.length !== markerCount) return;
  const { opaque } = found;
  const replAt = new Map<number, Repl>();
  const replEnd = new Map<number, Repl>();
  for (const r of found.repl) {
    replAt.set(r.from, r);
    replEnd.set(r.to, r);
  }
  // A replaced text matches only within one text node.
  const fits = (i: number, len: number) => {
    for (let k = i; k < i + len; k++) if (marker[k] || node[k] !== node[i]) return false;
    return true;
  };

  const sF = new Int32Array(n).fill(-1);
  const eF = new Int32Array(n).fill(-1);
  const sB = new Int32Array(n).fill(-1);
  const eB = new Int32Array(n).fill(-1);

  // A dead end goes back to the last choice (a character matched where it could have been skipped, or the
  // other way around) and takes the next option. A block that needs too many of these is not mapped.
  const BUDGET = 20_000;
  // Each step back can walk forward again, so the steps themselves are capped too.
  const STEPS = 4 * (n + to - from) + BUDGET;
  const stack: number[] = [];
  let budget = BUDGET;
  let steps = 0;
  let i = 0;
  let p = 0;
  let u = 0;
  let opt = 0;
  const back = (): boolean => {
    if (stack.length === 0 || --budget < 0 || steps > STEPS) return false;
    opt = stack.pop()!;
    u = stack.pop()!;
    p = stack.pop()!;
    i = stack.pop()!;
    return true;
  };
  const hidden = (r: Repl | undefined) => !!r && r.text === "";

  // Earliest: each character as soon as it can be matched, skipping only syntax.
  const skipTo = (q: number, limit: number): boolean => {
    while (q < limit) {
      const r = replAt.get(q);
      if (hidden(r)) q = r!.to;
      else if (skip[q]) q++;
      else return false;
    }
    return q === limit;
  };
  i = 0;
  p = from;
  u = 0;
  opt = 0;
  for (;;) {
    if (++steps > STEPS) return;
    if (i === n) {
      if (u === opaque.length && skipTo(p, to)) break;
      if (!back()) return;
      continue;
    }
    if (marker[i]) {
      if (u < opaque.length && skipTo(p, opaque[u].from)) {
        p = opaque[u++].to;
        i++;
        opt = 0;
      } else if (!back()) return;
      continue;
    }
    const limit = u < opaque.length ? opaque[u].from : to;
    if (p >= limit) {
      if (!back()) return;
      continue;
    }
    const found = replAt.get(p);
    const r = found && found.to <= limit ? found : undefined;
    // The options, in order: the replaced text, the character itself, the character skipped as syntax.
    const c0 = !!r && r.text !== "" && t.startsWith(r.text, i) && fits(i, r.text.length);
    const c1 = norm[p] === t[i] && skip[p] !== 2;
    const c2 = hidden(r) || skip[p] > 0;
    const can = (k: number) => (k === 0 ? c0 : k === 1 ? c1 : c2);
    let k = opt;
    while (k < 3 && !can(k)) k++;
    if (k === 3) {
      if (!back()) return;
      continue;
    }
    let next = k + 1;
    while (next < 3 && !can(next)) next++;
    if (next < 3) stack.push(i, p, u, next);
    opt = 0;
    if (k === 0) {
      const len = r!.text.length;
      sF.fill(-1, i, i + len);
      eF.fill(-1, i, i + len);
      sF[i] = r!.from;
      eF[i + len - 1] = r!.to;
      i += len;
      p = r!.to;
    } else if (k === 1) {
      sF[i] = p;
      eF[i] = p + 1;
      i++;
      p++;
    } else p = hidden(r) ? r!.to : p + 1;
  }

  // Latest: the same from the end.
  const skipBackTo = (q: number, limit: number): boolean => {
    while (q > limit) {
      const r = replEnd.get(q);
      if (hidden(r)) q = r!.from;
      else if (skip[q - 1]) q--;
      else return false;
    }
    return q === limit;
  };
  stack.length = 0;
  budget = BUDGET;
  steps = 0;
  i = n - 1;
  p = to;
  u = opaque.length - 1;
  opt = 0;
  for (;;) {
    if (++steps > STEPS) return;
    if (i === -1) {
      if (u === -1 && skipBackTo(p, from)) break;
      if (!back()) return;
      continue;
    }
    if (marker[i]) {
      if (u >= 0 && skipBackTo(p, opaque[u].to)) {
        p = opaque[u--].from;
        i--;
        opt = 0;
      } else if (!back()) return;
      continue;
    }
    const limit = u >= 0 ? opaque[u].to : from;
    if (p <= limit) {
      if (!back()) return;
      continue;
    }
    const found = replEnd.get(p);
    const r = found && found.from >= limit ? found : undefined;
    const len = r ? r.text.length : 0;
    const c0 = !!r && len > 0 && i - len + 1 >= 0 && t.startsWith(r.text, i - len + 1) && fits(i - len + 1, len);
    const c1 = norm[p - 1] === t[i] && skip[p - 1] !== 2;
    const c2 = hidden(r) || skip[p - 1] > 0;
    const can = (k: number) => (k === 0 ? c0 : k === 1 ? c1 : c2);
    let k = opt;
    while (k < 3 && !can(k)) k++;
    if (k === 3) {
      if (!back()) return;
      continue;
    }
    let next = k + 1;
    while (next < 3 && !can(next)) next++;
    if (next < 3) stack.push(i, p, u, next);
    opt = 0;
    if (k === 0) {
      const first = i - len + 1;
      sB.fill(-1, first, i + 1);
      eB.fill(-1, first, i + 1);
      eB[i] = r!.to;
      sB[first] = r!.from;
      i = first - 1;
      p = r!.from;
    } else if (k === 1) {
      eB[i] = p;
      sB[i] = p - 1;
      i--;
      p--;
    } else p = hidden(r) ? r!.from : p - 1;
  }

  Object.assign(block, { ok: true, sF, eF, sB, eB });
  return opaque;
}

function escapedBy(norm: string, at: number): boolean {
  let slashes = 0;
  while (norm[at - 1 - slashes] === "\\") slashes++;
  return slashes % 2 === 1;
}

/** The index in the normalized source of a point inside a mapped text node, or -1. */
function textPoint(map: Mapping, info: TextInfo, offset: number): number {
  const { block, start, len } = info;
  if (!block.ok || len === 0 || offset < 0 || offset > len) return -1;
  const before = (i: number) => (block.sF[i] >= 0 && block.sF[i] === block.sB[i] ? block.sF[i] : -1);
  const after = (i: number) => (block.eF[i] >= 0 && block.eF[i] === block.eB[i] ? block.eF[i] : -1);
  const g = start + offset;
  if (offset === len) return after(g - 1);
  // Before a character; never between an escaping backslash and the character it escapes.
  const b = before(g);
  if (b >= 0) return escapedBy(map.norm, b) && b > 0 && (offset === 0 || after(g - 1) !== b) ? b - 1 : b;
  return offset > 0 ? after(g - 1) : -1;
}

/** First mapped item at or after a point (`forward`), or last one before it. */
function neighbor(map: Mapping, node: Node, offset: number, forward: boolean): Node | null {
  const range = node.ownerDocument!.createRange();
  range.setStart(node, offset);
  const { items } = map;
  // Items are in document order: find the first one whose start is at or after the point.
  let lo = 0;
  let hi = items.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (range.comparePoint(items[mid], 0) >= 0) hi = mid;
    else lo = mid + 1;
  }
  return forward ? (items[lo] ?? null) : (items[lo - 1] ?? null);
}

function resolve(map: Mapping, box: HTMLElement, node: Node, offset: number, forward: boolean, edge: boolean): number {
  if (!box.contains(node)) return -1;
  const host = node.nodeType === Node.ELEMENT_NODE ? (node as Element) : node.parentElement;
  // An end of a selection inside a formula or inline code goes to the formula's edge; one that only touches the far side of it
  // takes none of it.
  if (edge) {
    for (let el = host; el && el !== box; el = el.parentElement) {
      const span = map.formulas.get(el) ?? map.codes.get(el);
      if (!span) continue;
      const range = el.ownerDocument.createRange();
      range.selectNodeContents(el);
      if (forward) range.setStart(node, offset);
      else range.setEnd(node, offset);
      const some = range.toString() !== "";
      return forward === some ? span.from : span.to;
    }
  }
  if (host && host !== box && box.contains(host) && host.closest(OPAQUE) && box.contains(host.closest(OPAQUE))) {
    return -1;
  }
  // A point in the tools under a code block is not in the note's text.
  if (host && host !== box && box.contains(host) && host.closest(ADDED)) return -1;
  const info = node.nodeType === Node.TEXT_NODE ? map.texts.get(node as Text) : undefined;
  if (info) {
    // A selection that starts at the very end of a text starts, in effect, at the next one.
    if (edge) {
      const at = map.items.indexOf(node);
      if (forward && offset >= (node as Text).data.length && offset >= info.len) {
        const next = map.items[at + 1];
        if (next && map.texts.has(next as Text)) return textPoint(map, map.texts.get(next as Text)!, 0);
      }
      if (!forward && offset === 0) {
        const prev = map.items[at - 1];
        if (prev && map.texts.has(prev as Text)) {
          const p = map.texts.get(prev as Text)!;
          return textPoint(map, p, p.len);
        }
      }
    }
    return textPoint(map, info, offset);
  }
  const near = neighbor(map, node, offset, forward);
  const whole = edge && near ? (map.formulas.get(near) ?? map.codes.get(near)) : undefined;
  if (whole) return forward ? whole.from : whole.to;
  const nearInfo = near && near.nodeType === Node.TEXT_NODE ? map.texts.get(near as Text) : undefined;
  if (!nearInfo) return -1;
  return textPoint(map, nearInfo, forward ? 0 : nearInfo.len);
}

const toSource = (map: Mapping, at: number) => (at < 0 ? null : map.orig[at]);

/** How each inline formula drawn in `box`, which holds `render(source)`, is written. */
export function formulaSources(box: HTMLElement, source: string): Map<Node, string> {
  const map = build(box, source);
  return new Map([...map.formulas].map(([element, span]) => [element, map.norm.slice(span.from, span.to)]));
}

/**
 * The index in `source` of a DOM boundary point inside `box`, which holds `render(source)`; `null` when the
 * point cannot be placed exactly (inside code, a formula, a link address, an entity, an escape, or text
 * that does not line up with the source unambiguously). {@link sourceRange} takes an inline formula whole instead.
 */
export function sourceOffset(box: HTMLElement, source: string, node: Node, offset: number): number | null {
  const map = build(box, source);
  return toSource(map, resolve(map, box, node, offset, true, false));
}

/**
 * The range with each end moved onto text it selects. A multi-click in WebKit ends a paragraph at the start of the next
 * block (code, a formula, a video), or past the note for its last one: nothing there is selected, so it must not count.
 * An end that already has selected text behind it (the start: ahead of it) stays where it is. `null` with no text at all.
 */
function onText(box: HTMLElement, range: Range): Range | null {
  const walker = box.ownerDocument.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  let first: [Text, number] | null = null;
  let last: [Text, number] | null = null;
  let startHolds = false;
  let endHolds = false;
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    // A link's address is shown but is nothing to highlight: an end in it moves back onto the text.
    if (!range.intersectsNode(node) || node.parentElement?.closest(`${ADDED}, .md-href`)) continue;
    const from = node === range.startContainer ? range.startOffset : 0;
    const part = node.data.slice(from, node === range.endContainer ? range.endOffset : node.data.length);
    if (BLANK.test(part)) continue;
    first ??= [node, from + part.length - part.trimStart().length];
    last = [node, from + part.trimEnd().length];
    if (node === range.startContainer) startHolds = true;
    if (node === range.endContainer) endHolds = true;
  }
  if (!first || !last) return null;
  const out = range.cloneRange();
  if (!startHolds) out.setStart(...first);
  if (!endHolds) out.setEnd(...last);
  return out;
}

/** The inline code that holds a node, or `null`. */
function codeOf(map: Mapping, box: HTMLElement, node: Node): Node | null {
  for (let at: Node | null = node; at && at !== box; at = at.parentNode) if (map.codes.has(at)) return at;
  return null;
}

/** Both ends of a selection in the source, trimmed of surrounding whitespace, or `null`. */
export function sourceRange(box: HTMLElement, source: string, range: Range): { from: number; to: number } | null {
  const map = build(box, source);
  const at = (r: Range) => [
    resolve(map, box, r.startContainer, r.startOffset, true, true),
    resolve(map, box, r.endContainer, r.endOffset, false, true),
  ];
  let [first, last] = at(range);
  // Only an end that cannot be placed is moved onto the selected text; one that can is left as it is. The text is also
  // looked at when an end is in inline code. Not otherwise: it reads every text of the note.
  if (first < 0 || last < 0 || codeOf(map, box, range.startContainer) || codeOf(map, box, range.endContainer)) {
    const held = onText(box, range);
    if (!held) return null;
    // Inside one inline code there is nothing to highlight.
    const code = codeOf(map, box, held.startContainer);
    if (code && code === codeOf(map, box, held.endContainer)) return null;
    const moved = at(held);
    if (first < 0) first = moved[0];
    if (last < 0) last = moved[1];
  }
  const start = toSource(map, first);
  const end = toSource(map, last);
  if (start === null || end === null) return null;
  let from = start;
  let to = end;
  while (from < to && /\s/.test(source[from])) from++;
  while (to > from && /\s/.test(source[to - 1])) to--;
  return from < to ? { from, to } : null;
}
