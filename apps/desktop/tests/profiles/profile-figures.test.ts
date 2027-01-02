import { describe, expect, it } from "vitest";
import { counts, lastStudied } from "$lib/profiles/profile-figures";

describe("profile figures", () => {
  it("lists each count under its own label", () => {
    const shown = counts({
      topics: 1,
      notes: 2,
      cards: 3,
      questions: 4,
      challenges: 0,
      code: 0,
      drawings: 0,
      last_studied: null,
    });
    expect(shown.map((c) => `${c.label} ${c.value}`)).toEqual(["Topics 1", "Notes 2", "Cards 3", "Questions 4"]);
  });

  it("reads the time as seconds and says when there is none", () => {
    // Noon, so the day is the same in any time zone.
    expect(lastStudied(Date.UTC(2026, 11, 6, 12) / 1000)).toBe("Last studied Dec 6, 2026");
    expect(lastStudied(null)).toBe("Not studied yet");
  });
});
