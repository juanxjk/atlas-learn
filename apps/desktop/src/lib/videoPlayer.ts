// The embedded YouTube player, spoken to with the IFrame API's postMessage protocol written by hand: no script
// from YouTube is loaded. Everything here is plain data in and out so it can be tested without a browser.

/** The only origin the player is loaded from, written to and listened to. */
export const PLAYER_ORIGIN = "https://www.youtube-nocookie.com";

/** The longest message from the player that is even parsed. */
const MAX_MESSAGE = 20_000;

const ID = /^[A-Za-z0-9_-]{11}$/;

/** A YouTube video id as stored: 11 characters of `A-Z a-z 0-9 _ -`. */
export const isVideoId = (id: unknown): id is string => typeof id === "string" && ID.test(id);

/** The origin written into the address, as the page has it; an odd one (`null`) is escaped, never trusted. */
const originPart = (origin: string) =>
  /^[a-z][a-z0-9+.-]*:\/\/[A-Za-z0-9.:[\]-]+$/.test(origin) ? origin : encodeURIComponent(origin);

/** The address of a video's page, as text to read and copy; the id is one that passed `isVideoId`. */
export const videoAddress = (id: string) => `youtube.com/watch?v=${id}`;

/** The most seconds the address can start at (the largest time a note can hold, 99:59:59). */
const MAX_START = 99 * 3600 + 59 * 60 + 59;

/**
 * The address of the player for a stored id, or `null` when the id is not one (so nothing is loaded). `start`, when
 * it is a finite number of at least 0, is written as whole seconds: the address is only ever the checked id, the
 * origin and a number.
 */
export function embedSrc(id: unknown, origin: string, start: number | null = null): string | null {
  if (!isVideoId(id)) return null;
  const at =
    typeof start === "number" && Number.isFinite(start) && start >= 0
      ? `&start=${Math.min(Math.floor(start), MAX_START)}`
      : "";
  return `${PLAYER_ORIGIN}/embed/${id}?enablejsapi=1&origin=${originPart(origin)}${at}`;
}

/** What to say to the player to start listening: it then reports the time as `infoDelivery` messages. */
export const listeningMessage = () => JSON.stringify({ event: "listening", id: 1, channel: "widget" });

/** The command that moves the video to `seconds` (and plays from there); `null` for a time that is not one. */
export function seekMessage(seconds: number): string | null {
  if (typeof seconds !== "number" || !Number.isFinite(seconds) || seconds < 0) return null;
  return JSON.stringify({ event: "command", func: "seekTo", args: [seconds, true] });
}

/** The part of a `message` event that is checked. */
export type Incoming = { origin: string; source: unknown; data: unknown };

/**
 * The time a message from the player reports, or `null` for anything else: another origin, another window, text
 * that is not JSON, another kind of message, or a time that is not a finite number of at least 0.
 */
export function timeFrom(event: Incoming, frame: unknown): number | null {
  if (event.origin !== PLAYER_ORIGIN) return null;
  if (!frame || event.source !== frame) return null;
  if (typeof event.data !== "string" || event.data.length > MAX_MESSAGE) return null;
  let message: unknown;
  try {
    message = JSON.parse(event.data);
  } catch {
    return null;
  }
  if (typeof message !== "object" || message === null) return null;
  const { event: kind, info } = message as { event?: unknown; info?: unknown };
  if (kind !== "infoDelivery" || typeof info !== "object" || info === null) return null;
  const time = (info as { currentTime?: unknown }).currentTime;
  return typeof time === "number" && Number.isFinite(time) && time >= 0 ? time : null;
}

/** Whether a message is the player saying it is ready, which is when to ask it to report the time. */
export function isReady(event: Incoming, frame: unknown): boolean {
  if (
    event.origin !== PLAYER_ORIGIN ||
    !frame ||
    event.source !== frame ||
    typeof event.data !== "string" ||
    event.data.length > MAX_MESSAGE
  )
    return false;
  try {
    const message = JSON.parse(event.data) as { event?: unknown } | null;
    return typeof message === "object" && message !== null && message.event === "onReady";
  } catch {
    return false;
  }
}
