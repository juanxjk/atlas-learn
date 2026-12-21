import { describe, expect, it } from "vitest";
import { countChars, isCaptionFile, LIMITS, overLimit, pasteStats, tooBig } from "./videoPaste";

describe("counting a pasted transcript", () => {
  it("counts code points, not UTF-16 units, as the core does", () => {
    const emoji = "😀".repeat(2000);
    expect(emoji.length).toBe(4000);
    expect(countChars(emoji)).toBe(2000);
    expect(pasteStats(emoji).longest).toBe(2000);
    expect(overLimit(emoji)).toBe(false);
    expect(overLimit("😀".repeat(2001))).toBe(true);
    expect(overLimit("a".repeat(2000))).toBe(false);
    expect(overLimit("a".repeat(2001))).toBe(true);
  });

  it("counts after NFC, so two code points that fold to one are one", () => {
    expect(countChars("e\u0301".repeat(2000))).toBe(2000);
    expect(overLimit("e\u0301".repeat(2000))).toBe(false);
  });

  it("counts lines that are not empty, and the whole text", () => {
    expect(pasteStats("a\r\n\r\nbb\n  \nccc")).toEqual({ chars: 6, lines: 3, longest: 3 });
    expect(overLimit("a\n".repeat(LIMITS.lines))).toBe(false);
    expect(overLimit("a\n".repeat(LIMITS.lines + 1))).toBe(true);
    expect(overLimit(`${"a".repeat(2000)}\n`.repeat(501))).toBe(true);
  });

  it("leaves a caption file to the core, which counts what it turns into", () => {
    const vtt = `WEBVTT\n\n${"00:00:01.000 --> 00:00:02.000\nhi\n\n".repeat(30_000)}`;
    expect(isCaptionFile(vtt)).toBe(true);
    expect(overLimit(vtt)).toBe(false);
    expect(isCaptionFile("1:00 plain")).toBe(false);
  });

  it("refuses to send what is far too big", () => {
    expect(tooBig("a".repeat(100))).toBe(false);
    expect(tooBig("a".repeat(4_000_001))).toBe(true);
  });
});
