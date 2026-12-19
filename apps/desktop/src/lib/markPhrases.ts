// Highlights the phrases a person marked as learned, in content that is already rendered and
// sanitized. It works on text nodes only and builds elements with `createElement` and `textContent`,
// so nothing in the content is ever read as HTML.
import { analyze, compilePhrases, type Coverage, type Match, type Place } from "./phrases";

/** Class of the element that wraps a marked phrase. */
export const MARK_CLASS = "phrase-mark";

// The old class name is kept on the element until its users move to `MARK_CLASS`.

/** Text inside these is not prose: code, formulas and the link addresses `markdown.ts` prints. */
export const SKIPPED ="pre, code, .katex, .md-href";

/** At most this many text nodes are looked at, to keep the window responsive on a huge note. */
export const MAX_TEXT_NODES = 20_000;

/** Removes every mark made by [`markPhrases`], leaving the original text. */
export function clearMarks(root: HTMLElement): void {
  // Innermost first: a mark can hold other marks, and replacing the outer one removes the rest with it.
  for (const mark of [...root.querySelectorAll(`mark.${MARK_CLASS}`)].reverse()) {
    mark.replaceWith(document.createTextNode(mark.textContent ?? ""));
  }
  root.normalize();
}

/** What `markPhrases` found out besides the marks. */
export interface MarkReport {
  /** Phrases that do not show because another highlight covers them: phrase to the phrase that covers it. */
  hiddenBy: Map<string, string>;
  /** Places that were found again but whose stored number or surroundings are out of date, with the current ones. */
  healed: { phrase: string; old: Place; next: Place }[];
}

/** What decides which of two overlapping highlights shows on the text they share. */
export interface Rank {
  /** How recent the highlight is: bigger is newer. */
  order: number;
  /** Whether it applies everywhere the text appears, as opposed to one place or a few. */
  everywhere: boolean;
}

/** A piece of a match that shows: a match covered in the middle shows as two pieces. */
export interface Run {
  match: Match;
  start: number;
  end: number;
}

/**
 * Which of two overlapping matches shows where they overlap. A bigger one that is newer and applies only in
 * some places covers the smaller one; otherwise the smaller one stays on top (so a short highlight is never
 * lost under a longer one that repeats everywhere or is older), and the newer one wins a tie in size.
 */
function above(a: Match, b: Match, rank: (match: Match) => Rank): Match {
  const length = (m: Match) => m.end - m.start;
  const covers = (x: Match, y: Match) => length(x) > length(y) && rank(x).order > rank(y).order && !rank(x).everywhere;
  if (covers(a, b)) return a;
  if (covers(b, a)) return b;
  if (length(a) !== length(b)) return length(a) < length(b) ? a : b;
  return rank(a).order >= rank(b).order ? a : b;
}

/**
 * Decides what shows on a text: every character belongs to the matches that cover it, and the one that is
 * `above` the others shows. Neighbouring characters that show the same match are one run. A match with no run
 * is hidden, and `hiddenBy` says by which phrase.
 */
export function paint(matches: Match[], rank: (match: Match) => Rank): { runs: Run[]; hiddenBy: Map<string, string> } {
  const edges = [...new Set(matches.flatMap((m) => [m.start, m.end]))].sort((x, y) => x - y);
  const runs: Run[] = [];
  const covering = new Map<Match, Match>();
  for (let i = 0; i + 1 < edges.length; i++) {
    const lo = edges[i];
    const hi = edges[i + 1];
    const here = matches.filter((m) => m.start <= lo && m.end >= hi);
    if (here.length === 0) continue;
    // The one that beats every other here; the comparison is not a total order, so if none does, the pairwise pick decides.
    const winner = here.find((m) => here.every((o) => o === m || above(m, o, rank) === m)) ?? here.reduce((best, m) => above(best, m, rank));
    for (const m of here) if (m !== winner && !covering.has(m)) covering.set(m, winner);
    const last = runs[runs.length - 1];
    if (last && last.match === winner && last.end === lo) last.end = hi;
    else runs.push({ match: winner, start: lo, end: hi });
  }
  const shown = new Set(runs.map((run) => run.match));
  const hiddenBy = new Map<string, string>();
  for (const [match, by] of covering) if (!shown.has(match)) hiddenBy.set(match.phrase, by.phrase);
  return { runs, hiddenBy };
}

const PUNCTUATION = /^\p{P}$/u;
const WORDY = /^[\p{L}\p{N}\p{M}]$/u;
/** Marks that open a quotation or a clause, and marks that end one: the ones kept when the other kind is inside a word. */
const OPENING = /^[¿¡(\[{«“‘"']$/u;
const CLOSING = /^[.,;:!?)\]}»”’…]$/u;
/** CJK and fullwidth punctuation: those scripts have no spaces, so a full stop is followed by the next sentence at once. */
const WIDE = /^[\u3000-\u303f\uff00-\uffef]$/u;

/**
 * Draws each match over the punctuation that touches it ("like?", "Waiter:", a quote or a bracket), so the mark looks like
 * what was selected. Matching and storage are by words and do not change: only the painted run grows. Punctuation inside
 * a word ("well-known", "don't", "3.5") is left out, and so is whatever another run already covers.
 */
export function reachPunctuation(text: string, runs: Run[]): void {
  for (let i = 0; i < runs.length; i++) {
    const run = runs[i];
    const match = run.match;
    if (run.start === match.start && runs[i - 1]?.match !== match) {
      const floor = runs[i - 1]?.end ?? 0;
      let from = run.start;
      while (from > floor && PUNCTUATION.test(text[from - 1])) from--;
      // Inside a word (a letter before the marks): one mark is part of the word and is left out; of several, only the
      // opening ones next to the word are kept ("hola,¿qué" keeps the ¿).
      if (from > 0 && from < run.start && WORDY.test(text[from - 1]) && !WIDE.test(text[run.start - 1])) {
        if (run.start - from > 1) while (from < run.start && !OPENING.test(text[from])) from++;
        else from = run.start;
      }
      if (from < run.start) run.start = from;
    }
    if (run.end === match.end && runs[i + 1]?.match !== match) {
      const ceiling = runs[i + 1]?.start ?? text.length;
      let to = run.end;
      while (to < ceiling && PUNCTUATION.test(text[to])) to++;
      if (to < text.length && to > run.end && WORDY.test(text[to]) && !WIDE.test(text[to - 1])) {
        // A letter right after the marks: one mark is part of a word and is left out; of several, the closing ones are kept.
        if (to - run.end > 1) while (to > run.end && !CLOSING.test(text[to - 1])) to--;
        else to = run.end;
      }
      if (to > run.end) run.end = to;
    }
  }
}

/** The matches to wrap: left to right, the longest first, none overlapping another. */
export function wrappable(matches: Match[]): Match[] {
  const sorted = [...matches].sort((a, b) => a.start - b.start || b.end - a.end);
  const picked: Match[] = [];
  let end = -1;
  for (const match of sorted) {
    if (match.start < end) continue;
    picked.push(match);
    end = match.end;
  }
  return picked;
}

function textNodes(root: HTMLElement): Text[] {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const found: Text[] = [];
  for (let node = walker.nextNode(); node && found.length < MAX_TEXT_NODES; node = walker.nextNode()) {
    if (!node.parentElement?.closest(SKIPPED)) found.push(node as Text);
  }
  return found;
}

/** Characters of context kept on each side of a place, before folding. */
const CONTEXT = 40;
/** One side of the context alone must have at least this many characters to find a place again. */
const ONE_SIDE = 8;
/** The core keeps at most this many characters of context on each side. */
const MAX_CONTEXT = 64;

/** The text around a place as it is stored: one spacing, no control characters, lowercase, NFKC. */
export function fold(text: string, keepEnd = false): string {
  const folded = dropHalves(text)
    .replace(/\s+/g, " ")
    .replace(/[\p{Cc}\p{Cf}]/gu, "")
    .normalize("NFKC")
    .toLowerCase();
  return dropHalves(keepEnd ? folded.slice(-MAX_CONTEXT) : folded.slice(0, MAX_CONTEXT));
}

/** Drops half of a character that a cut left at either end (an emoji split in two), which JSON cannot carry. */
function dropHalves(text: string): string {
  let out = text;
  if (out && /[\udc00-\udfff]/.test(out[0])) out = out.slice(1);
  if (out && /[\ud800-\udbff]/.test(out[out.length - 1])) out = out.slice(0, -1);
  return out;
}

/** The context of the range [start, end) of `full`, as it is stored with a place. */
export function contextAround(full: string, start: number, end: number): { before: string; after: string } {
  return {
    before: fold(full.slice(Math.max(0, start - CONTEXT), start), true),
    after: fold(full.slice(end, end + CONTEXT)),
  };
}

/** A match of a phrase in the prose: its text node, its range there and in the whole text, and its number. */
interface Candidate {
  node: number;
  start: number;
  end: number;
  from: number;
  to: number;
  nth: number;
}

/** Where each text node starts in the text of `root`, so a range of one can be told in terms of all. */
export function bases(root: HTMLElement): Map<Text, number> {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const found = new Map<Text, number>();
  let at = 0;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    found.set(node as Text, at);
    at += (node as Text).data.length;
  }
  return found;
}

/** Every match of each phrase in the prose, in reading order and numbered from 0. */
function collect(root: HTMLElement, nodes: Text[], phrases: string[], lang: string): Map<string, Candidate[]> {
  const matcher = compilePhrases(phrases, lang);
  const base = bases(root);
  const found = new Map<string, Candidate[]>();
  nodes.forEach((node, index) => {
    for (const match of analyze(node.data, matcher).matches) {
      const list = found.get(match.phrase) ?? [];
      const from = (base.get(node) ?? 0) + match.start;
      list.push({ node: index, start: match.start, end: match.end, from, to: from + (match.end - match.start), nth: list.length });
      found.set(match.phrase, list);
    }
  });
  return found;
}

/**
 * Which match each stored place is now. A place takes the match whose surroundings are the same on
 * both sides, else on one side that has at least `ONE_SIDE` characters; ties go to the match number nearest the old one. The match number
 * alone never decides: after an edit it could be another passage. A place with no such match is lost.
 * Returns match index to place index.
 */
export function assign(
  places: Place[],
  matches: { nth: number; before: string; after: string }[],
  repeated: (side: string) => boolean = () => false,
): Map<number, number> {
  const pairs: { place: number; match: number; score: number; distance: number }[] = [];
  places.forEach((place, p) =>
    matches.forEach((match, m) => {
      const sameBefore = match.before === place.before;
      const sameAfter = match.after === place.after;
      // Both sides the same is a match. One side alone is a match only if it says something: an empty side
      // (the start or end of the note) or a few characters are shared by other copies, and could take a copy
      // that was deleted for another one.
      // A side that is found more than once in the whole note does not tell which passage it belonged to: it may be
      // another line that happens to share it (`repeated`), so it is not enough alone. The place is lost instead.
      const alone = (side: string, kept: boolean) => kept && side.length >= ONE_SIDE && !repeated(side);
      const score = sameBefore && sameAfter ? 2 : (sameBefore && alone(place.before, true)) || (sameAfter && alone(place.after, true)) ? 1 : 0;
      if (score > 0) pairs.push({ place: p, match: m, score, distance: Math.abs(match.nth - place.nth) });
    }),
  );
  pairs.sort((a, b) => b.score - a.score || a.distance - b.distance || a.match - b.match);
  const usedPlaces = new Set<number>();
  const chosen = new Map<number, number>();
  for (const pair of pairs) {
    if (usedPlaces.has(pair.place) || chosen.has(pair.match)) continue;
    usedPlaces.add(pair.place);
    chosen.set(pair.match, pair.place);
  }
  return chosen;
}

/** The text of `root` as it was before any mark, as a detached copy: its prose nodes and its matches. */
function unmarked(root: HTMLElement) {
  const copy = root.cloneNode(true) as HTMLElement;
  clearMarks(copy);
  return copy;
}

/** How many times a phrase occurs in the prose of `root`, drawn or not. */
export function occurrences(root: HTMLElement, phrase: string, lang = "en"): number {
  const copy = unmarked(root);
  return collect(copy, textNodes(copy), [phrase], lang).get(phrase)?.length ?? 0;
}

/**
 * The place of a phrase that the range [from, to) of the text of `root` is: the match it overlaps
 * most, with its surroundings. `null` when the range is not on a match (for example across formatting).
 */
export function placeAt(root: HTMLElement, phrase: string, lang: string, from: number, to: number): Place | null {
  const copy = unmarked(root);
  const found = collect(copy, textNodes(copy), [phrase], lang).get(phrase) ?? [];
  let best: Candidate | null = null;
  let most = 0;
  for (const candidate of found) {
    const overlap = Math.min(to, candidate.to) - Math.max(from, candidate.from);
    if (overlap > most) {
      most = overlap;
      best = candidate;
    }
  }
  if (!best) return null;
  return { nth: best.nth, ...contextAround(copy.textContent ?? "", best.from, best.to) };
}

/** Where a range lies in the text of `root`, counted in characters from its start. */
export function offsetsOf(root: HTMLElement, range: Range): { from: number; to: number } {
  const before = document.createRange();
  before.selectNodeContents(root);
  before.setEnd(range.startContainer, range.startOffset);
  const from = before.toString().length;
  return { from, to: from + range.toString().length };
}

/**
 * Wraps every occurrence of `phrases` in `root` and returns how much of its prose they cover.
 * A phrase has to sit inside one text node: text split by inline formatting is not matched.
 * A phrase in `places` is wrapped only where one of its places now is (`data-place` is the index of
 * that place); every other phrase is wrapped everywhere. `colors` gives a phrase its color (`data-color`).
 * Where highlights overlap the text shows one of them (`paint`): a bigger, newer highlight that applies only in
 * some places covers the smaller one, any other overlap leaves the smaller on top. A highlight that does not
 * show at all is in `report.hiddenBy`, with the phrase that covers it, and a place that was found again with
 * out-of-date numbers or surroundings is in `report.healed`. Each mark has `data-from` and `data-to`,
 * the whole match's range in the page's text, whatever piece of it shows.
 */
export function markPhrases(
  root: HTMLElement,
  phrases: string[],
  lang = "en",
  places?: ReadonlyMap<string, Place[]>,
  colors?: ReadonlyMap<string, string>,
  report?: MarkReport,
  notes?: ReadonlyMap<string, string>,
): Coverage {
  clearMarks(root);
  const total: Coverage = { covered: 0, total: 0 };
  // The phrases are prepared once, and each text node is searched once.
  const matcher = compilePhrases(phrases, lang);
  const nodes = textNodes(root);
  const base = bases(root);
  // A highlight made later is newer; one with places applies only there, the others everywhere.
  const order = new Map(phrases.map((phrase, i) => [phrase, i] as const));
  const rank = (match: Match): Rank => ({ order: order.get(match.phrase) ?? 0, everywhere: !places?.has(match.phrase) });
  // Which match of a place-phrase each stored place is now, by node, start and phrase.
  const placed = new Map<string, number>();
  const slot = (index: number, match: { start: number; phrase: string }) => `${index}:${match.start}:${match.phrase}`;
  if (places && places.size > 0) {
    const full = root.textContent ?? "";
    // The whole text folded the same way as the surroundings, to tell whether a side is found in one passage only.
    const all = full.replace(/\s+/g, " ").replace(/[\p{Cc}\p{Cf}]/gu, "").normalize("NFKC").toLowerCase();
    const repeated = (side: string) => {
      const first = all.indexOf(side);
      return first >= 0 && all.indexOf(side, first + 1) >= 0;
    };
    for (const [phrase, list] of collect(root, nodes, [...places.keys()], lang)) {
      const around = list.map((c) => ({ nth: c.nth, ...contextAround(full, c.from, c.to) }));
      const stored = places.get(phrase) ?? [];
      for (const [m, p] of assign(stored, around, repeated)) {
        placed.set(slot(list[m].node, { start: list[m].start, phrase }), p);
        const next = { nth: list[m].nth, before: around[m].before, after: around[m].after };
        const old = stored[p];
        // A place found by one side only is written down only if no other copy shares that side: otherwise it
        // may be a neighbour's, and writing it would make a wrong match permanent.
        const bothSides = old.before === next.before && old.after === next.after;
        const sharesBefore = around.some((c, i) => i !== m && c.before === next.before);
        const sharesAfter = around.some((c, i) => i !== m && c.after === next.after);
        const sure = bothSides || (old.before === next.before && !sharesBefore) || (old.after === next.after && !sharesAfter);
        if (sure && (old.nth !== next.nth || old.before !== next.before || old.after !== next.after)) report?.healed.push({ phrase, old, next });
      }
    }
  }
  const keep = places && places.size > 0 ? (index: number) => (m: Match) => !places.has(m.phrase) || placed.has(slot(index, m)) : undefined;
  for (const [index, node] of nodes.entries()) {
    const text = node.data;
    const seen = analyze(text, matcher, keep?.(index));
    total.covered += seen.coverage.covered;
    total.total += seen.coverage.total;
    if (seen.matches.length === 0) continue;
    const { runs, hiddenBy } = paint(seen.matches, rank);
    reachPunctuation(text, runs);
    for (const [phrase, by] of hiddenBy) report?.hiddenBy.set(phrase, by);

    // The last piece of each highlight that shows: where its note icon goes.
    const lastRun = new Map<Match, Run>();
    for (const run of runs) lastRun.set(run.match, run);
    const out = document.createDocumentFragment();
    let at = 0;
    for (const run of runs) {
      if (run.start > at) out.append(text.slice(at, run.start));
      const mark = document.createElement("mark");
      mark.className = MARK_CLASS;
      // Which marked phrase this is, so a click on it can unmark the right one.
      mark.dataset.phrase = run.match.phrase;
      // Where the whole match lies in the text of the page, even if only a piece of it shows.
      const from = (base.get(node) ?? 0) + run.match.start;
      mark.dataset.from = String(from);
      mark.dataset.to = String(from + (run.match.end - run.match.start));
      // The last piece of a highlight that has a note carries a small icon, so it stands out from the others.
      const note = notes?.get(run.match.phrase);
      if (note) {
        // Every piece carries the note, which the page shows when the mouse is over it, and the last one has the badge.
        mark.dataset.noteText = note;
        if (lastRun.get(run.match) === run) mark.dataset.note = "";
      }
      const color = colors?.get(run.match.phrase);
      if (color) mark.dataset.color = color;
      const place = placed.get(slot(index, run.match));
      if (place !== undefined) mark.dataset.place = String(place);
      mark.textContent = text.slice(run.start, run.end);
      out.append(mark);
      at = run.end;
    }
    if (at < text.length) out.append(text.slice(at));
    node.replaceWith(out);
  }
  joinAcrossFormatting(root);
  return total;
}

const BLOCKS = "p, li, blockquote, td, th, h1, h2, h3, h4, h5, h6, div";

/**
 * A line with a bold name and text after it is two pieces of text, so two marks with the space between them left bare.
 * When two marks of the same color are in the same block, in different elements, and only white space lies between them,
 * the space is drawn as part of the second mark, so the line reads as one bar. Marks in the same element are left alone:
 * those are separate highlights side by side.
 */
function joinAcrossFormatting(root: HTMLElement) {
  const marks = [...root.querySelectorAll<HTMLElement>(`mark.${MARK_CLASS}`)];
  for (let i = 1; i < marks.length; i++) {
    const before = marks[i - 1];
    const mark = marks[i];
    if (before.parentElement === mark.parentElement) continue;
    // The space is the text just before the second mark, or just after the first (a bold word that comes second).
    const spaceBefore = mark.previousSibling;
    const spaceAfter = before.nextSibling;
    const isSpace = (n: Node | null): n is Text => !!n && n.nodeType === Node.TEXT_NODE && /^\s+$/.test(n.textContent ?? "");
    const gap = isSpace(spaceBefore) ? spaceBefore : isSpace(spaceAfter) ? spaceAfter : null;
    if (!gap) continue;
    if ((before.dataset.color ?? "") !== (mark.dataset.color ?? "")) continue;
    if (before.closest(BLOCKS) !== mark.closest(BLOCKS)) continue;
    // Nothing but the gap lies between the end of the first mark and the start of the second.
    const between = document.createRange();
    between.setStartAfter(before);
    between.setEndBefore(mark);
    if (!/^\s*$/.test(between.toString())) continue;
    if (gap === spaceBefore) mark.prepend(gap);
    else before.append(gap);
    // The CSS squares off the sides that meet and closes the hairline between them.
    before.dataset.join = `${before.dataset.join ?? ""} next`.trim();
    mark.dataset.join = `${mark.dataset.join ?? ""} prev`.trim();
  }
}
