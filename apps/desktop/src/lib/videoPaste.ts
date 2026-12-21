// What the pasted-transcript box tells about its text. The core counts code points after NFC, never UTF-16 units or
// bytes, so this does too; an emoji is one character here and there.

/** The limits of a transcript, as in `crates/core/src/video_notes.rs`. */
export const LIMITS = { chars: 1_000_000, lines: 20_000, line: 2_000 } as const;

/** The most text the box sends at all: a WebVTT file is longer than the transcript it holds. */
export const MAX_PASTE = 4_000_000;

/** Code points of a text, in Unicode normal form C. */
export function countChars(text: string): number {
  let n = 0;
  for (const _ of text.normalize("NFC")) n++;
  return n;
}

export type PasteStats = { chars: number; lines: number; longest: number };

/** Characters, non-empty lines and the longest line of a text, counted as the core counts a transcript. */
export function pasteStats(text: string): PasteStats {
  let chars = 0;
  let lines = 0;
  let longest = 0;
  for (const raw of text.normalize("NFC").split(/\r\n|\r|\n/)) {
    const line = raw.trim();
    if (!line) continue;
    const n = countChars(line);
    lines++;
    chars += n;
    if (n > longest) longest = n;
  }
  return { chars, lines, longest };
}

/** Whether the text is a caption file, which is longer than the transcript it turns into. */
export const isCaptionFile = (text: string) => /-->/.test(text) || /^\s*(?:\uFEFF)?WEBVTT/.test(text);

/** Whether a plain-text paste is over a limit of the transcript. A caption file is judged by the core after it is converted. */
export function overLimit(text: string): boolean {
  if (isCaptionFile(text)) return false;
  const s = pasteStats(text);
  return s.chars > LIMITS.chars || s.lines > LIMITS.lines || s.longest > LIMITS.line;
}

/** Whether the text is too big to send at all. */
export const tooBig = (text: string) => text.length > MAX_PASTE * 2 || countChars(text) > MAX_PASTE;
