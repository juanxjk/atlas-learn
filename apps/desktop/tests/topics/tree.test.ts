import { describe, expect, it } from "vitest";
import type { Topic } from "$lib/api";
import { ancestors, destinations, flatten, paths } from "$lib/topics/tree";

const topic = (id: number, name: string, children: Topic[] = []): Topic => ({
  id,
  name,
  notes: 0,
  cards: 0,
  questions: 0,
  challenges: 0,
  code: 0,
  drawings: 0,
  trashed: 0,
  due: 0,
  learned: 0,
  children,
});
const deep = topic(3, "C");
const middle = topic(2, "B", [deep]);
const tree = [topic(1, "A", [middle]), topic(4, "D")];

describe("topic tree", () => {
  it("lists full paths with parents", () => {
    expect(flatten(tree).map((e) => [e.path, e.parent])).toEqual([
      ["A", null],
      ["A > B", 1],
      ["A > B > C", 2],
      ["D", null],
    ]);
  });

  it("never offers a topic itself or its subtopics", () => {
    expect(destinations(tree, middle).map((e) => e.id)).toEqual([1, 4]);
  });

  it("keeps every name whole, even when it holds the separator", () => {
    const odd = [topic(1, "A > B", [topic(2, "C")])];
    expect(paths(odd)).toEqual([
      { id: 1, names: ["A > B"] },
      { id: 2, names: ["A > B", "C"] },
    ]);
    expect(paths(tree).map((p) => p.names.join("/"))).toEqual(["A", "A/B", "A/B/C", "D"]);
  });
});

describe("ancestors", () => {
  it("lists the topics above one, outermost first", () => {
    expect(ancestors(tree, 3)).toEqual([1, 2]);
    expect(ancestors(tree, 2)).toEqual([1]);
  });

  it("is empty at the top level or for an unknown topic", () => {
    expect(ancestors(tree, 4)).toEqual([]);
    expect(ancestors(tree, 99)).toEqual([]);
  });
});
