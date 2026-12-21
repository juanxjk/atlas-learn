// Times in a video note, written `m:ss` or `h:mm:ss`. These must read and write times exactly as `parse_time` and
// `format_time` in crates/core/src/video_notes.rs do: both are tested against crates/core/tests/video_time_cases.json.
import type { EditorState, TransactionSpec } from "@codemirror/state";

/** The largest time a line or a note can hold: 99:59:59. */
export const MAX_SECONDS = 99 * 3600 + 59 * 60 + 59;

const digits = (part: string, min: number, max: number): number | null =>
  part.length >= min && part.length <= max && /^[0-9]+$/.test(part) ? Number(part) : null;

/**
 * Reads `m:ss` or `h:mm:ss`: ASCII digits only, minutes under 60 and seconds under 60, hours up to two digits.
 * Anything else (`60:00`, `1:60`, `-1:00`, `١:٣٠`, a stray space) is not a time and gives `null`.
 */
export function parseTime(text: string): number | null {
  const parts = text.split(":");
  if (parts.length < 2 || parts.length > 3) return null;
  let h: number | null = 0;
  let m: number | null;
  let s: number | null;
  if (parts.length === 3) {
    h = digits(parts[0], 1, 2);
    m = digits(parts[1], 2, 2);
    s = digits(parts[2], 2, 2);
  } else {
    m = digits(parts[0], 1, 2);
    s = digits(parts[1], 2, 2);
  }
  if (h === null || m === null || s === null || m >= 60 || s >= 60) return null;
  return h * 3600 + m * 60 + s;
}

/** Writes whole seconds as `m:ss`, or `h:mm:ss` from an hour on. */
export function formatTime(seconds: number): string {
  const t = Math.floor(seconds);
  const h = Math.floor(t / 3600);
  const m = Math.floor(t / 60) % 60;
  const s = t % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

/** A time written in a note, in square brackets, at the start of the text given (and not the start of a link). */
export const TIME_TOKEN = /^\[([0-9]{1,2}:[0-9]{2}(?::[0-9]{2})?)\](?!\()/;

/** The text to put in a note for the player's time: `[m:ss]` of the whole second, or `null` for a time that is not one. */
export function timestampToken(seconds: number | null): string | null {
  if (seconds === null || typeof seconds !== "number" || !Number.isFinite(seconds) || seconds < 0) return null;
  return `[${formatTime(Math.min(Math.floor(seconds), MAX_SECONDS))}]`;
}

/** The change that writes the token and a space after the selection, as one step of the editor's undo; `null` if there is no time. */
export function insertTimeChange(state: EditorState, seconds: number | null): TransactionSpec | null {
  const token = timestampToken(seconds);
  if (!token) return null;
  const at = state.selection.main.to;
  return { changes: { from: at, insert: `${token} ` }, selection: { anchor: at + token.length + 1 }, userEvent: "input", scrollIntoView: true };
}
