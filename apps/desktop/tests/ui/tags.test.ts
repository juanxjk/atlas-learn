import { describe, expect, it } from "vitest";
import { withTags } from "$lib/ui/tags";

describe("tags typed but not added", () => {
  it("adds each name once, split at commas and trimmed", () => {
    expect(withTags(["a"], " b , c,,b, a ")).toEqual(["a", "b", "c"]);
  });

  it("leaves the stored tags as they are", () => {
    const stored = ["a, b", "c", "c"];
    expect(withTags(stored, "  ")).toEqual(stored);
  });
});
