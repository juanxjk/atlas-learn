// Changing the highlights of a note by changing its Markdown source. Every function takes the source and
// returns the new source; none touches the page. A highlight is `==text==` with an optional `{color id=…}`; its note
// is kept elsewhere under the id. An edit that would change the text shown or its formatting is refused.
import {
  type HighlightColor,
  MAX_MARKERS,
  WEB_ADDRESS,
  formatAttributes,
  masks,
  newHighlightId,
  parseMarkers,
} from "../markdown/highlightSyntax";
import { type Formatting, formattingSpans, shape } from "../markdown/markdown";
import { TIME_TOKEN, parseTime } from "../video/videoTime";

/** A highlight cut in two keeps its id on the first piece; the second gets a new one, and its note is a copy of the first one's. */
type Copy = { from: string; to: string };
/**
 * `starts`: for a paint, where each painted piece starts in the text without marker syntax. `partial`: some of what was
 * asked for could not be highlighted and was left as it was.
 */
export type Edit =
  | { ok: true; body: string; count: number; copies: Copy[]; starts?: number[]; partial?: boolean }
  | { ok: false; reason: "none" | "limit" | "touching" | "invalid" };

/** A highlight in the "plain" text: the source with every marker's `==` and attribute block taken out. */
interface Span {
  a: number;
  b: number;
  color: HighlightColor;
  id: string;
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
  const spans: Span[] = markers.map((m) => ({ a: map(m.textFrom), b: map(m.textTo), color: m.color, id: m.id }));
  return { plain, map, spans };
}

const PREFIX = /^[ \t]*(?:>[ \t]*)*(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)?(?:\[[ xX]\][ \t]+)?(?:#{1,6}[ \t]+)?/;

const NO_TEXT = /^ {0,3}(?:#{1,6}[ \t]*$|\[[^\]\n]+\]:[ \t]*\S+[ \t]*$|<[!/a-z][^<>]*>[ \t]*$)/i;
/** A character reference (`&amp;`): its name is not a word, and a marker inside it would break it. */
const ENTITY = /&(?:#\d{1,7}|#x[\da-f]{1,6}|[a-z][a-z\d]{1,31});/gi;
const withoutEntities = (text: string) => text.replace(ENTITY, (entity) => " ".repeat(entity.length));

const WORD_CHAR = /[\p{L}\p{N}\p{M}]/u;
const SCRIPTLESS = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u;
/** A character a marker cannot sit against: a letter or digit of a script that uses spaces. */
const isWord = (c: string | undefined) => c !== undefined && WORD_CHAR.test(c) && !SCRIPTLESS.test(c);

/** `text` with every character of its inline formulas replaced, so that nothing in a formula reads as text. */
function withoutFormulas(text: string, by: "x" | " "): string {
  if (!text.includes("$")) return text;
  const { formula } = masks(text);
  let out = "";
  for (let i = 0; i < text.length; i++) out += formula[i] ? by : text[i];
  return out;
}

/** Where the formula that holds the character at `i` ends. */
function formulaEnd(formula: Int32Array, i: number): number {
  let end = i;
  while (formula[end] === formula[i]) end++;
  return end;
}

const TAG = /<\/?[a-z][^<>\n]{0,500}>/iy;
/** From a tag's `<` to an address that is the value of one of its attributes. */
const ATTRIBUTE = /^<[a-z][a-z0-9-]*\s[^<>\n]*=[ \t]*["']?$/i;
/** A whole opening tag as Marked reads one, from its `<`: other text between `<` and `>` is text. */
const OPEN_TAG = /^<[a-z][a-z0-9-]*(?:\s+[a-z_:][a-z0-9_.:-]*(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'=<>`]+))?)*\s*\/?>/iy;
const PUNCTUATION = /^[\p{P}\p{S}]$/u;
/** A text ending in what a highlight can end with: no space, opening mark, quote or `=`, under any formatting marks. */
const ENDS_WORD = /[^\s\p{Ps}\p{Pi}"'=\\*_~][*_~]*$/u;

/** Whether `s`, an address and what runs on from it, closes the link label it is in: a `](` whose `[` is not in it. */
function closesLabel(s: string): boolean {
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    if (s[i] === "\\") i++;
    else if (s[i] === "[") depth++;
    else if (s[i] === "]" && depth-- === 0) return s[i + 1] === "(";
  }
  return false;
}

const OTHER_ADDRESS = /\b(?:www\.(?=[a-z0-9-])|ftp:\/\/)[^\s<>)]*/gi;
const ANGLE_EMAIL = /<[^\s<>@]{1,200}@[^\s<>]{1,200}>/g;

/** Where the video times (`[1:30]`) of a text are. A marker inside one would turn it into plain text. */
function timesIn(plain: string): [number, number][] {
  return [...plain.matchAll(new RegExp(TIME_TOKEN.source.slice(1), "g"))]
    .filter((m) => parseTime(m[1]) !== null && plain[m.index - 1] !== "\\")
    .map((m) => [m.index, m.index + m[0].length]);
}

/** The time that holds the character at `i` and the one before it, so that a range cannot end between them. */
const timeAround = (times: [number, number][], i: number) => times.find(([from, to]) => from < i && i < to);

const marksNeedText = (plain: string, s: Formatting) =>
  plain[s.innerTo] === "_" || (!MARKS.includes(plain[s.innerTo - 1]) && PUNCTUATION.test(plain[s.innerTo - 1]));

/**
 * [a, b) cut where a marker pair would not be read as one highlight: `<mark>` opened inside formatting ends for good
 * where that formatting closes, and struck text also ends a highlight that only closes inside it.
 */
function uncrossed(plain: string, a: number, b: number, spans: () => Formatting[]): [number, number][] {
  while (a < b && /\s/.test(plain[a])) a++;
  while (b > a && /\s/.test(plain[b - 1])) b--;
  if (a >= b) return [];
  // The marks of formatting alone show nothing to highlight; a `*` or `~` that is text does.
  if (/^[*_~\s]+$/.test(plain.slice(a, b))) {
    const syntax = (i: number) =>
      /\s/.test(plain[i]) || spans().some((s) => (i >= s.from && i < s.innerFrom) || (i >= s.innerTo && i < s.to));
    let i = a;
    while (i < b && syntax(i)) i++;
    if (i === b) return [];
  }
  if (!/[*_~]/.test(plain.slice(a, b + 1))) return [[a, b]];
  for (const s of spans()) {
    // A highlight from inside formatting stops before its closing marks when they follow punctuation (`**(a)**`), as a
    // marker after them would stop Markdown reading them, or when they close together with what holds them.
    if (
      a >= s.innerFrom &&
      a < s.innerTo &&
      b > s.innerTo &&
      b <= s.to &&
      (marksNeedText(plain, s) || spans().some((p) => p !== s && p.innerTo === s.to && p.from < s.from))
    )
      return uncrossed(plain, a, s.innerTo, spans);
    // The same for one that starts before formatting nested at the end of what holds it (`**big *bold***`).
    if (
      !s.del &&
      a < s.from &&
      b === s.to &&
      spans().some((p) => p !== s && p.innerTo === s.to && p.from < s.from && a >= p.innerFrom)
    )
      return uncrossed(plain, a, s.innerTo, spans);
    if (a >= s.innerFrom && a < s.to && b > s.to && /[^\s*_~]/.test(plain.slice(s.to, b))) {
      return [...uncrossed(plain, a, s.innerTo, spans), ...uncrossed(plain, s.to, b, spans)];
    }
    if (s.del && a < s.from && b > s.innerFrom && b <= s.innerTo) {
      return [...uncrossed(plain, a, s.from, spans), ...uncrossed(plain, s.innerFrom, b, spans)];
    }
  }
  return [[a, b]];
}

/** The formatting of a text, read only when a range has to be checked against it. */
function formattingOf(plain: string): () => Formatting[] {
  let found: Formatting[] | undefined;
  return () => (found ??= formattingSpans(plain));
}

/**
 * Where no marker can go or be: code and addresses, and after a bare address all up to the next space, as Marked reads
 * that as part of the link (less some punctuation at its end) and a marker there would end up in it. A tag ends the
 * address too, and is left out with it. A tag with an address in an attribute is left out whole.
 */
function blocked(plain: string, careful = false) {
  const { code, formula, bare } = masks(plain);
  const addresses = careful ? [...bare] : bare;
  if (careful) {
    // Addresses Marked also makes links of, or draws without their brackets.
    for (const m of plain.matchAll(OTHER_ADDRESS)) {
      if (code[m.index]) continue;
      addresses.push([m.index, m.index + m[0].length]);
      code.fill(1, m.index, m.index + m[0].length);
      formula.fill(0, m.index, m.index + m[0].length);
    }
    for (const m of plain.matchAll(ANGLE_EMAIL)) {
      if (formula[m.index]) continue;
      code.fill(1, m.index, m.index + m[0].length);
      formula.fill(0, m.index, m.index + m[0].length);
    }
    addresses.sort((x, y) => x[0] - y[0]);
  }
  let done = 0;
  for (const [from, to] of addresses) {
    if (to < done) continue;
    let start = to;
    let end = to;
    const lt = plain.lastIndexOf("<", from);
    const bracket = plain.lastIndexOf("[", from);
    // In a link's label: nothing after the link is part of the address.
    if (
      bracket >= 0 &&
      from - bracket < 500 &&
      /^\[[^\]\n]*$/.test(plain.slice(bracket, from)) &&
      closesLabel(plain.slice(from, to))
    )
      continue;
    if (lt >= 0 && from - lt < 500 && ATTRIBUTE.test(plain.slice(lt, from))) {
      // In a tag's attribute: the whole tag is left out, as a marker in it would make a link of the address.
      OPEN_TAG.lastIndex = 0;
      const tag = OPEN_TAG.exec(plain.slice(lt, to + 1000));
      if (tag && lt + tag[0].length > to) {
        start = lt;
        end = lt + tag[0].length;
      }
    }
    if (end === to) {
      const table = /^\s*\|/.test(plain.slice(plain.lastIndexOf("\n", from) + 1, from));
      for (
        ;
        end < plain.length && !/\s/.test(plain[end]) && !(table && plain[end] === "|" && plain[end - 1] !== "\\");
        end++
      ) {
        TAG.lastIndex = end;
        if (plain[end] === "<" && TAG.test(plain)) {
          end = TAG.lastIndex;
          break;
        }
      }
    }
    code.fill(1, start, end);
    formula.fill(0, start, end);
    done = end;
  }
  return { code, formula };
}

/** What {@link pieces} reads of a plain text: computed once for all the ranges of it. */
function reading(plain: string, careful = false) {
  // `shown`: to the helpers below a formula is one word, its marks and punctuation being TeX.
  return {
    ...blocked(plain, careful),
    shown: withoutFormulas(plain, "x"),
    times: timesIn(plain),
    formatting: formattingOf(plain),
    careful,
  };
}

/**
 * The pieces of [from, to) of the plain text that a highlight can cover: one per line and per table cell, without
 * the spaces around it, the marks that start a list item, quote or heading, code and addresses. An inline formula is
 * held whole, or left out when the range or a table cell cuts it. `attributes`: each marker gets an attribute block,
 * so it can close right against a `=`. `cut`: see {@link settle}.
 */
function pieces(
  plain: string,
  from: number,
  to: number,
  attributes: boolean,
  read = reading(plain),
  cut = true,
): [number, number][] {
  const { code, formula, shown, times, formatting, careful } = read;
  const out: [number, number][] = [];
  let lineStart = from === 0 ? 0 : plain.lastIndexOf("\n", from - 1) + 1;
  while (lineStart <= to && lineStart <= plain.length) {
    let lineEnd = plain.indexOf("\n", lineStart);
    if (lineEnd < 0) lineEnd = plain.length;
    const line = plain.slice(lineStart, lineEnd).replace(/\r$/, "");
    const lineTo = lineStart + line.length;
    const isTable = /^\s*\|/.test(line);
    // Rows that hold no text: a table's separator, a rule, a setext underline, an empty heading, a link definition,
    // a tag or comment on its own.
    const separator =
      (/^[\s|:-]+$/.test(line) && line.includes("-") && (line.includes("|") || /^\s*-{3,}\s*$/.test(line))) ||
      /^\s*([-*_]\s*){3,}$/.test(line) ||
      /^\s*(=+|-+)\s*$/.test(line) ||
      NO_TEXT.test(line);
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
        // Without code, display formulas and cut inline ones: what is left between them.
        const out_ = (i: number) =>
          code[i] === 1 && !(formula[i] && formula[i] - 1 >= ca && formulaEnd(formula, i) <= cb);
        let i = ca;
        while (i < cb) {
          while (i < cb && out_(i)) i++;
          const start = i;
          while (i < cb && !out_(i)) i++;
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
    // A closing marker cannot be followed by a letter: before an address the `(` or quote against it is left out.
    // Against a web address it can, after a word or what closes one (`see:`, `**Link:**`); an opening mark, a quote
    // or a `=` there is still left out, and the whole word before a `=`, as in `href="https://…`.
    const glued = code[b0] && isWord(plain[b0]) && b === b0;
    const close = glued && WEB_ADDRESS.test(plain.slice(b, b + 8)) ? beforeAddress(plain, a, b) : -1;
    if (close >= 0) b = close;
    else if (glued) {
      while (b > a && !formula[b - 1] && PUNCTUATION.test(plain[b - 1])) b--;
      if (plain[b] === "=") while (b > a && !/\s/.test(plain[b - 1])) b--;
    }
    // Marks right against code with a space on their other side only close or open the formatting around it
    // (**`x`** y): taken in, they would cross the highlight and leave it empty. Others are left, as moving the end past
    // them can break the formatting.
    if (code[a0 - 1]) a += /^[*_~]+(?=\s|$)/.exec(plain.slice(a, b))?.[0].length ?? 0;
    if (code[b0]) b -= /(?<=^|\s)[*_~]+$/.exec(plain.slice(a, b))?.[0].length ?? 0;
    while (a < b && /\s/.test(plain[a])) a++;
    while (b > a && /\s/.test(plain[b - 1])) b--;
    // Nor can a marker sit against a `=`, as three in a row are no marker: the whole word there is left out. After a
    // closing marker comes its attribute block, if it has one, and then a `=` is no bar.
    while (a < b && (plain[a] === "=" || plain[a - 1] === "=")) {
      while (a < b && !/\s/.test(plain[a])) a++;
      while (a < b && /\s/.test(plain[a])) a++;
    }
    while (b > a && (plain[b - 1] === "=" || (!attributes && plain[b] === "="))) {
      while (b > a && !/\s/.test(plain[b - 1])) b--;
      while (b > a && /\s/.test(plain[b - 1])) b--;
    }
    // A hard break written as a backslash at the end of a line is not text.
    if (b > a && plain[b - 1] === "\\" && (b === plain.length || plain[b] === "\n" || plain[b] === "\r")) b--;
    // A link's opening bracket left at the end of a piece would be a highlight of nothing, and takes its note.
    if (/^[^[\]\n]*\][([]/.test(plain.slice(b, b + 2000)))
      b -= /(?:\s*!?\[)+$/.exec(plain.slice(a, b))?.[0].length ?? 0;
    // Nor can a marker open right after a letter or close right before one: punctuation there is left out.
    if (careful) {
      const loose = (i: number) =>
        !code[i] && !formula[i] && !MARKS.includes(plain[i]) && /[\p{P}\p{S}\s]/u.test(plain[i]);
      while (a < b && isWord(plain[a - 1]) && loose(a)) a++;
      while (b > a && isWord(plain[b]) && loose(b - 1)) b--;
    }
    if (b > a) {
      // A time is held whole, like a formula.
      a = timeAround(times, a)?.[0] ?? a;
      b = timeAround(times, b)?.[1] ?? b;
      // A marker cannot sit between a formula or a time and a letter or digit (`$n$th`, `2$x$`): the piece takes them in.
      if (formula[a] || times.some(([from]) => from === a)) while (!code[a - 1] && isWord(plain[a - 1])) a--;
      if (formula[b - 1] || times.some(([, to]) => to === b)) while (!code[b] && isWord(plain[b])) b++;
      const whole = hoist(shown, ...reach(shown, a, b));
      for (const [x, y] of cut ? settle(shown, ...whole, attributes) : [whole])
        trimmedPieces.push(...uncrossed(plain, x, y, formatting));
    }
  }
  return trimmedPieces;
}

const CLOSING = /^[\p{Pe}\p{Pf}.,;:!?…。，、！？；："'’”]$/u;
const OPENING = /^[\p{Ps}\p{Pi}¿¡"'“‘]$/u;

/**
 * Takes in the punctuation that touches a piece: a closing mark right after its last word (`tea,`, `tea?`, `(tea)`)
 * and an opening one right before its first (`"tea`, `¿tea`). A mark inside a word (`3.5`, `e.g`) is left out.
 */
function reach(plain: string, from: number, to: number): [number, number] {
  let a = from;
  let b = to;
  if (WORD_CHAR.test(plain[b - 1] ?? "")) {
    let e = b;
    while (e < plain.length && CLOSING.test(plain[e]) && plain[e] !== "]") e++;
    if (e > b && !WORD_CHAR.test(plain[e] ?? "")) b = e;
  }
  if (WORD_CHAR.test(plain[a] ?? "")) {
    let s = a;
    while (s > 0 && OPENING.test(plain[s - 1]) && plain[s - 1] !== "[") s--;
    if (s < a && !WORD_CHAR.test(plain[s - 1] ?? "")) a = s;
  }
  return [a, b];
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

/** Whether `c`, next to a run of formatting marks, lets it open or close: a space, punctuation or the end. */
const edge = (c: string | undefined) => c === undefined || /\s/.test(c) || PUNCTUATION.test(c);
const blank = (c: string | undefined) => c === undefined || /\s/.test(c);
const isMark = (c: string | undefined) => c !== undefined && MARKS.includes(c);

/**
 * Where the other half of a run of marks is: the first marks from `i` on, going by `step` and staying in [from, to),
 * when they are exactly `run` and not escaped. Or -1: no half further off is taken.
 */
function otherHalf(plain: string, run: string, i: number, step: 1 | -1, from: number, to: number): number {
  while (i >= from && i < to && !isMark(plain[i])) i += step;
  if (i < from || i >= to) return -1;
  const at = step === 1 ? i : i - run.length + 1;
  const whole =
    at >= from &&
    at + run.length <= to &&
    plain.startsWith(run, at) &&
    !isMark(plain[at - 1]) &&
    !isMark(plain[at + run.length]);
  return whole && plain[at - 1] !== "\\" ? at : -1;
}

/** Whether an odd number of runs of this mark is in `s`: formatting of it is left open. */
const leftOpen = (s: string, mark: string) =>
  (s.match(/\*+|_+|~+/g) ?? []).filter((run) => run[0] === mark).length % 2 === 1;
const lineStartOf = (plain: string, i: number) => plain.lastIndexOf("\n", i - 1) + 1;

/** Whether an address is in the word around `i`: marks there are part of it. */
function inAddress(plain: string, i: number): boolean {
  let a = i;
  let b = i;
  while (a > 0 && i - a < 500 && !/\s/.test(plain[a - 1])) a--;
  while (b < plain.length && b - i < 500 && !/\s/.test(plain[b])) b++;
  return plain.slice(a, b).includes("://");
}

/**
 * A marker against the outer side of formatting that starts or ends with punctuation (`**Link:**`, `**(a)**`) stops
 * Markdown from reading the formatting, which would change the text shown. The marker goes inside the marks instead,
 * and the piece is cut where their other half is. Only a clear case is cut: the other half is the nearest marks, and
 * nothing is escaped, in an address or a link's label, or left against a `=`. Otherwise the piece stays as it is.
 */
function settle(plain: string, from: number, to: number, attributes: boolean): [number, number][] {
  const out: [number, number][] = [];
  const punctuation = (c: string) => c !== "=" && c !== "\\" && PUNCTUATION.test(c);
  // The parts still to read, the first of the text on top.
  const todo: [number, number][] = [[from, to]];
  // Where each run of marks of the line starts, by mark, read once: a long line is cut many times.
  const line = lineStartOf(plain, from);
  const starts: Record<string, number[]> = { "*": [], _: [], "~": [] };
  for (const run of plain.slice(line, to).matchAll(/\*+|_+|~+/g)) starts[run[0][0]].push(line + run.index);
  /** Whether formatting of the mark at `i` is left open there. */
  const openBefore = (i: number) => {
    const at = starts[plain[i]];
    let low = 0;
    for (let high = at.length; low < high;) {
      const mid = (low + high) >> 1;
      if (at[mid] < i) low = mid + 1;
      else high = mid;
    }
    return low % 2 === 1;
  };
  const part = (x: number, y: number) => {
    while (x < y && /\s/.test(plain[x])) x++;
    while (y > x && /\s/.test(plain[y - 1])) y--;
    if (y > x) todo.push([x, y]);
  };
  next: while (todo.length) {
    const [a, b] = todo.pop()!;
    let n = 0;
    while (n <= 3 && b - n > a && isMark(plain[b - n - 1])) n++;
    if (
      n &&
      n <= 3 &&
      b - n > a &&
      plain[b] !== "]" &&
      punctuation(plain[b - n - 1]) &&
      edge(plain[b]) &&
      !inAddress(plain, b - 1)
    ) {
      const i = otherHalf(plain, [...plain.slice(b - n, b)].reverse().join(""), b - n - 1, -1, a, b - n);
      if (i >= 0 && edge(plain[i - 1]) && !blank(plain[i + n]) && !inAddress(plain, i) && !openBefore(i)) {
        part(i + n, b - n);
        part(a, i);
        continue next;
      }
    }
    n = 0;
    while (n <= 3 && a + n < b && isMark(plain[a + n])) n++;
    if (
      n &&
      n <= 3 &&
      a + n < b &&
      plain[a - 1] !== "[" &&
      plain[a - 1] !== "\\" &&
      punctuation(plain[a + n]) &&
      edge(plain[a - 1]) &&
      !inAddress(plain, a)
    ) {
      const i = otherHalf(plain, [...plain.slice(a, a + n)].reverse().join(""), a + n, 1, a + n, b);
      if (i >= 0 && !blank(plain[i - 1]) && edge(plain[i + n]) && !inAddress(plain, i) && !openBefore(a)) {
        part(i + n, b);
        part(a + n, i);
        continue next;
      }
    }
    out.push([a, b]);
  }
  const against = out.some(([a, b]) =>
    [plain[a - 1], plain[a], plain[b - 1], attributes ? "" : plain[b]].includes("="),
  );
  return against ? [[from, to]] : out;
}

/**
 * Where a piece that ends right against a web address can close: after a word or what closes one (`see:`,
 * `**Link:**`), with marks that open what holds the address left outside. Or -1 when it cannot be told.
 */
function beforeAddress(plain: string, a: number, b: number): number {
  // A `==` in the text would close the highlight early.
  if (!ENDS_WORD.test(plain.slice(Math.max(a, b - 8), b)) || plain.slice(a, b).includes("==")) return -1;
  let n = 0;
  while (b - n > a && isMark(plain[b - n - 1])) n++;
  // Nothing left open on the line: marks at the end open. Left open before the piece: a marker would change what they do.
  if (n && !leftOpen(plain.slice(lineStartOf(plain, b), b - n), plain[b - 1])) b -= n;
  // Formatting that would be left half in the highlight and half out of it.
  return [..."*_~"].some((mark) => leftOpen(plain.slice(a, b), mark)) ? -1 : b;
}

/** The highlights of a note in reading order, as ranges of its text without any marker syntax. */
export function plainSpans(body: string): readonly Readonly<Span>[] {
  return toPlain(body).spans;
}

/**
 * Whether each block of `next` shows the text and formatting it did (`old`), or does with no highlight at all (`plain`),
 * which a note whose highlights already change them goes back to. A note too deep to be read can only lose highlights.
 */
function looksTheSame(old: string, plain: string, next: string, fewer: boolean): boolean {
  const after = shape(next);
  if (!after) return fewer;
  const before = shape(old);
  const same = after.join();
  if (before?.join() === same) return true;
  // The note without any highlight is read only when the note as it was does not answer.
  const bare = shape(plain);
  return (
    bare?.join() === same ||
    (before?.length === after.length &&
      bare?.length === after.length &&
      after.every((block, i) => block === before[i] || block === bare[i]))
  );
}

/** The source again from the plain text and the highlights of it, or why it cannot be. `old` is the source edited. */
function build(old: string, plain: string, spans: Span[]): Edit {
  const ordered = spans.filter((s) => s.b > s.a).sort((x, y) => x.a - y.a || x.b - y.b);
  const merged: Span[] = [];
  for (const span of ordered) {
    const last = merged[merged.length - 1];
    if (last && span.a < last.b) return { ok: false, reason: "invalid" };
    if (last && span.a === last.b) {
      // Two highlights with nothing between cannot be written; with the same color and at most one id they are one.
      if (last.color === span.color && (last.id === span.id || !last.id || !span.id)) {
        last.id ||= span.id;
        last.b = span.b;
        continue;
      }
      return { ok: false, reason: "touching" };
    }
    merged.push({ ...span });
  }
  if (merged.length > MAX_MARKERS) return { ok: false, reason: "limit" };
  // An id belongs to one highlight: a second piece of a cut one gets a new id, and a copy of the note.
  const taken = new Set(merged.map((span) => span.id).filter(Boolean));
  const seen = new Set<string>();
  const copies: Copy[] = [];
  for (const span of merged) {
    if (!span.id) continue;
    if (seen.has(span.id)) {
      const id = newHighlightId(taken);
      taken.add(id);
      copies.push({ from: span.id, to: id });
      span.id = id;
    }
    seen.add(span.id);
  }
  let body = "";
  let at = 0;
  for (const span of merged) {
    body += plain.slice(at, span.a) + "==" + plain.slice(span.a, span.b) + "==" + formatAttributes(span.color, span.id);
    at = span.b;
  }
  body += plain.slice(at);
  // What was written must read back as exactly these highlights.
  const back = parseMarkers(body);
  const same =
    back.length === merged.length &&
    back.every(
      (m, i) =>
        body.slice(m.textFrom, m.textTo) === plain.slice(merged[i].a, merged[i].b) &&
        m.color === merged[i].color &&
        m.id === merged[i].id,
    );
  return same && looksTheSame(old, plain, body, merged.length < parseMarkers(old).length)
    ? { ok: true, body, count: merged.length, copies }
    : { ok: false, reason: "invalid" };
}

/** The highlights with the part [a, b) taken out of them: a highlight it cuts through becomes two. */
function carve(plain: string, spans: Span[], a: number, b: number, formatting: () => Formatting[]): Span[] {
  const out: Span[] = [];
  const rest = (span: Span, from: number, to: number) => {
    for (const [x, y] of uncrossed(plain, from, to, formatting)) out.push({ ...span, a: x, b: y });
  };
  for (const span of spans) {
    if (span.b <= a || span.a >= b) out.push(span);
    else {
      if (span.a < a) rest(span, span.a, a);
      if (span.b > b) rest(span, b, span.b);
    }
  }
  return out;
}

/** The most builds, and the longest time, given to finding which pieces of a refused selection can be highlighted. */
const SALVAGE_TRIES = 32;
const SALVAGE_MS = 1500;

/**
 * For pieces that cannot all be written together: the edit with those that can, found by halves. Each edit kept has
 * passed every check of {@link build}. `edit`, the refusal, when none can.
 */
function salvage<T>(edit: Edit, pieces: T[], attempt: (some: T[]) => Edit): Edit {
  if (edit.ok || edit.reason !== "invalid" || pieces.length < 2) return edit;
  const start = performance.now();
  let tries = SALVAGE_TRIES;
  let held: T[] = [];
  let best: Edit = edit;
  const add = (group: T[]) => {
    if (tries-- <= 0 || performance.now() - start > SALVAGE_MS) return;
    const next = attempt([...held, ...group]);
    if (next.ok) {
      held = [...held, ...group];
      best = { ...next, partial: true };
    } else if (next.reason === "invalid" && group.length > 1) halves(group);
  };
  const halves = (group: T[]) => {
    const middle = group.length >> 1;
    add(group.slice(0, middle));
    add(group.slice(middle));
  };
  halves(pieces);
  return best;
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

const NOTHING: ReadonlySet<string> = new Set();

/** Whether all that `old` shows is under `span`: formatting marks at its ends show nothing. */
function within(plain: string, old: Span, span: Span): boolean {
  let { a, b } = old;
  while (a < b && MARKS.includes(plain[a])) a++;
  while (b > a && MARKS.includes(plain[b - 1])) b--;
  return a >= span.a && b <= span.b;
}

/** `held` are the ids something is kept for (a note, a status, a card). */
function paintPlain(
  old: string,
  plain: string,
  spans: Span[],
  ranges: [number, number][],
  color: HighlightColor,
  held: ReadonlySet<string>,
): Edit {
  // More than a note holds is refused before any of the work.
  if (ranges.length > MAX_MARKERS) return { ok: false, reason: "limit" };
  const attempt = (parts: [number, number][]): Edit => {
    let next = spans;
    const fresh: Span[] = [...parts].sort((x, y) => x[0] - y[0]).map(([a, b]) => ({ a, b, color, id: "" }));
    if (fresh.length === 0) return { ok: false, reason: "none" };
    const formatting = formattingOf(plain);
    for (const span of fresh) {
      // A highlight painted over whole hands its id, and so what is kept for it, to the new one. Of several, one with
      // something kept goes on; the caller asks before the others are lost.
      span.id = next.find((o) => o.id && held.has(o.id) && within(plain, o, span))?.id ?? "";
      next = carve(plain, next, span.a, span.b, formatting);
      next.push(span);
    }
    const left = tidy(plain, next);
    let edit = build(old, plain, left);
    if (!edit.ok && edit.reason === "invalid") {
      const inner = inward(plain, left, parts, formatting);
      if (inner && keeps(left, inner)) {
        const moved = build(old, plain, inner);
        if (moved.ok) edit = moved;
      }
    }
    return edit.ok ? { ...edit, starts: fresh.map((span) => span.a) } : edit;
  };
  const read = reading(plain);
  const found = (read: ReturnType<typeof reading>, cut: boolean) =>
    ranges.flatMap(([from, to]) => pieces(plain, from, to, color !== "", read, cut)).sort((x, y) => x[0] - y[0]);
  const whole = (read: ReturnType<typeof reading>) => {
    const parts = found(read, true);
    const edit = attempt(parts);
    if (edit.ok || edit.reason !== "invalid") return { edit, parts };
    // Cut at formatting it cannot be written: the pieces whole may.
    const uncut = found(read, false);
    if (uncut.join() === parts.join()) return { edit, parts };
    const again = attempt(uncut);
    return { edit: again.ok ? again : edit, parts };
  };
  const start = performance.now();
  const first = whole(read);
  // A text so slow to check is not tried again.
  if (first.edit.ok || first.edit.reason !== "invalid" || performance.now() - start > SALVAGE_MS) return first.edit;
  // Again with more left out: what is awkward for a marker (other addresses, punctuation against a word).
  const second = whole(reading(plain, true));
  if (second.edit.ok) return { ...second.edit, partial: true };
  const some = salvage(second.edit, second.parts, attempt);
  return some.ok ? some : first.edit;
}

/**
 * Highlights the source range [from, to) in a color. What it covers of other highlights is
 * taken from them, as a marker pen paints: the new one wins and the old one keeps the rest.
 */
export function paint(body: string, from: number, to: number, color: HighlightColor = "", held = NOTHING): Edit {
  return paintAll(body, [[from, to]], color, held);
}

/** The same for several ranges at once. */
export function paintAll(body: string, ranges: [number, number][], color: HighlightColor = "", held = NOTHING): Edit {
  const { plain, map, spans } = toPlain(body);
  return paintPlain(
    body,
    plain,
    spans,
    ranges.map(([from, to]) => [map(from), map(to)] as [number, number]),
    color,
    held,
  );
}

/** Whether every highlight with an id is still there. */
const keeps = (spans: Span[], next: Span[]) => spans.every((s) => !s.id || next.some((n) => n.id === s.id));

/**
 * What is left of highlights beside the `gone` ranges, with an end that sits right after (or a start right before)
 * formatting that ends (or starts) with punctuation (`==The **bold (a)**== `) moved inside the marks: Markdown stops
 * reading marks with a marker against that side. Null when no piece has such an end.
 */
function inward(plain: string, spans: Span[], gone: [number, number][], formatting: () => Formatting[]): Span[] | null {
  const apart = (x: number, y: number) => x <= y && !/\S/.test(plain.slice(x, y));
  let moved = false;
  const out = spans.flatMap((span) => {
    let { a, b } = span;
    const ends = gone.some(([x]) => apart(b, x));
    const starts = gone.some(([, y]) => apart(y, a));
    // Again after each move, as marks nest (`***(a)***`).
    for (let again = ends || starts; again;) {
      again = false;
      for (const s of formatting()) {
        // The piece starts before the formatting and ends with it, or the other way round; or it is the formatting whole.
        if (ends && s.to === b && a <= s.from && PUNCTUATION.test(plain[s.innerTo - 1])) {
          if (a === s.from) a = s.innerFrom;
          b = s.innerTo;
          again = true;
        }
        if (starts && s.from === a && b >= s.to && PUNCTUATION.test(plain[s.innerFrom])) {
          if (b === s.to) b = s.innerTo;
          a = s.innerFrom;
          again = true;
        }
      }
    }
    if (a === span.a && b === span.b) return [span];
    moved = true;
    return uncrossed(plain, a, b, formatting).map(([x, y]) => ({ ...span, a: x, b: y }));
  });
  return moved ? out : null;
}

/**
 * {@link build} of what is left after taking highlighting off the `gone` ranges. A marker left right against formatting
 * that ends in punctuation (`==see (tea)==**Link:**`) stops Markdown reading it: then the highlight next to the marks
 * gives up that punctuation mark, or, when the formatting is its own, ends inside the marks ({@link inward}). Refused
 * still if that would lose a highlight that has an id, and so maybe a note.
 */
function without(body: string, plain: string, spans: Span[], gone: [number, number][]): Edit {
  const edit = build(body, plain, spans);
  if (edit.ok || edit.reason !== "invalid") return edit;
  const inner = inward(plain, spans, gone, formattingOf(plain));
  if (inner && keeps(spans, inner)) {
    const moved = build(body, plain, inner);
    if (moved.ok) return moved;
  }
  const marksOnly = (x: number, y: number) => /^[*_~]+$/.test(plain.slice(x, y));
  const next = tidy(
    plain,
    spans.map((s) => {
      let { a, b } = s;
      if (PUNCTUATION.test(plain[a]) && gone.some(([, y]) => marksOnly(y, a))) a++;
      if (PUNCTUATION.test(plain[b - 1]) && gone.some(([x]) => marksOnly(b, x))) b--;
      return { ...s, a, b };
    }),
  );
  if (!keeps(spans, next)) return edit;
  const again = build(body, plain, next);
  return again.ok ? again : edit;
}

/** Takes the highlighting off the source range [from, to): a highlight it cuts through keeps what is outside. */
export function erase(body: string, from: number, to: number): Edit {
  const { plain, map, spans } = toPlain(body);
  let a = map(from);
  let b = map(to);
  // A formula goes whole: a marker cannot be written inside one.
  const { formula } = masks(plain);
  if (formula[a]) a = formula[a] - 1;
  if (b > 0 && formula[b - 1]) b = formulaEnd(formula, b - 1);
  // So does a time.
  const times = timesIn(plain);
  a = timeAround(times, a)?.[0] ?? a;
  b = timeAround(times, b)?.[1] ?? b;
  if (!spans.some((s) => s.a < b && s.b > a)) return { ok: false, reason: "none" };
  return without(body, plain, tidy(plain, carve(plain, spans, a, b, formattingOf(plain))), [[a, b]]);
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
  const taken = spans.filter((_, i) => gone.has(i)).map((s): [number, number] => [s.a, s.b]);
  return without(
    body,
    plain,
    spans.filter((_, i) => !gone.has(i)),
    taken,
  );
}

/** Changes the color or the id (its note's key) of a highlight, by its number. `undefined` leaves one as it is. */
export function changeMarker(body: string, index: number, change: { color?: HighlightColor; id?: string }): Edit {
  const { plain, spans } = toPlain(body);
  if (!spans[index]) return { ok: false, reason: "none" };
  const next = spans.map((s, i) => (i === index ? { ...s, color: change.color ?? s.color, id: change.id ?? s.id } : s));
  return build(body, plain, next);
}

/** Changes the color of several highlights at once. */
export function colorMarkers(body: string, indexes: number[], color: HighlightColor): Edit {
  const { plain, spans } = toPlain(body);
  const chosen = new Set(indexes);
  if (![...chosen].some((i) => spans[i])) return { ok: false, reason: "none" };
  return build(
    body,
    plain,
    spans.map((s, i) => (chosen.has(i) ? { ...s, color } : s)),
  );
}

/** Where `text` is in the plain text, as whole words, outside code, on one line. It may hold whole inline formulas. */
function matchesIn(plain: string, text: string): [number, number][] {
  const needle = text.trim();
  if (!needle || needle.includes("\n")) return [];
  const { code, formula } = blocked(plain);
  const shown = withoutFormulas(plain, "x");
  const found: [number, number][] = [];
  // Case-insensitive without changing lengths (lowercasing "İ" would).
  const finder = new RegExp(needle.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
  const own = masks(needle).formula;
  const entities = [...plain.matchAll(ENTITY)].map((m) => [m.index, m.index + m[0].length]);
  for (const hit of plain.matchAll(finder)) {
    const at = hit.index;
    const end = at + hit[0].length;
    if (isWord(shown[at - 1]) && isWord(shown[at])) continue;
    if (isWord(shown[end]) && isWord(shown[end - 1])) continue;
    // A match inside a character reference is not in what is shown.
    if (entities.some(([x, y]) => at < y && end > x && !(at <= x && end >= y))) continue;
    let fits = true;
    for (let i = at; fits && i < end; i++) {
      // A formula is matched whole and as written (`$X$` is not `$x$`); anything else in code is no match.
      if (formula[i])
        fits =
          formula[i] - 1 >= at && formulaEnd(formula, i) <= end && own[i - at] !== 0 && plain[i] === needle[i - at];
      else fits = !code[i] && own[i - at] === 0;
    }
    if (fits) found.push([at, end]);
  }
  return found;
}

/** Where a source position is in the plain text (the source without any marker syntax): it does not move when a highlight is added before it. */
export function plainPosition(body: string, index: number): number {
  let removed = 0;
  for (const m of parseMarkers(body)) {
    for (const [from, to] of [
      [m.from, m.textFrom],
      [m.textTo, m.to],
    ]) {
      if (index > from) removed += Math.min(index, to) - from;
    }
  }
  return index - removed;
}

/** How many times `text` is in the note as whole words outside code, highlighted or not. */
export function countOccurrences(body: string, text: string): number {
  return matchesIn(toPlain(body).plain, text).length;
}

/** Highlights every occurrence of `text` in the note (whole words, outside code). */
export function paintEvery(body: string, text: string, color: HighlightColor = "", held = NOTHING): Edit {
  const { plain, spans } = toPlain(body);
  return paintPlain(body, plain, spans, matchesIn(plain, text), color, held);
}

/** The words of a text, as ranges of it: by the segmenter where there is one (so Chinese and Japanese split too). */
function wordRanges(text: string): [number, number][] {
  const found: [number, number][] = [];
  if (typeof Intl !== "undefined" && "Segmenter" in Intl) {
    for (const part of new Intl.Segmenter(undefined, { granularity: "word" }).segment(text)) {
      if (!part.isWordLike) continue;
      const last = found[found.length - 1];
      // `well-known` and `don't` are one word: a single hyphen or apostrophe between letters joins them.
      if (last && part.index === last[1] + 1 && /['’-]/.test(text[last[1]])) last[1] = part.index + part.segment.length;
      else found.push([part.index, part.index + part.segment.length]);
    }
    return found;
  }
  for (const m of text.matchAll(/[\p{L}\p{N}\p{M}]+(?:['’-][\p{L}\p{N}\p{M}]+)*/gu))
    found.push([m.index, m.index + m[0].length]);
  return found;
}

/** How many words a text has, formulas aside. */
export function wordCount(text: string): number {
  return wordRanges(withoutFormulas(text, " ")).length;
}

/** Replaces a highlight of several words with one highlight per word, in its color; the id (its note) stays with the first. */
export function splitMarker(body: string, index: number): Edit {
  const { plain, spans } = toPlain(body);
  const span = spans[index];
  if (!span) return { ok: false, reason: "none" };
  // Words break at formulas, which then lose the highlight.
  const words = wordRanges(withoutEntities(withoutFormulas(plain, " ")).slice(span.a, span.b));
  if (words.length < 2) return { ok: false, reason: "none" };
  const shown = withoutFormulas(plain, "x");
  const pieces: Span[] = words.map(([a, b], i) => {
    const [x, y] = hoist(shown, span.a + a, span.a + b);
    return { a: Math.max(span.a, x), b: Math.min(span.b, y), color: span.color, id: i === 0 ? span.id : "" };
  });
  // A mark between two words (`a-b`, a comma) is left out of the highlights; the words keep a space or mark between them.
  const edit = build(body, plain, [...spans.filter((_, i) => i !== index), ...pieces]);
  // Words with nothing between them (Chinese, Japanese) join back into the same highlight: nothing was split.
  return edit.ok && edit.body === body ? { ok: false, reason: "none" } : edit;
}

/** Changes the ids of several highlights at once, by their numbers: an empty id takes it off. */
export function setIds(body: string, ids: ReadonlyMap<number, string>): Edit {
  const { plain, spans } = toPlain(body);
  if (![...ids.keys()].some((i) => spans[i])) return { ok: false, reason: "none" };
  return build(
    body,
    plain,
    spans.map((s, i) => (ids.has(i) ? { ...s, id: ids.get(i)! } : s)),
  );
}

/**
 * Highlights each word of the source range [from, to) on its own, in a color, each with a new id from `newId`. Only for a
 * range that touches no highlight and holds two words or more: a word already highlighted is never painted over.
 */
export function paintWords(body: string, from: number, to: number, color: HighlightColor, newId: () => string): Edit {
  const { plain, map, spans } = toPlain(body);
  const a = map(from);
  const b = map(to);
  if (spans.some((s) => s.a < b && s.b > a)) return { ok: false, reason: "none" };
  const fresh: Span[] = [];
  const blank = withoutEntities(withoutFormulas(plain, " "));
  const shown = withoutFormulas(plain, "x");
  const times = timesIn(plain);
  for (const [pa, pb] of pieces(plain, a, b, true)) {
    for (const [x, y] of wordRanges(blank.slice(pa, pb))) {
      // Marks alone are no word, and neither is a part of a time.
      if (/^[*_~]+$/.test(blank.slice(pa + x, pa + y)) || times.some(([from, to]) => pa + x < to && pa + y > from))
        continue;
      const [wa, wb] = hoist(shown, pa + x, pa + y);
      fresh.push({ a: Math.max(pa, wa), b: Math.min(pb, wb), color, id: newId() });
    }
  }
  if (fresh.length < 2) return { ok: false, reason: "none" };
  const attempt = (words: Span[]) => build(body, plain, [...spans, ...words]);
  return salvage(attempt(fresh), fresh, attempt);
}
