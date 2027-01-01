// The user's solutions and choices, kept while the app is open. None of it is saved to disk.
import type { Language } from "./api";
import type { Filter } from "./judging";

export const drafts = $state({
  language: "lua" as Language,
  /** Solution text by `draftKey`. */
  source: {} as Record<string, string>,
  /** The starter each solution began from, to tell an edited one from any screen. */
  starter: {} as Record<string, string>,
  /** Code from outside the app that the user said they read, by `draftKey`. */
  accepted: {} as Record<string, boolean>,
  /** Solutions begun from code that did not ship with the app: they need a tick wherever they are used. */
  foreign: {} as Record<string, boolean>,
  /** The language a solution was written in, when it was taken into another one and not typed in since. */
  origin: {} as Record<string, Language>,
  /** When each solution was last typed, to offer the earlier ones from the newest. */
  edited: {} as Record<string, number>,
  filter: { difficulty: "all", unsolved: false } as Filter,
});

/**
 * One per profile, challenge revision, language and starter code. The code is part of it because a revision number can
 * come back with other code (undoing an agent's import frees it): a tick or a solution kept for one code never applies to
 * another. The whole text rather than a hash of it, which an agent could make two starters share.
 */
export const draftKey = (profile: string, id: number, revision: number, language: Language, starter: string) =>
  JSON.stringify(["challenge", profile, id, revision, language, starter]);

/** The parts of a challenge's key. Ticks for notes and code items are kept beside them, under other keys. */
function partsOf(key: string) {
  if (!key.startsWith('["challenge",')) return null;
  const [, profile, id, revision, language, starter] = JSON.parse(key) as [
    string,
    string,
    number,
    number,
    Language,
    string,
  ];
  return { profile, id, revision, language, starter };
}

/** An edited solution typed before the challenge was replaced. */
export type Earlier = { key: string; language: Language };

let stamp = 0;
export function markEdited(key: string) {
  drafts.edited[key] = ++stamp;
  delete drafts.origin[key];
}

/**
 * The most recently typed solution of this challenge kept for another revision or other starter code, in this language or in one the
 * challenge no longer has. It is never shown as this code's solution unless the user asks for it.
 */
export function earlierDraft(
  profile: string,
  id: number,
  current: string,
  language: Language,
  offered: Language[],
): Earlier | null {
  let found: Earlier | null = null;
  let newest = -Infinity;
  for (const [key, text] of Object.entries(drafts.source)) {
    const of = partsOf(key);
    if (key === current || of?.profile !== profile || of.id !== id) continue;
    const written = drafts.origin[key] ?? of.language;
    if (written !== language && offered.includes(written)) continue;
    if (text === of.starter) continue;
    const at = drafts.edited[key] ?? 0;
    if (at >= newest) [found, newest] = [{ key, language: written }, at];
  }
  return found;
}

/**
 * Makes an earlier solution the one of this code. An edited one already there is kept to be taken back: in the earlier
 * one's place when both are of one language, otherwise under a key of its own language, so it is never filed as another.
 */
export function useEarlier(from: string, key: string, starter: string) {
  const earlier = drafts.source[from];
  const now = drafts.source[key];
  const foreign = drafts.foreign[from] === true;
  const to = partsOf(key)!;
  const slot = partsOf(from)!.language;
  const found = drafts.origin[from] ?? slot;
  const written = drafts.origin[key] ?? to.language;
  const displaced = now !== undefined && now !== starter;
  const nowForeign = drafts.foreign[key] === true;
  // Last in line, so taking again goes through every earlier one.
  const last = Math.min(0, ...Object.values(drafts.edited)) - 1;
  dropDraft(from);
  if (displaced) {
    // A seventh part makes a key nothing else has; no screen's code is filed under it.
    const aside =
      written === slot
        ? from
        : JSON.stringify(["challenge", to.profile, to.id, to.revision, written, to.starter, last]);
    drafts.source[aside] = now;
    drafts.starter[aside] ??= starter;
    drafts.foreign[aside] = nowForeign;
    drafts.edited[aside] = last;
    delete drafts.origin[aside];
  }
  drafts.source[key] = earlier;
  drafts.starter[key] = starter;
  drafts.foreign[key] = foreign || nowForeign;
  markEdited(key);
  if (found !== to.language) drafts.origin[key] = found;
  delete drafts.accepted[key];
}

export function dropDraft(key: string) {
  delete drafts.source[key];
  delete drafts.foreign[key];
  delete drafts.edited[key];
  delete drafts.accepted[key];
  delete drafts.origin[key];
}

/** Drops what is kept for items that were deleted for good: nothing can show it again. */
export function dropItemDrafts(profile: string, ids: number[]) {
  const gone = new Set(ids);
  for (const record of [drafts.source, drafts.starter, drafts.accepted, drafts.foreign, drafts.edited, drafts.origin]) {
    for (const key of Object.keys(record)) {
      const of = partsOf(key);
      if (of?.profile === profile && gone.has(of.id)) delete record[key];
    }
  }
}
