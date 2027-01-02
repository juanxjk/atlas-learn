// The last time the player of each video reported, kept in memory for this session and this profile only. A player that
// is loaded again (after reading turns to editing, after the note is changed) starts there instead of at the
// beginning. Nothing is stored on disk. A video is told apart by its note and its id: the same video can be in two notes.
import { profiles } from "../profiles/profiles.svelte";

const positions = new Map<string, number>();

const keyOf = (spot: string) => `${profiles.list?.active ?? ""}:${spot}`;

/** Where a video is: the note it is in and its id. */
export const spotOf = (itemId: number | undefined, videoId: string) => `${itemId ?? ""}:${videoId}`;

/** Remembers the time, in seconds, of a video. A time that is not a finite number of at least 0 is ignored. */
export function rememberPosition(spot: string, seconds: number) {
  if (typeof seconds === "number" && Number.isFinite(seconds) && seconds >= 0) positions.set(keyOf(spot), seconds);
}

/** The time remembered for a video in this profile, or `null` when there is none. */
export const positionOf = (spot: string): number | null => positions.get(keyOf(spot)) ?? null;

/** Forgets everything, for tests. */
export const forgetPositions = () => positions.clear();
