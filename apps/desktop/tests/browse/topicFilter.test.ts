import { describe, expect, it } from "vitest";
import type { Item } from "$lib/api";
import { topicFilter, type ItemType } from "$lib/browse/topicFilter";

const item = (id: number, content: object) => ({ id, revision: 1, learned_at: null, content }) as unknown as Item;
const items = [
  item(1, { type: "note", title: "Verbs", body: "The ==quick fox=={blue id=abcd1234} runs.", tags: ["grammar"] }),
  item(2, { type: "card", front: "Capital of Brazil", back: "Brasília", tags: [] }),
  item(3, {
    type: "multiple_choice",
    prompt: "2 + 2?",
    options: [{ text: "four", correct: true, explanation: "addition" }],
    tags: ["math"],
  }),
  item(4, { type: "code", title: "Sorter", description: "bubble sort", files: ["main.lua"] }),
  item(5, { type: "drawing", title: "Water cycle" }),
  item(6, { type: "challenge", title: "Two sum", prompt: "Add a pair", difficulty: "easy" }),
];
const ids = (query: string, type: ItemType | "all" = "all") => topicFilter(items)(query, type).map((i) => i.id);

describe("the filter of a topic", () => {
  it("keeps everything, in order, without a query or a type", () => {
    expect(ids("  ")).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it("finds each type by its texts", () => {
    const cases: [string, number[]][] = [
      ["verbs", [1]],
      ["grammar", [1]],
      ["brasilia", [2]],
      ["ADDITION", [3]],
      ["math four", [3]],
      ["main.lua", [4]],
      ["cycle", [5]],
      ["pair", [6]],
      ["nothing here", []],
    ];
    for (const [query, wanted] of cases) expect(ids(query), query).toEqual(wanted);
  });

  it("reads a highlighted phrase as plain text, without its markup", () => {
    expect(ids("quick fox runs")).toEqual([1]);
    expect(ids("abcd1234")).toEqual([]);
    expect(ids("blue")).toEqual([]);
  });

  it("narrows by type, alone or with words", () => {
    expect(ids("", "card")).toEqual([2]);
    expect(ids("sum", "challenge")).toEqual([6]);
    expect(ids("sum", "note")).toEqual([]);
  });
});
