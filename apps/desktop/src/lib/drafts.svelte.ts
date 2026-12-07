// The user's solutions and choices, kept while the app is open. None of it is saved to disk.
import type { Language } from "./api";
import type { Filter } from "./judging";

export const drafts = $state({
  language: "lua" as Language,
  /** Solution text by `draftKey`. */
  source: {} as Record<string, string>,
  /** Code from outside the app that the user said they read, by `draftKey`. */
  accepted: {} as Record<string, boolean>,
  filter: { difficulty: "all", unsolved: false } as Filter,
});

/** One per profile, challenge revision and language: a changed challenge starts over. */
export const draftKey = (profile: string, id: number, revision: number, language: Language) =>
  `${profile}:${id}:${revision}:${language}`;
