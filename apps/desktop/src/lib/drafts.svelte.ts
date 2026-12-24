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

/** One per profile, challenge revision and language: a changed challenge starts over. */
export const draftKey = (profile: string, id: number, revision: number, language: Language) =>
  `${profile}:${id}:${revision}:${language}`;

/** Drops the drafts of a challenge's earlier revisions: no screen can show them again. */
export function dropOldDrafts(profile: string, id: number, revision: number) {
  for (const key of Object.keys(drafts.source)) {
    const [of, challenge, at] = key.split(":");
    if (of === profile && challenge === String(id) && at !== String(revision)) delete drafts.source[key];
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
