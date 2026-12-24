import { beforeEach, describe, expect, it } from "vitest";
import { draftKey, drafts, dropItemDrafts } from "./drafts.svelte";

beforeEach(() => {
  drafts.source = {};
  drafts.starter = {};
  drafts.accepted = {};
});

describe("challenge drafts", () => {
  // Found in review: these two share a 53-bit hash, so a key built from one carried the tick over to the other.
  it("keeps starters that collide under a short hash apart", () => {
    const harmless = "function sum(n)\n  -- write your solution here 8ce780a\nend\n";
    const other = "function sum(n)\n  while true do end -- 8231e97\nend\n";
    expect(draftKey("p", 1, 2, "lua", harmless)).not.toBe(draftKey("p", 1, 2, "lua", other));
  });

  it("drops what was kept for a removed challenge and nothing else", () => {
    const gone = draftKey("p", 5, 1, "lua", "a:b");
    const kept = [draftKey("p", 50, 1, "lua", "a"), draftKey("q", 5, 1, "lua", "a"), "code:p:5:1:hash", JSON.stringify(["note", "p", 5, "lua", "x"])];
    for (const key of [gone, ...kept]) drafts.accepted[key] = true;
    drafts.source[gone] = "typed";
    dropItemDrafts("p", [5]);
    expect(Object.keys(drafts.accepted)).toEqual(kept);
    expect(drafts.source).toEqual({});
  });
});
