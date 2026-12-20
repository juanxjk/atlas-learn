// What the status bar of a code editor shows, worked out from the text. Nothing here runs the text.
import type { Text } from "@codemirror/state";

/** The most the runner takes as source, in bytes (`MAX_SOURCE` in `crates/runner`). */
export const MAX_RUN_BYTES = 102_400;
/** The most a saved file may hold (`MAX_FILE_BYTES` in `crates/core/src/format.rs`). */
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
  return { line: line.number, column: [...doc.sliceString(line.from, head)].length + 1 };
}

/** `separator` is the break the text is saved or run with, or null for a text that mixes breaks. */
export function describeText(doc: Text, head: number, separator: "\r\n" | "\n" | null): EditorStatus {
  const text = doc.sliceString(0, doc.length, separator ?? "\n");
  return {
    ...cursorPosition(doc, head),
    bytes: byteSize(text),
    lineBreak: separator === null ? "mixed" : separator === "\r\n" ? "CRLF" : "LF",
  };
}
