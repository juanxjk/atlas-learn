// The user's solutions and choices, kept while the app is open. None of it is saved to disk.
import type { Language } from "./api";
import { sourceHash } from "./codeConsent";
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

const hashOf = (language: string, starter: string) => sourceHash([{ name: language, content: starter }]);

/**
 * One per profile, challenge revision, language and starter code. The code is part of it because a revision number can
 * come back with other code (undoing an agent's import frees it): a tick or a solution kept for one code never applies to another.
 */
export const draftKey = (profile: string, id: number, revision: number, language: Language, starter: string) =>
  `${profile}:${id}:${revision}:${language}:${hashOf(language, starter)}`;

/** Drops the drafts of a challenge's earlier revisions and other starter code: no screen can show them again. */
export function dropOldDrafts(profile: string, id: number, revision: number, starter: Partial<Record<Language, string>>) {
  for (const key of Object.keys(drafts.source)) {
    const [of, challenge, at, language, hash] = key.split(":");
    if (of !== profile || challenge !== String(id)) continue;
    const code = starter[language as Language];
    if (at !== String(revision) || code === undefined || hash !== hashOf(language, code)) delete drafts.source[key];
  }
}

/** Drops what is kept for items that were deleted for good: nothing can show it again. */
export function dropItemDrafts(profile: string, ids: number[]) {
  const gone = new Set(ids.map(String));
  for (const record of [drafts.source, drafts.starter, drafts.accepted]) {
    for (const key of Object.keys(record)) {
      const [of, item] = key.split(":");
      if (of === profile && gone.has(item)) delete record[key];
    }
  }
}
