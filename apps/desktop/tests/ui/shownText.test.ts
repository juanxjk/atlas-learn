import { describe, expect, it } from "vitest";
import { MAX_SHOWN, shownText } from "$lib/ui/shownText";

describe("shown text", () => {
  it("writes out what draws nothing or turns text, and keeps emoji", () => {
    expect(shownText("a\u200Bb\u2028c\nd\u3164")).toBe("a⟨U+200B⟩b⟨U+2028⟩c⟨U+000A⟩d⟨U+3164⟩");
    expect(shownText("❤\uFE0F café")).toBe("❤\uFE0F café");
  });

  it("cuts long text without splitting a character", () => {
    const shown = shownText("😀".repeat(MAX_SHOWN + 5));
    expect(shown).toBe(`${"😀".repeat(MAX_SHOWN)}…`);
  });
});
