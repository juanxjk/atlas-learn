// The video sites a note can show: YouTube, Vimeo, Dailymotion and Rumble. Everything that differs between them is here:
// which links are a video (only a whole, exact video link, `https:` only, fixed hosts, no user name or port), the address
// of the player built from the checked parts, and what is said to the player and believed from it. No script from any of
// them is loaded: the player's own `postMessage` is spoken by hand, and only where it is known to work. Dailymotion and
// Rumble have no such messages here, so their players only play: a time written in a note does not move them.
import {
  embedSrc as youtubeSrc,
  isReady as youtubeReady,
  isVideoId,
  listeningMessage,
  PLAYER_ORIGIN,
  seekMessage,
  timeFrom,
} from "./videoPlayer";

export type Site = "youtube" | "vimeo" | "dailymotion" | "rumble";

export const isSite = (value: unknown): value is Site =>
  value === "youtube" || value === "vimeo" || value === "dailymotion" || value === "rumble";

/**
 * A video of a site: its id and, for an unlisted Vimeo video, the hash its link carries. For Rumble, `page` says that the id
 * is the one of the video's page, which is not the id of its player: the player's id comes from Rumble when asked.
 */
export type VideoRef = { site: Site; id: string; hash?: string; page?: true };

const VIMEO_ID = /^[0-9]{1,12}$/;
const VIMEO_HASH = /^[A-Za-z0-9]{6,20}$/;
const DAILYMOTION_ID = /^[a-z0-9]{5,12}$/;
const RUMBLE_ID = /^v[a-z0-9]{3,12}$/;

/** The longest link read, in characters. */
const MAX_LINK = 2000;

const YOUTUBE_WATCH = new Set(["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com"]);
const YOUTUBE_EMBED = new Set(["youtube-nocookie.com", "www.youtube-nocookie.com"]);

function youtubeOf(url: URL): string | null {
  const host = url.hostname.toLowerCase();
  const path = segments(url);
  let id: string | undefined;
  if (host === "youtu.be") {
    if (path.length === 1) id = path[0];
  } else if (YOUTUBE_EMBED.has(host)) {
    if (path.length === 2 && path[0] === "embed") id = path[1];
  } else if (YOUTUBE_WATCH.has(host)) {
    if (path.length === 1 && path[0] === "watch") {
      const found = url.searchParams.getAll("v");
      if (found.length === 1) id = found[0];
    } else if (path.length === 2 && ["shorts", "embed", "live"].includes(path[0])) id = path[1];
  }
  return id !== undefined && isVideoId(id) ? id : null;
}

function segments(url: URL): string[] {
  const path = url.pathname.split("/").slice(1);
  if (path.length > 1 && path[path.length - 1] === "") path.pop();
  return path;
}

function vimeoOf(url: URL): { id: string; hash?: string } | null {
  const host = url.hostname.toLowerCase();
  const path = segments(url);
  if (host === "vimeo.com" || host === "www.vimeo.com") {
    if (path.length === 1 && VIMEO_ID.test(path[0])) return { id: path[0] };
    if (path.length === 2 && VIMEO_ID.test(path[0]) && VIMEO_HASH.test(path[1])) return { id: path[0], hash: path[1] };
  } else if (host === "player.vimeo.com" && path.length === 2 && path[0] === "video" && VIMEO_ID.test(path[1])) {
    const hash = url.searchParams.getAll("h");
    if (hash.length === 0) return { id: path[1] };
    if (hash.length === 1 && VIMEO_HASH.test(hash[0])) return { id: path[1], hash: hash[0] };
  }
  return null;
}

function dailymotionOf(url: URL): string | null {
  const host = url.hostname.toLowerCase();
  const path = segments(url);
  let id: string | undefined;
  if (host === "dai.ly") {
    if (path.length === 1) id = path[0];
  } else if (host === "dailymotion.com" || host === "www.dailymotion.com") {
    if (path.length === 2 && path[0] === "video") id = path[1];
    else if (path.length === 3 && path[0] === "embed" && path[1] === "video") id = path[2];
  }
  return id !== undefined && DAILYMOTION_ID.test(id) ? id : null;
}

/** Rumble: the embed address (the player's own id), or the address of a video's page (`/v<id>-<name>.html`, whose id is not the player's). */
function rumbleOf(url: URL): { id: string; page?: true } | null {
  const host = url.hostname.toLowerCase();
  const path = segments(url);
  if (host !== "rumble.com" && host !== "www.rumble.com") return null;
  if (path.length === 2 && path[0] === "embed" && RUMBLE_ID.test(path[1])) return { id: path[1] };
  const page = path.length === 1 ? /^(v[a-z0-9]{3,12})-[a-z0-9-]{1,200}\.html$/.exec(path[0]) : null;
  return page ? { id: page[1], page: true } : null;
}

/** The video a whole link points at, or `null` when it is not exactly one video of a supported site. */
export function videoOf(text: string): VideoRef | null {
  if (text.length > MAX_LINK || !/^https:\/\/[A-Za-z0-9.-]+[/?#]?/i.test(text)) return null;
  let url: URL;
  try {
    url = new URL(text);
  } catch {
    return null;
  }
  if (url.protocol !== "https:" || url.username || url.password || url.port) return null;
  // The host as written must be the host that was read: a default port (`:443`) or a look-alike dot (full-width, ideographic)
  // that the URL parser quietly turns into the real host is text, not a video link.
  if (text.slice("https://".length).split(/[/?#]/, 1)[0].toLowerCase() !== url.hostname) return null;
  const youtube = youtubeOf(url);
  if (youtube) return { site: "youtube", id: youtube };
  const vimeo = vimeoOf(url);
  if (vimeo) return { site: "vimeo", ...vimeo };
  const dailymotion = dailymotionOf(url);
  if (dailymotion) return { site: "dailymotion", id: dailymotion };
  const rumble = rumbleOf(url);
  return rumble ? { site: "rumble", ...rumble } : null;
}

/** Whether the parts are ones a player may be built from (checked again where the address is made). */
export function isVideo(ref: VideoRef): boolean {
  switch (ref.site) {
    case "youtube":
      return isVideoId(ref.id) && ref.hash === undefined;
    case "vimeo":
      return VIMEO_ID.test(ref.id) && (ref.hash === undefined || VIMEO_HASH.test(ref.hash));
    case "dailymotion":
      return DAILYMOTION_ID.test(ref.id) && ref.hash === undefined;
    case "rumble":
      return RUMBLE_ID.test(ref.id) && ref.hash === undefined;
  }
}

/** The part of a `message` event that is checked. */
type Incoming = { origin: string; source: unknown; data: unknown };

/** What to do with a site's player. */
export interface Player {
  origin: string;
  /** What the player's frame is allowed to ask of the window (the `allow` attribute): only its own origin gets it. */
  allow: string;
  /** The address of the player, or `null` when the parts are not a video. `start` is whole seconds, or `null`. */
  src(ref: VideoRef, origin: string, start: number | null): string | null;
  /** What to say to the player to start listening to it. */
  listening(): string[];
  /** What to say to move to `seconds` (and play), or `null` for a time that is not one or a player that cannot. */
  seek(seconds: number): string[] | null;
  isReady(event: Incoming, frame: unknown): boolean;
  time(event: Incoming, frame: unknown): number | null;
}

const MAX_MESSAGE = 20_000;
const MAX_START = 99 * 3600 + 59 * 60 + 59;

const youtube: Player = {
  origin: PLAYER_ORIGIN,
  allow: "fullscreen",
  src: (ref, origin, start) => youtubeSrc(ref.id, origin, start),
  listening: () => [listeningMessage()],
  seek: (seconds) => {
    const message = seekMessage(seconds);
    return message ? [message] : null;
  },
  isReady: youtubeReady,
  time: timeFrom,
};

const VIMEO_ORIGIN = "https://player.vimeo.com";

/** What Vimeo's player says, as an object: it sends JSON text. Anything else is `null`. */
function vimeoMessage(event: Incoming, frame: unknown): { event?: unknown; data?: unknown } | null {
  if (
    event.origin !== VIMEO_ORIGIN ||
    !frame ||
    event.source !== frame ||
    typeof event.data !== "string" ||
    event.data.length > MAX_MESSAGE
  )
    return null;
  try {
    const message = JSON.parse(event.data) as unknown;
    return typeof message === "object" && message !== null ? message : null;
  } catch {
    return null;
  }
}

// Vimeo's own embed code names its app and asks for these permissions: without them its player can fail to "authorize
// playback" in a webview.
const VIMEO_ALLOW = "fullscreen; autoplay; picture-in-picture; encrypted-media";

const vimeo: Player = {
  origin: VIMEO_ORIGIN,
  allow: VIMEO_ALLOW,
  src: (ref, _origin, start) => {
    if (!isVideo(ref) || ref.site !== "vimeo") return null;
    const hash = ref.hash ? `&h=${ref.hash}` : "";
    const at =
      typeof start === "number" && Number.isFinite(start) && start >= 0
        ? `#t=${Math.min(Math.floor(start), MAX_START)}s`
        : "";
    return `${VIMEO_ORIGIN}/video/${ref.id}?app_id=122963${hash}${at}`;
  },
  listening: () => [JSON.stringify({ method: "addEventListener", value: "timeupdate" })],
  seek: (seconds) =>
    typeof seconds !== "number" || !Number.isFinite(seconds) || seconds < 0
      ? null
      : [JSON.stringify({ method: "setCurrentTime", value: seconds }), JSON.stringify({ method: "play" })],
  isReady: (event, frame) => vimeoMessage(event, frame)?.event === "ready",
  time: (event, frame) => {
    const message = vimeoMessage(event, frame);
    if (message?.event !== "timeupdate" || typeof message.data !== "object" || message.data === null) return null;
    const seconds = (message.data as { seconds?: unknown }).seconds;
    return typeof seconds === "number" && Number.isFinite(seconds) && seconds >= 0 ? seconds : null;
  },
};

/** A player that is only shown: it has no messages here, so nothing is said to it and nothing is believed from it. */
const plain = (origin: string, address: (id: string) => string): Player => ({
  origin,
  allow: VIMEO_ALLOW,
  src: (ref) => (isVideo(ref) ? address(ref.id) : null),
  listening: () => [],
  seek: () => null,
  isReady: () => false,
  time: () => null,
});

// Dailymotion has no player here (see `VideoBlock.svelte`): its embed needs a Player ID of the page's own, so nothing is built.
const dailymotion: Player = { ...plain("https://www.dailymotion.com", () => ""), src: () => null };
const rumble = plain("https://rumble.com", (id) => `https://rumble.com/embed/${id}/`);

const players: Record<Site, Player> = { youtube, vimeo, dailymotion, rumble };

export const playerOf = (site: Site): Player => players[site];

/** Whether a time written in a note can move this site's player. */
export const canSeek = (site: Site): boolean => site === "youtube" || site === "vimeo";
