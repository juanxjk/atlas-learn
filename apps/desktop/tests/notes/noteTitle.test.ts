import { describe, expect, it } from "vitest";
import { MAX_NOTE_TITLE, noteTitle } from "$lib/notes/noteTitle";

const none = "Untitled note";

describe("noteTitle", () => {
  it("keeps a title that was typed", () => {
    expect(noteTitle("  Limits ", "# Other", none)).toBe("Limits");
  });

  it("uses the first line with text when the title is empty", () => {
    expect(noteTitle("", "\n\n  First line\nsecond", none)).toBe("First line");
    expect(noteTitle("   ", "x", none)).toBe("x");
  });

  it("drops Markdown marks", () => {
    expect(noteTitle("", "## **Big** idea", none)).toBe("Big idea");
    expect(noteTitle("", "- [x] a [link](https://example.com) here", none)).toBe("a link here");
    expect(noteTitle("", "> 1. quoted `code`", none)).toBe("quoted code");
  });

  it("skips fenced code and lines with nothing left", () => {
    expect(noteTitle("", "```js\nlet a = 1\n```\n\n---\nAfter", none)).toBe("After");
    expect(noteTitle("", "```\ncode\n```", none)).toBe(none);
  });

  it("falls back when the body has no text", () => {
    expect(noteTitle("", "", none)).toBe(none);
    expect(noteTitle("", " \n\t\n", none)).toBe(none);
    expect(noteTitle("", "#  ", none)).toBe(none);
  });

  it("cuts to the limit by characters, not bytes", () => {
    expect(Array.from(noteTitle("", "é".repeat(500), none))).toHaveLength(MAX_NOTE_TITLE);
    expect(Array.from(noteTitle("", "😀".repeat(500), none))).toHaveLength(MAX_NOTE_TITLE);
    expect(Array.from(noteTitle("", "a".repeat(MAX_NOTE_TITLE), none))).toHaveLength(MAX_NOTE_TITLE);
  });

  it("never shortens or reshapes a title that was typed", () => {
    const long = "a".repeat(200);
    expect(noteTitle(long, "", none)).toBe(long);
    expect(noteTitle("a  b", "", none)).toBe("a  b");
  });

  it("skips formula fences and closes a fence only with its own mark", () => {
    expect(noteTitle("", "$$\nx = 1\n$$\nText", none)).toBe("x = 1");
    expect(noteTitle("", "~~~\n```\nin\n~~~\nOut", none)).toBe("Out");
  });

  it("removes control characters from the body and normalizes to NFC", () => {
    expect(noteTitle("", "a\u0000b\u0007c", none)).toBe("a b c");
    expect(noteTitle("", "é", none)).toBe("é");
  });

  it("returns markup as plain text, to be escaped when shown", () => {
    expect(noteTitle("", "<script>alert(1)</script>", none)).toBe("<script>alert(1)</script>");
  });
});
