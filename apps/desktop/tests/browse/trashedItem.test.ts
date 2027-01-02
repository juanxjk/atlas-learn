import { describe, expect, it } from "vitest";
import { deletedAt, itemName } from "$lib/browse/trashedItem";

describe("deleting an item from the list", () => {
  it("names each kind by its first line, with hidden characters written out", () => {
    expect(itemName({ type: "card", front: "What is it?\nmore", back: "", tags: [] })).toBe("What is it?");
    expect(itemName({ type: "note", title: "a\u202Eb", body: "", tags: [] })).toBe("a⟨U+202E⟩b");
    expect(itemName({ type: "multiple_choice", prompt: "x".repeat(70), options: [], tags: [] })).toBe(
      `${"x".repeat(60)}…`,
    );
  });

  it("keeps the placeholder where the card was, or after the last one", () => {
    expect(deletedAt(1, 3)).toBe(1);
    expect(deletedAt(3, 3)).toBe(-1);
    expect(deletedAt(0, 0)).toBe(-1);
  });
});
