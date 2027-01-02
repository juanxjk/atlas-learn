// Content may come from an agent that read untrusted pages: treat all of it as hostile.
import DOMPurify from "dompurify";
import katex from "katex";
import { Marked, type TokenizerAndRendererExtension } from "marked";
import { type Marker, parseMarkers } from "./highlightSyntax";
import { videoOf } from "../video/videoSites";
import { parseTime, TIME_TOKEN } from "../video/videoTime";

const escape = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** Longer formulas are shown as their source. */
const MAX_FORMULA = 2000;

// A formula that defines its own macros can expand into minutes of work or run out of memory.
const MACROS = /\\(?:[egx]?def|let|futurelet|newcommand|renewcommand|providecommand|global)(?![a-zA-Z])/;

function formula(tex: string, display: boolean): string {
  const source = () => `<code>${escape(tex.slice(0, MAX_FORMULA))}</code>`;
  if (tex.length > MAX_FORMULA || MACROS.test(tex)) return source();
  try {
    return katex.renderToString(tex, { displayMode: display, throwOnError: false, maxExpand: 200, maxSize: 50 });
  } catch {
    // Deep nesting overflows the stack, which `throwOnError` does not cover.
    return source();
  }
}

/** A formula of a line of text, drawn on its own, with the limits a note's formulas have. */
export function renderFormula(tex: string): string {
  return DOMPurify.sanitize(formula(tex, false), { FORBID_TAGS: ["img", "iframe", "a", "form", "style"] });
}

function math(name: string, level: "block" | "inline", rule: RegExp, display: boolean): TokenizerAndRendererExtension {
  return {
    name,
    level,
    // Where this could begin. A display formula only starts its own line, or it would cut paragraphs apart.
    start: (src) => (display ? /\n\$\$/ : /\$/).exec(src)?.index,
    tokenizer(src) {
      const match = rule.exec(src);
      if (match) return { type: name, raw: match[0], tex: match[1] };
    },
    renderer: (token) => formula(token.tex, display),
  };
}

/**
 * A time in a note, `[1:30]`, is marked with a span so that a player can make it a button afterwards. It is only a
 * marker: with no player the text is just text. Code, links and an escaped bracket never reach this rule.
 */
const time: TokenizerAndRendererExtension = {
  name: "videoTime",
  level: "inline",
  start: (src) => src.indexOf("["),
  tokenizer(src) {
    const match = TIME_TOKEN.exec(src);
    if (match && parseTime(match[1]) !== null) return { type: "videoTime", raw: match[0], time: match[1] };
  },
  renderer: (token) => `<span class="md-time">[${escape(token.time)}]</span>`,
};

/**
 * A link of a supported video site alone on its line is a video: it is marked here, and the page where a player can be shown puts one in
 * its place. Anywhere else the link is shown as the text it is, and a link inside a sentence stays text.
 */
export const videoBlock: TokenizerAndRendererExtension = {
  name: "videoBlock",
  level: "block",
  // Where a paragraph can be cut: only after a line break (marked looks from the second character, so a start of the text
  // itself is the tokenizer's, never this).
  start: (src) => {
    // `marked` asks this for every paragraph of the note: most texts hold no such link, and a plain search says so first.
    if (!src.includes("https://")) return undefined;
    const found = /\n[ \t]*(?=https:\/\/)/i.exec(src);
    return found ? found.index + 1 : undefined;
  },
  tokenizer(src) {
    const match = /^[ \t]*(https:\/\/[^\s<>\uE000-\uE002]+)[ \t]*(?:\n|$)/i.exec(src);
    const video = match ? videoOf(match[1]) : null;
    if (match && video) return { type: "videoBlock", raw: match[0], video, url: match[1] };
  },
  renderer: (token) =>
    `<div class="md-video" data-site="${escape(token.video.site)}" data-video="${escape(token.video.id)}"${token.video.hash ? ` data-hash="${escape(token.video.hash)}"` : ""}${token.video.page ? ' data-page="1"' : ""}><p>${escape(token.url)}</p></div>`,
};

/** A highlight's placeholders (see below), whole or in part. */
const PLACEHOLDERS = /\uE000\d+\uE002|[\uE000-\uE002]/g;

const marked = new Marked({
  extensions: [
    videoBlock,
    time,
    math("blockMath", "block", /^\$\$([\s\S]+?)\$\$(?:\n|$)/, true),
    math("inlineMath", "inline", /^\$((?:\\.|[^$\\\n])+?)\$/, false),
  ],
  renderer: {
    // Raw HTML is shown as text, images and links are not followed.
    html: ({ text }) => escape(text),
    code: ({ text, lang }) =>
      `<pre><code data-lang="${escape((lang ?? "").replace(PLACEHOLDERS, "").trim().split(/\s+/)[0] ?? "")}">${escape(text.replace(PLACEHOLDERS, ""))}\n</code></pre>`,
    image: ({ text }) => escape(text),
    // The address sits in its own span so that counting and marking learned phrases can skip it.
    link: ({ text, href }) => `${escape(text)} <span class="md-href">(${escape(href)})</span>`,
  },
});

// Private-use characters carry a highlight through the Markdown renderer: `\uE000 index \uE002` opens, `\uE001` closes.
const OPEN = "\uE000";
const CLOSE = "\uE001";
const END = "\uE002";

/** `read`, with the last few results kept: a long note is read once to be shown, and again by every edit of it. */
function kept<T>(read: (text: string) => T, size = 4): (text: string) => T {
  const results = new Map<string, T>();
  return (text) => {
    if (results.has(text)) return results.get(text)!;
    const result = read(text);
    results.set(text, result);
    if (results.size > size) results.delete(results.keys().next().value!);
    return result;
  };
}

/** The tokens of a text, shared by what draws and what compares notes: neither changes them. */
const lexed = kept((text) => marked.lexer(text));

/** Bold, italic or struck text: where it is, marks included, and where its own text is. */
export type Formatting = { from: number; innerFrom: number; innerTo: number; to: number; del: boolean };

/** The formatting of a source without highlight markers, as ranges of it. One that cannot be placed is left out. */
export function formattingSpans(source: string): Formatting[] {
  const found: Formatting[] = [];
  /** Where `raw` is from `from` on, and how long it is there: its lines in a quote or a list have more before them. */
  const place = (raw: string, from: number): [number, number] => {
    if (!raw) return [-1, 0];
    // A table cell's `\|` reaches the token as `|`, and every line end as `\n`.
    if (!/[\n|]/.test(raw)) return [source.indexOf(raw, from), raw.length];
    const literal = (line: string) => line.replace(/[.*+?^${}()[\]\\]/g, "\\$&").replace(/\|/g, "\\\\?\\|");
    const lines = raw.replace(/\n+$/, "").split("\n").map(literal);
    const pattern = new RegExp(lines.join("(?:\\r\\n?|\\n)[ \\t>]*"), "g");
    pattern.lastIndex = from;
    const hit = pattern.exec(source);
    return hit ? [hit.index, hit[0].length] : [-1, 0];
  };
  const walk = (tokens: Drawn[], start: number, end: number) => {
    let cursor = start;
    for (const token of tokens) {
      const raw = token.raw ?? "";
      const [at, length] = place(raw, cursor);
      const placed = at >= 0 && at + length <= end;
      if (placed && (token.type === "strong" || token.type === "em" || token.type === "del")) {
        const marks = token.type === "strong" ? 2 : token.type === "em" ? 1 : /^~*/.exec(raw)![0].length;
        found.push({
          from: at,
          innerFrom: at + marks,
          innerTo: at + length - marks,
          to: at + length,
          del: token.type === "del",
        });
      }
      // A link's label is drawn as written: it holds no formatting.
      if (token.type !== "link" && token.type !== "image") {
        const inner =
          token.items ??
          (token.type === "table"
            ? [token.header!, ...token.rows!].flat().flatMap((cell) => cell.tokens ?? [])
            : token.tokens);
        if (inner) walk(inner as Drawn[], placed ? at : cursor, placed ? at + length : end);
      }
      if (placed) cursor = at + length;
    }
  };
  try {
    walk(lexed(source) as unknown as Drawn[], 0, source.length);
  } catch {
    // Too deep to be read: the check of what is shown still applies.
  }
  return found;
}

/** The source with each highlight marker replaced by placeholders, so its text is still rendered as Markdown. */
function withPlaceholders(source: string): { text: string; markers: Marker[] } {
  // The placeholders cannot come from the text itself.
  const clean = source.replace(/[\uE000-\uE002]/g, "\uFFFD");
  const markers = parseMarkers(clean);
  if (markers.length === 0) return { text: clean, markers };
  let text = "";
  let at = 0;
  markers.forEach((m, i) => {
    text += clean.slice(at, m.from) + OPEN + i + END + clean.slice(m.textFrom, m.textTo) + CLOSE;
    at = m.to;
  });
  return { text: text + clean.slice(at), markers };
}

/** The opening tag of a highlight: its index in the note, its color and its note, all escaped. */
function openTag(m: Marker, index: number): string {
  const color = m.color ? ` data-color="${m.color}"` : "";
  // The note itself is not in the text: a highlight with an id may have one, kept in the database under that id.
  const note = m.id ? ` data-id="${m.id}"` : "";
  return `<mark class="hl" data-i="${index}"${color}${note}>`;
}

/** A code block of a note, as the note view shows it. */
export type CodeBlock = {
  /** Its place among the code blocks of the note, fenced and indented, in reading order: the n-th `pre > code` of `render`. */
  index: number;
  /** Only a fenced block gets tools; an indented one is shown and nothing more. */
  fenced: boolean;
  /** The first word after the opening fence, lower-cased; empty when there is none. Never shown or put in HTML as it is. */
  lang: string;
  /** The language it can run in, by that word alone, or null. */
  run: "lua" | "javascript" | null;
  /** The text as shown, without the one line break the renderer adds after it. */
  text: string;
};

/** The language a block runs in, by the first word after its fence: only these words, nothing guessed (`node`, `luau` and `ts` do not run). */
export function blockLanguage(lang: string): "lua" | "javascript" | null {
  if (lang === "lua") return "lua";
  return lang === "js" || lang === "javascript" || lang === "mjs" || lang === "cjs" ? "javascript" : null;
}

type Token = { type: string; text?: string; lang?: string; codeBlockStyle?: string; tokens?: Token[]; items?: Token[] };

/**
 * The code blocks of a note, read the way `render` reads it (the same renderer, highlights and cleaning), so the n-th
 * block is the n-th `pre > code` it draws. Nothing is run or drawn here.
 */
export function codeBlocks(source: string): CodeBlock[] {
  try {
    const out: CodeBlock[] = [];
    const walk = (tokens: Token[]) => {
      for (const token of tokens) {
        if (token.type === "code") {
          const fenced = token.codeBlockStyle !== "indented";
          const lang = fenced
            ? ((token.lang ?? "").replace(PLACEHOLDERS, "").trim().split(/\s+/)[0] ?? "").toLowerCase()
            : "";
          out.push({
            index: out.length,
            fenced,
            lang,
            run: fenced ? blockLanguage(lang) : null,
            text: (token.text ?? "").replace(PLACEHOLDERS, ""),
          });
        }
        if (token.tokens) walk(token.tokens);
        if (token.items) walk(token.items);
      }
    };
    walk(lexed(withPlaceholders(source).text) as unknown as Token[]);
    return out;
  } catch {
    return [];
  }
}

/**
 * The code elements `render` drew in `root`, each with its block, in order. Empty unless every one lines up with its block,
 * text included, so a tool can never belong to other code than the one it sits under (a render that fell back to plain
 * text, for one, has none).
 */
export function pairCodeBlocks(root: ParentNode, blocks: CodeBlock[]): { block: CodeBlock; code: HTMLElement }[] {
  const codes = [...root.querySelectorAll<HTMLElement>("pre > code")].filter((code) => !code.closest("[data-note-ui]"));
  if (codes.length !== blocks.length || blocks.some((block, i) => codes[i].textContent !== `${block.text}\n`))
    return [];
  return blocks.map((block, i) => ({ block, code: codes[i] }));
}

type Drawn = Token & {
  raw?: string;
  href?: string;
  depth?: number;
  ordered?: boolean;
  start?: number | string;
  checked?: boolean;
  block?: boolean;
  tex?: string;
  url?: string;
  time?: string;
  header?: Drawn[];
  rows?: Drawn[][];
};

/** A character reference with a placeholder inside it, which is then shown as written and not as its character. */
const CUT_ENTITY = /&(?=[#a-z0-9]*[\uE000\uE001])(?:\uE000\d+\uE002|\uE001|[#a-z0-9])+;/i;

/** Whether a highlight from before this text ends inside it: the browser then ends a `<del>` there for good. */
function endsInside(raw: string): boolean {
  let open = 0;
  for (const [mark] of raw.matchAll(/[\uE000\uE001]/g)) if ((open += mark === "\uE000" ? 1 : -1) < 0) return true;
  return false;
}

/**
 * What `render` shows of a note with its highlights aside, block by block: the text and the formatting it is in, read by
 * the same Marked setup, with the highlight placeholders in place as they change what Markdown reads. Two blocks with the
 * same shape look the same but for their highlights. Null when the note cannot be read.
 */
export function shape(source: string): string[] | null {
  const bare = (s: string) => (CUT_ENTITY.test(s) ? s : s.replace(PLACEHOLDERS, ""));
  let out = "";
  const put = (token: Drawn) => {
    if (token.type === "space" || token.type === "def") return;
    // Text is only itself, however Marked cuts it into tokens, and so is a tag in a line, which is shown as written.
    const wrapped = token.type !== "text" && token.type !== "escape" && !(token.type === "html" && !token.block);
    if (wrapped)
      out += `\u0001${[token.type, token.depth, token.ordered, token.start, token.checked, token.lang, token.href, token.url, token.time].map((v) => bare(String(v ?? ""))).join("\u0003")}\u0002`;
    if (token.type === "del" && endsInside(token.raw ?? "")) out += "\u0005";
    if (token.type === "table") {
      for (const cells of [token.header!, ...token.rows!]) {
        for (const cell of cells) put({ ...cell, type: "cell" });
        out += "\u0004";
      }
    } else if (token.type === "link" || token.type === "image")
      out += bare(token.text ?? ""); // Drawn as written.
    else if (token.items) token.items.forEach((item) => put(item as Drawn));
    else if (token.tokens) token.tokens.forEach((child) => put(child as Drawn));
    else out += bare(token.text ?? token.tex ?? "");
    if (wrapped) out += "\u0004";
  };
  try {
    const blocks: string[] = [];
    for (const token of lexed(withPlaceholders(source).text) as unknown as Drawn[]) {
      out = "";
      put(token);
      if (out) blocks.push(out);
    }
    return blocks;
  } catch {
    return null;
  }
}

export function render(source: string): string {
  try {
    const { text, markers } = withPlaceholders(source);
    let html = marked.parser(lexed(text)) as string;
    html = html
      .replace(/\uE000(\d+)\uE002/g, (_, i: string) =>
        markers[Number(i)] ? openTag(markers[Number(i)], Number(i)) : "",
      )
      .replace(/\uE001/g, "</mark>")
      .replace(/[\uE000-\uE002]/g, "");
    return DOMPurify.sanitize(html, { FORBID_TAGS: ["img", "iframe", "a", "form", "style"] });
  } catch {
    // Extreme nesting: show the text rather than leave the screen broken.
    return `<pre>${escape(source)}</pre>`;
  }
}
