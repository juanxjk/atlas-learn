import { describe, expect, it } from "vitest";
import cases from "../../../../testdata/video_time_cases.json";
import { formatTime, MAX_SECONDS, parseTime, TIME_TOKEN } from "$lib/video/videoTime";

// The same table is read by crates/core/src/notes/video_notes.rs, so both languages read and write a time the same way.
describe("times, shared with the core", () => {
  it("has enough cases", () => {
    expect(cases.parse.length).toBeGreaterThanOrEqual(30);
    expect(cases.format.length).toBeGreaterThanOrEqual(8);
  });

  for (const c of cases.parse) {
    it(`reads ${JSON.stringify(c.text)} as ${c.seconds}`, () => {
      expect(parseTime(c.text)).toBe(c.seconds);
    });
  }

  for (const c of cases.format) {
    it(`writes ${c.seconds} as ${c.text}`, () => {
      expect(formatTime(c.seconds)).toBe(c.text);
      expect(parseTime(formatTime(c.seconds))).toBe(c.seconds);
    });
  }

  it("is the largest time the core accepts", () => {
    expect(MAX_SECONDS).toBe(359999);
    expect(formatTime(MAX_SECONDS)).toBe("99:59:59");
  });
});

describe("the token that marks a time in a note", () => {
  it("reads a time in brackets, and nothing that is a link or not a time", () => {
    expect(TIME_TOKEN.exec("[1:30] then")?.[1]).toBe("1:30");
    expect(TIME_TOKEN.exec("[1:02:03]")?.[1]).toBe("1:02:03");
    for (const text of ["[1:30](http://x)", "[130]", "[1:3]", "text [1:30]"])
      expect(TIME_TOKEN.exec(text), text).toBeNull();
  });
});
