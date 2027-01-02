// What the status bar of a code editor shows, worked out from the text. Nothing here runs the text.
import type { Text } from "@codemirror/state";

/** The most the runner takes as source, in bytes (`MAX_SOURCE` in `crates/runner`). */
export const MAX_RUN_BYTES = 102_400;
/** The most a saved file may hold (`MAX_FILE_BYTES` in `crates/core/src/content/format.rs`). */
export const MAX_SAVE_BYTES = 100_000;

export type EditorStatus = {
  line: number;
  /** Counted in characters, not in UTF-16 units, so an emoji is one column and a tab is one. */
  column: number;
  /** The size of the text as it would be saved or run, in UTF-8 bytes. */
  bytes: number;
  lineBreak: "LF" | "CRLF" | "mixed";
};

const encoder = new TextEncoder();

/** The UTF-8 size of a text, without building the text when it is plain ASCII is not worth the trouble: the editor holds at most a few hundred KB. */
export const byteSize = (text: string) => encoder.encode(text).length;

export function cursorPosition(doc: Text, head: number): { line: number; column: number } {
  const line = doc.lineAt(head);
  let column = 1;
  // A loop over the characters, so a very long line costs no array on every arrow key.
  for (const _ of doc.sliceString(line.from, head)) column++;
  return { line: line.number, column };
}

/** The status when the size is already known, so moving the cursor does not measure the text again. */
export const statusFor = (doc: Text, head: number, bytes: number, separator: "\r\n" | "\n" | null): EditorStatus => ({
  ...cursorPosition(doc, head),
  bytes,
  lineBreak: separator === null ? "mixed" : separator === "\r\n" ? "CRLF" : "LF",
});

/** `separator` is the break the text is saved or run with, or null for a text that mixes breaks. */
export function describeText(doc: Text, head: number, separator: "\r\n" | "\n" | null): EditorStatus {
  return statusFor(doc, head, byteSize(doc.sliceString(0, doc.length, separator ?? "\n")), separator);
}
