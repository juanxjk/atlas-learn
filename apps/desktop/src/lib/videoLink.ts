// The YouTube link that makes a video block in a note. It follows `parse_link` in `crates/video/src/link.rs`, for the
// forms a person pastes as a whole line: `https:` only, a fixed list of hosts, no user name or port, one 11-character
// id that is never cut or repaired. Anything else stays text.

const ID = /^[A-Za-z0-9_-]{11}$/;
const WATCH_HOSTS = new Set(["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com"]);
const EMBED_HOSTS = new Set(["youtube-nocookie.com", "www.youtube-nocookie.com"]);

/** The longest link read, in characters (`MAX_LINK_BYTES` in the Rust crate). */
const MAX_LINK = 2000;

/** The video a link points at, or `null` when it is not exactly one YouTube video. */
export function videoIdOf(text: string): string | null {
  if (text.length > MAX_LINK || !/^https:\/\/[A-Za-z0-9.-]+[/?#]?/i.test(text)) return null;
  let url: URL;
  try {
    url = new URL(text);
  } catch {
    return null;
  }
  if (url.protocol !== "https:" || url.username || url.password || url.port) return null;
  const host = url.hostname.toLowerCase();
  const path = url.pathname.split("/").slice(1);
  if (path.length > 1 && path[path.length - 1] === "") path.pop();
  let id: string | undefined;
  if (host === "youtu.be") {
    if (path.length === 1) id = path[0];
  } else if (EMBED_HOSTS.has(host)) {
    if (path.length === 2 && path[0] === "embed") id = path[1];
  } else if (WATCH_HOSTS.has(host)) {
    if (path.length === 1 && path[0] === "watch") {
      const found = url.searchParams.getAll("v");
      if (found.length === 1) id = found[0];
    } else if (path.length === 2 && ["shorts", "embed", "live"].includes(path[0])) id = path[1];
  }
  return id !== undefined && ID.test(id) ? id : null;
}
