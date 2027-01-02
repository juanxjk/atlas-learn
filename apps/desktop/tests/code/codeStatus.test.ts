import { Text } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { byteSize, cursorPosition, describeText, MAX_RUN_BYTES, MAX_SAVE_BYTES } from "$lib/code/codeStatus";

const doc = (text: string) => Text.of(text.split(/\r\n?|\n/));

describe("status of a text", () => {
  it("counts the size in UTF-8 bytes", () => {
    expect(byteSize("€".repeat(33_334))).toBe(100_002);
    expect(byteSize("")).toBe(0);
    expect(byteSize("😀")).toBe(4);
  });

  it("counts a CRLF break as two bytes and an LF break as one", () => {
    const text = doc("a\nb\nc");
    expect(describeText(text, 0, "\n").bytes).toBe(5);
    expect(describeText(text, 0, "\r\n").bytes).toBe(7);
  });

  it("counts columns in characters: an emoji is one column and a tab is one", () => {
    expect(cursorPosition(doc("😀x"), 3)).toEqual({ line: 1, column: 3 });
    expect(cursorPosition(doc("\tx"), 2)).toEqual({ line: 1, column: 3 });
    expect(cursorPosition(doc("ab\ncd"), 4)).toEqual({ line: 2, column: 2 });
  });

  it("starts an empty text at line 1, column 1, size 0", () => {
    expect(describeText(doc(""), 0, "\n")).toEqual({ line: 1, column: 1, bytes: 0, lineBreak: "LF" });
  });

  it("names the line break, and says mixed for a text that cannot be saved back exactly", () => {
    expect(describeText(doc("a"), 0, "\r\n").lineBreak).toBe("CRLF");
    expect(describeText(doc("a"), 0, null).lineBreak).toBe("mixed");
  });

  it("keeps the two limits the runner and the core use", () => {
    expect(MAX_RUN_BYTES).toBe(102_400);
    expect(MAX_SAVE_BYTES).toBe(100_000);
  });
});
