// The title and picture shown on a video before it plays. They come from the video's site, so asking is a choice about this
// device (Settings), on by default and kept in the webview's storage like the theme. Answers are kept in memory for the
// session, so a video is asked about once; a failure is kept too and is silent: the video is just shown plainly.
import type { VideoPreview } from "../api";

export const PREVIEWS_KEY = "atlas-learn.videoPreviews";

/** Previews are on unless the stored value says "off". */
export const parsePreviews = (value: unknown): boolean => value !== "off";

function read(): string | null {
  try {
    return localStorage.getItem(PREVIEWS_KEY);
  } catch {
    return null;
  }
}

export const previewPrefs = $state({ on: parsePreviews(read()) });

export function setPreviews(on: boolean) {
  previewPrefs.on = on;
  try {
    localStorage.setItem(PREVIEWS_KEY, on ? "on" : "off");
  } catch {
    // Storage can be blocked; the choice then lasts until the app closes.
  }
}

/** Most requests at once, so a note with many videos does not open many connections together. */
const AT_ONCE = 3;
/** Most previews kept (each holds its picture as text, see `MAX_PICTURE_BYTES` in `crates/video`): the oldest are forgotten first. */
const KEEP = 60;
const seen = new Map<string, Promise<VideoPreview | null>>();
const waiting: (() => void)[] = [];
let running = 0;

function next() {
  while (running < AT_ONCE && waiting.length) {
    running++;
    waiting.shift()!();
  }
}

/**
 * The preview of a video (`key` names it: site, id and hash), asked of its site the first time only. `null` when it
 * could not be had, or when previews were turned off while it waited: neither is kept, so the next time asks again.
 */
export function previewOf(key: string, ask: () => Promise<VideoPreview>): Promise<VideoPreview | null> {
  let found = seen.get(key);
  if (!found) {
    found = new Promise<VideoPreview | null>((resolve) => {
      const forget = () => {
        seen.delete(key);
        resolve(null);
      };
      waiting.push(() => {
        // A request still waiting when the person turns previews off is never sent.
        if (!previewPrefs.on) {
          running--;
          forget();
          next();
          return;
        }
        ask()
          .then(resolve, forget)
          .finally(() => {
            running--;
            next();
          });
      });
      next();
    });
    seen.set(key, found);
    // Bounded: a long session over many notes does not keep every picture.
    if (seen.size > KEEP) seen.delete(seen.keys().next().value as string);
  }
  return found;
}

/** Forgets everything, for tests. */
export const forgetPreviews = () => {
  seen.clear();
  waiting.length = 0;
};
