// The notes and learning statuses given to highlights in the note editor are held until the note is saved, then
// stored after its text. See NoteEditor.svelte.
import type { HighlightChange } from "./api";
import { parseMarkers } from "./highlightSyntax";

/** The most highlight notes one call changes (`MAX_HIGHLIGHT_NOTES_PER_CALL` in core). */
export const PER_CALL = 500;

/**
 * Stores the held changes once the note's text `body` is saved, in parts of {@link PER_CALL}.
 *
 * Only ids that `body` names are written: storing the text took the rows of every other id, so a change for one of
 * them (even one that clears) would bring a row back for a highlight that is gone. Such a change is not written and
 * stays held, in case the text names the id again before the next save.
 *
 * Each part is handed to `stored` as soon as it is stored, for the caller to take out of what it holds, so after a
 * failure what is still held is exactly what is left to write. A failure stops at that part and is thrown.
 */
export async function storeHeld(
  held: ReadonlyMap<string, HighlightChange>,
  body: string,
  write: (part: HighlightChange[]) => Promise<void>,
  stored: (part: HighlightChange[]) => void,
): Promise<void> {
  const named = new Set(parseMarkers(body).map((m) => m.id));
  const due = [...held.values()].filter((change) => change.id !== "" && named.has(change.id));
  for (let at = 0; at < due.length; at += PER_CALL) {
    const part = due.slice(at, at + PER_CALL);
    await write(part);
    stored(part);
  }
}

/** What is held once `part` is stored: an entry changed again meanwhile stays, with its newer value. */
export function without(held: ReadonlyMap<string, HighlightChange>, part: readonly HighlightChange[]): Map<string, HighlightChange> {
  const rest = new Map(held);
  for (const change of part) if (rest.get(change.id) === change) rest.delete(change.id);
  return rest;
}
