// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { collapsedKey, loadCollapsed, parseCollapsed, saveCollapsed } from "$lib/topics/treeCollapsed";

beforeEach(() => localStorage.clear());

describe("collapsed topics", () => {
  it("trusts only a list of whole numbers", () => {
    expect(parseCollapsed("[1,2,3]")).toEqual([1, 2, 3]);
    expect(parseCollapsed('[1,"x",null,2.5,4]')).toEqual([1, 4]);
    expect(parseCollapsed("{}")).toEqual([]);
    expect(parseCollapsed("not json")).toEqual([]);
    expect(parseCollapsed(null)).toEqual([]);
  });

  it("keeps each profile's folds apart and forgets an empty list", () => {
    saveCollapsed("a", [1, 2]);
    saveCollapsed("b", [3]);
    expect(loadCollapsed("a")).toEqual([1, 2]);
    expect(loadCollapsed("b")).toEqual([3]);
    saveCollapsed("a", []);
    expect(localStorage.getItem(collapsedKey("a"))).toBeNull();
  });
});
