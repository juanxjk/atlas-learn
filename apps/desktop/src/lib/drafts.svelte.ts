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
  const [, profile, id, revision, language, starter] = JSON.parse(key) as [string, string, number, number, Language, string];
  return { profile, id, revision, language, starter };
}

/** Drops the drafts of a challenge's earlier revisions and other starter code: no screen can show them again. */
export function dropOldDrafts(profile: string, id: number, revision: number, starter: Partial<Record<Language, string>>) {
  for (const key of Object.keys(drafts.source)) {
    const of = partsOf(key);
    if (of?.profile !== profile || of.id !== id) continue;
    if (of.revision !== revision || starter[of.language] !== of.starter) delete drafts.source[key];
  }
}

/** Drops what is kept for items that were deleted for good: nothing can show it again. */
export function dropItemDrafts(profile: string, ids: number[]) {
  const gone = new Set(ids);
  for (const record of [drafts.source, drafts.starter, drafts.accepted]) {
    for (const key of Object.keys(record)) {
      const of = partsOf(key);
      if (of?.profile === profile && gone.has(of.id)) delete record[key];
    }
  }
}
