// The last time the player of each video note reported, kept in memory for this session and this profile only. A
// player that is loaded again (after reading turns to editing, after Save or Cancel, after the list is reordered)
// starts there instead of at the beginning. Nothing is stored on disk.
import { profiles } from "./profiles.svelte";

const positions = new Map<string, number>();

const keyOf = (itemId: number) => `${profiles.list?.active ?? ""}:${itemId}`;

/** Remembers the time, in seconds, of a note's video. A time that is not a finite number of at least 0 is ignored. */
export function rememberPosition(itemId: number, seconds: number) {
  if (typeof seconds === "number" && Number.isFinite(seconds) && seconds >= 0) positions.set(keyOf(itemId), seconds);
}

/** The time remembered for a note's video in this profile, or `null` when there is none. */
export const positionOf = (itemId: number): number | null => positions.get(keyOf(itemId)) ?? null;

/** Forgets a note's time, when its video is removed. */
export const forgetPosition = (itemId: number) => void positions.delete(keyOf(itemId));

/** Forgets everything, for tests. */
export const forgetPositions = () => positions.clear();
