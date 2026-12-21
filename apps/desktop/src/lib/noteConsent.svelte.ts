// Code in a note that did not start in the app runs, or opens in an editor, only after the user says they read it.
// The tick is the interface's, kept in memory and never saved; nothing below the interface enforces it (docs/security.md).
import { drafts } from "./drafts.svelte";

/** What a tick is for: the block's language and its exact text. */
export type ConsentBlock = { lang: string; run: "lua" | "javascript" | null; text: string };

/**
 * One tick per profile, note, language and exact text. There is no revision in it, so a highlight added to the note keeps
 * the tick, and the whole text rather than a hash of it, so no other code can ever share it. Two identical blocks of one
 * note share one tick. The parts are JSON, never joined with a separator: the fence word and the text are the note
 * author's and may hold any character, so a decoy block cannot be built to share the key of another.
 */
export const noteConsentKey = (profile: string, note: number, block: ConsentBlock) =>
  JSON.stringify(["note", profile, note, block.run ?? block.lang, block.text]);

export const hasRead = (key: string) => drafts.accepted[key] === true;

export function setRead(key: string, read: boolean) {
  if (read) drafts.accepted[key] = true;
  else delete drafts.accepted[key];
}

/**
 * Invisible and text-direction characters (Unicode Cf, and the default-ignorable ones that are not Cf, such as the Hangul
 * filler U+3164 and variation selectors): the note view may reorder or hide them, the editor shows each one.
 */
export const hasHiddenCharacters = (text: string) => /[\p{Cf}\p{Default_Ignorable_Code_Point}]/u.test(text);

/**
 * Which notes are the user's own, asked of the core once per note version while the screen is open. A note is own only
 * once the core said so: while the answer is pending, when it failed, or when it was never asked, it is not. The core
 * is told the version on show and says no when the note was saved since, so an answer is never for another text.
 */
export function createOwnership(ask: (id: number, revision: number) => Promise<boolean>) {
  const known = $state<Record<string, boolean>>({});
  const asked = new Set<string>();
  let closed = false;
  return {
    /** Asks about one version of a note, unless it was asked already. */
    want(id: number, revision: number) {
      const key = `${id}:${revision}`;
      if (asked.has(key) || closed) return;
      asked.add(key);
      ask(id, revision).then(
        (own) => {
          if (!closed) known[key] = own === true;
        },
        () => {
          if (!closed) known[key] = false;
        },
      );
    },
    own: (id: number, revision: number) => known[`${id}:${revision}`] === true,
    /** The screen was left: answers that arrive later are dropped. */
    dispose() {
      closed = true;
    },
  };
}

export type Ownership = ReturnType<typeof createOwnership>;
