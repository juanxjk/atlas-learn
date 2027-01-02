// Compares the highlight parser with Marked, which draws the note, on seeded random notes.
import { Marked } from "marked";
import { describe, expect, it } from "vitest";
import { masks, parseMarkers } from "$lib/markdown/highlightSyntax";

const marked = new Marked();

function random(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const SEEDS = 4_000;
type R = () => number;
const pick = <T>(r: R, list: T[]) => list[Math.floor(r() * list.length)];

/** Well-formed notes: paragraphs, closed fences, quotes and lists, nested. */
function blocks(r: R, depth: number, next: () => string): string[] {
  const out: string[] = [];
  const count = 1 + Math.floor(r() * 3);
  for (let i = 0; i < count; i++) {
    const kind = depth > 2 ? pick(r, ["p", "f"]) : pick(r, ["p", "f", "q", "l"]);
    if (kind === "p") out.push(next(), ...(r() < 0.3 ? [next()] : []));
    else if (kind === "f") {
      const f = pick(r, ["```", "~~~", "````"]);
      const pad = pick(r, ["", "", " ", "  "]);
      out.push(pad + f, pad + next(), ...(r() < 0.3 ? [""] : []), pad + f);
    } else if (kind === "q") {
      const lead = pick(r, ["", "", " "]);
      const mark = pick(r, ["> ", "> ", ">", " > "]);
      out.push(...blocks(r, depth + 1, next).map((l) => lead + (r() < 0.8 ? mark : "> ") + l));
    } else {
      const m = pick(r, ["- ", "* ", "1. ", "10. ", "-   "]);
      out.push(...blocks(r, depth + 1, next).map((l, k) => (k === 0 ? m : " ".repeat(m.length)) + l));
    }
    if (r() < 0.7) out.push("");
  }
  return out;
}

const PREFIXES = [
  "   - ",
  "   1. ",
  "  10. ",
  "",
  "",
  "",
  " ",
  "  ",
  "    ",
  "- ",
  "* ",
  "1. ",
  "> ",
  ">",
  " > ",
  "\t",
  ">\t",
  "  - ",
  "   ",
];
const BODIES = ["@", "@", "@", "```", "~~~", "````", "", "# h", "---", "<div>", "<!-- c", "-->", "text", "`", "```js"];

/** Lines of any shape. */
function lines(r: R, next: () => string): string[] {
  return Array.from({ length: 2 + Math.floor(r() * 7) }, () => {
    const body = pick(r, BODIES);
    return pick(r, PREFIXES) + (r() < 0.4 ? pick(r, PREFIXES) : "") + (body === "@" ? next() : body);
  });
}

/** How Marked shows each marker: as text, or in fenced, indented or inline code. */
function shown(body: string, ids: string[]) {
  const kinds = new Map<string, string>();
  void marked.walkTokens(marked.lexer(body), (t: any) => {
    const kind =
      t.type === "code"
        ? t.codeBlockStyle === "indented"
          ? "indented"
          : "fenced"
        : t.type === "codespan"
          ? "inline"
          : null;
    if (kind) for (const m of t.raw.matchAll(/==(w\d+)==/g)) kinds.set(m[1], kind);
  });
  const html = marked.parse(body) as string;
  return ids.filter((w) => html.includes(`==${w}==`)).map((w) => ({ w, kind: kinds.get(w) ?? "text" }));
}

/** Where the parser is known to differ from Marked: only notes with one of these may read differently. */
const GAPS: [string, (body: string) => boolean][] = [
  ["a list and a quote in one note", (b) => /(^|[ \t>])([-+*]|\d{1,9}[.)])([ \t]|$)/m.test(b) && />/.test(b)],
  ["raw HTML", (b) => /<|-->/.test(b)],
  ["tabs", (b) => b.includes("\t")],
  ["a list item with nothing after its marker", (b) => /(^|[ >])([-+*]|\d{1,9}[.)])[ \t]*\r?$/m.test(b)],
];

describe("the parser against Marked", () => {
  it.each([
    ["well-formed nested notes", blocks, "\n"],
    ["well-formed nested notes with CRLF", blocks, "\r\n"],
    ["lines of any shape", null, "\n"],
    ["lines of any shape with CRLF", null, "\r\n"],
  ] as const)(
    "reads %s the same, outside the named gaps",
    (_name, make, eol) => {
      const unexplained: string[] = [];
      let compared = 0;
      for (let seed = 0; seed < SEEDS; seed++) {
        const r = random(seed);
        const ids: string[] = [];
        const next = () => (ids.push(`w${ids.length}`), `==w${ids.length - 1}==`);
        const body = (make ? make(r, 0, next) : lines(r, next)).join(eol);
        if (GAPS.some(([, has]) => has(body))) continue;
        compared++;
        const read = new Set(parseMarkers(body).map((m) => body.slice(m.textFrom, m.textTo)));
        if (shown(body, ids).some((x) => read.has(x.w) !== (x.kind === "text"))) unexplained.push(body);
      }
      console.log(_name, "compared", compared, "of", SEEDS, "unexplained", unexplained.length);
      expect(compared).toBeGreaterThan(SEEDS / 20);
      expect(unexplained.sort((a, b) => a.length - b.length).slice(0, 3)).toEqual([]);
    },
    600_000,
  );
});

describe("inline formulas against Marked", () => {
  // The rule of `math` in markdown.ts.
  const formulas = new Marked({
    extensions: [
      {
        name: "inlineMath",
        level: "inline",
        start: (src: string) => /\$/.exec(src)?.index,
        tokenizer(src: string) {
          const match = /^\$((?:\\.|[^$\\\n])+?)\$/.exec(src);
          if (match) return { type: "inlineMath", raw: match[0] };
        },
      },
    ],
  });

  it("reads the same formulas in a line of text", () => {
    const parts = ["$", "$", "a", "b", " ", "=", "==", "\\", "."];
    for (let seed = 0; seed < SEEDS; seed++) {
      const r = random(seed);
      const body = "w " + Array.from({ length: 1 + Math.floor(r() * 12) }, () => pick(r, parts)).join("");
      if (body.includes("$$")) continue;
      const theirs: string[] = [];
      void formulas.walkTokens(formulas.lexer(body), (t) => {
        if (t.type === "inlineMath") theirs.push(t.raw);
      });
      const { formula } = masks(body);
      const ours: string[] = [];
      for (let i = 0; i < body.length; i++) {
        if (!formula[i]) continue;
        if (formula[i] === i + 1) ours.push("");
        ours[ours.length - 1] += body[i];
      }
      expect(ours, JSON.stringify(body)).toEqual(theirs);
    }
  });
});
