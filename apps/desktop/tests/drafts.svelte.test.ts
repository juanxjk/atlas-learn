import { beforeEach, describe, expect, it } from "vitest";
import { draftKey, drafts, dropItemDrafts, earlierDraft, markEdited, useEarlier } from "$lib/drafts.svelte";

beforeEach(() => {
  drafts.source = {};
  drafts.starter = {};
  drafts.accepted = {};
  drafts.foreign = {};
  drafts.edited = {};
  drafts.origin = {};
});

function type(key: string, text: string, starter: string) {
  drafts.source[key] = text;
  drafts.starter[key] = starter;
  markEdited(key);
}

describe("challenge drafts", () => {
  // Found in review: these two share a 53-bit hash, so a key built from one carried the tick over to the other.
  it("keeps starters that collide under a short hash apart", () => {
    const harmless = "function sum(n)\n  -- write your solution here 8ce780a\nend\n";
    const other = "function sum(n)\n  while true do end -- 8231e97\nend\n";
    expect(draftKey("p", 1, 2, "lua", harmless)).not.toBe(draftKey("p", 1, 2, "lua", other));
  });

  it("drops what was kept for a removed challenge and nothing else", () => {
    const gone = draftKey("p", 5, 1, "lua", "a:b");
    const kept = [
      draftKey("p", 50, 1, "lua", "a"),
      draftKey("q", 5, 1, "lua", "a"),
      "code:p:5:1:hash",
      JSON.stringify(["note", "p", 5, "lua", "x"]),
    ];
    for (const key of [gone, ...kept]) drafts.accepted[key] = true;
    drafts.source[gone] = "typed";
    dropItemDrafts("p", [5]);
    expect(Object.keys(drafts.accepted)).toEqual(kept);
    expect(drafts.source).toEqual({});
  });

  it("never files a solution under another language when taking code of a language that is gone", () => {
    const lua = draftKey("p", 5, 1, "lua", "old");
    const js = draftKey("p", 5, 2, "javascript", "new");
    type(lua, "lua code", "old");
    type(js, "js code", "new");
    useEarlier(lua, js, "new");
    expect(drafts.source[js]).toBe("lua code");
    // The JavaScript text is offered as JavaScript, and nothing of it is left in a Lua slot.
    const back = earlierDraft("p", 5, js, "javascript", ["javascript"])!;
    expect(back.language).toBe("javascript");
    expect(drafts.source[back.key]).toBe("js code");
    expect(Object.entries(drafts.source).filter(([k]) => JSON.parse(k)[4] === "lua")).toEqual([]);
    // Taking it back returns the untouched Lua text to Lua.
    useEarlier(back.key, js, "new");
    expect(drafts.source[js]).toBe("js code");
    const again = earlierDraft("p", 5, js, "javascript", ["javascript"])!;
    expect(again.language).toBe("lua");
    expect(drafts.source[again.key]).toBe("lua code");
  });

  it("counts carried code as the new language once it is typed in", () => {
    const lua = draftKey("p", 5, 1, "lua", "old");
    const js = draftKey("p", 5, 2, "javascript", "new");
    type(lua, "lua code", "old");
    useEarlier(lua, js, "new");
    type(js, "ported", "new");
    const next = draftKey("p", 5, 3, "javascript", "third");
    expect(earlierDraft("p", 5, next, "javascript", ["javascript"])).toEqual({ key: js, language: "javascript" });
  });

  it("does not overwrite another solution when both languages share a starter", () => {
    const lua = draftKey("p", 5, 1, "lua", "");
    const oldJs = draftKey("p", 5, 1, "javascript", "");
    const js = draftKey("p", 5, 2, "javascript", "new");
    type(oldJs, "old js", "");
    type(lua, "lua code", "");
    type(js, "js code", "new");
    useEarlier(lua, js, "new");
    expect(Object.values(drafts.source).sort()).toEqual(["js code", "lua code", "old js"]);
  });

  it("offers code carried into another language where its own language is", () => {
    const lua = draftKey("p", 5, 1, "lua", "old");
    const js = draftKey("p", 5, 2, "javascript", "new");
    type(lua, "lua code", "old");
    useEarlier(lua, js, "new");
    const both = draftKey("p", 5, 3, "lua", "third");
    expect(earlierDraft("p", 5, both, "lua", ["lua", "javascript"])).toEqual({ key: js, language: "lua" });
    expect(
      earlierDraft("p", 5, draftKey("p", 5, 3, "javascript", "third"), "javascript", ["lua", "javascript"]),
    ).toBeNull();
  });
});
