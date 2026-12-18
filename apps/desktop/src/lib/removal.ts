// Finding the highlights inside a selection, so they can be removed together. DOM in, plain data out.
import type { NotePhrase, PhrasePlace, Removal } from "./api";

/** A highlight of one place that the selection only covers part of: it is trimmed, not removed. */
export interface Cut {
  norm: string;
  phrase: string;
  /** The stored place that is cut, and its number among the places of the phrase. */
  place: PhrasePlace;
  index: number;
  /** Where the whole match lies in the text of the note. */
  a: number;
  b: number;
  color: string;
  meaning: string;
}

/** What a selection would remove. */
export interface Targets {
  /** The distinct highlights fully inside the selection: a phrase that applies everywhere once, a place each. */
  removals: Removal[];
  /** Highlights the selection only cuts, and that are kept. */
  partial: number;
  /** Highlights of one place that the selection covers part of: they are trimmed. */
  cuts: Cut[];
  /** Everywhere highlights the selection covers part of: they are kept, since one place cannot be trimmed from them. */
  everywhereCut: number;
  /** The part of the text the selection covers, without the spaces and punctuation at its ends. */
  range: { from: number; to: number };
  /** Highlights that would go entirely and have a note, which goes with them. */
  notes: number;
  /** Everywhere highlights that are also drawn outside the selection, and so go from there too. */
  elsewhere: number;
  /** The phrases that would go entirely and have a note. */
  noted: string[];
}

const KEPT = /[\p{L}\p{N}\p{M}]/u;

/** The range of the text without the spaces and punctuation at its ends, which a drag over words often takes in. */
export function trimmed(text: string, from: number, to: number): { from: number; to: number } {
  let a = from;
  let b = to;
  while (a < b && !KEPT.test(text[a])) a++;
  while (b > a && !KEPT.test(text[b - 1])) b--;
  return { from: a, to: b };
}

/**
 * The highlights whose marks lie fully inside [from, to) of the text of `box`. Every piece of a highlight
 * carries the range of the whole match, so a highlight drawn as several pieces counts once. One that the
 * selection only cuts is kept, and one that another covers completely has no mark and is not here: it cannot
 * be seen, so it is not removed with the text.
 */
export function targetsIn(box: HTMLElement, from: number, to: number, entryOf: (phrase: string) => NotePhrase | undefined): Targets {
  type Match = { phrase: string; index: string | undefined; a: number; b: number };
  const matches = new Map<string, Match>();
  for (const mark of box.querySelectorAll<HTMLElement>("mark.phrase-mark")) {
    const phrase = mark.dataset.phrase;
    const a = Number(mark.dataset.from);
    const b = Number(mark.dataset.to);
    if (!phrase || Number.isNaN(a) || Number.isNaN(b)) continue;
    matches.set(`${phrase}\u0000${mark.dataset.place ?? "*"}\u0000${a}`, { phrase, index: mark.dataset.place, a, b });
  }
  const removals = new Map<string, Removal>();
  const wholePhrases = new Set<string>();
  const stays = new Map<string, Match[]>();
  for (const match of matches.values()) {
    const entry = entryOf(match.phrase);
    if (!entry) continue;
    const inside = match.a >= from && match.b <= to;
    if (!inside) {
      const list = stays.get(match.phrase);
      if (list) list.push(match);
      else stays.set(match.phrase, [match]);
      continue;
    }
    const place = match.index === undefined ? null : (entry.places[Number(match.index)] ?? null);
    // A place that is not known any more is not a target: the whole phrase would go by mistake.
    if (match.index !== undefined && !place) continue;
    removals.set(`${entry.norm}\u0000${match.index ?? "*"}`, { norm: entry.norm, place });
    if (place === null) wholePhrases.add(match.phrase);
  }
  // Which phrases go entirely: an everywhere one, or one that loses every one of its places.
  const goneBy = new Map<string, number>();
  for (const r of removals.values()) if (r.place) goneBy.set(r.norm, (goneBy.get(r.norm) ?? 0) + 1);
  let notes = 0;
  let elsewhere = 0;
  const noted: string[] = [];
  const seen = new Set<string>();
  for (const match of matches.values()) {
    const entry = entryOf(match.phrase);
    if (!entry || seen.has(entry.norm) || !removals.has(`${entry.norm}\u0000${match.index ?? "*"}`)) continue;
    seen.add(entry.norm);
    const everywhere = wholePhrases.has(match.phrase);
    const goes = everywhere || (goneBy.get(entry.norm) ?? 0) >= entry.places.length;
    if (goes && entry.meaning) {
      notes++;
      noted.push(entry.norm);
    }
    // A match of the phrase outside the selection that goes too, because the phrase applies everywhere.
    if (everywhere && (stays.get(match.phrase)?.length ?? 0) > 0) elsewhere++;
  }
  // Cut highlights that are kept: not those of a phrase that goes everywhere anyway.
  let partial = 0;
  for (const [phrase, list] of stays) {
    if (wholePhrases.has(phrase)) continue;
    partial += list.filter((m) => m.a < to && m.b > from).length;
  }
  const cuts: Cut[] = [];
  let everywhereCut = 0;
  for (const [phrase, list] of stays) {
    if (wholePhrases.has(phrase)) continue;
    const entry = entryOf(phrase);
    if (!entry) continue;
    for (const m of list) {
      if (!(m.a < to && m.b > from)) continue;
      const place = m.index === undefined ? null : (entry.places[Number(m.index)] ?? null);
      if (!place) {
        if (m.index === undefined) everywhereCut++;
        continue;
      }
      cuts.push({ norm: entry.norm, phrase, place, index: Number(m.index), a: m.a, b: m.b, color: entry.color, meaning: entry.meaning });
    }
  }
  return { removals: [...removals.values()], partial, cuts, everywhereCut, range: { from, to }, notes, elsewhere, noted };
}
