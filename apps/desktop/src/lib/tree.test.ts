import { describe, expect, it } from "vitest";
import type { Topic } from "./api";
import { destinations, flatten } from "./tree";

const topic = (id: number, name: string, children: Topic[] = []): Topic => ({
  id, name, notes: 0, cards: 0, questions: 0, challenges: 0, code: 0, due: 0, learned: 0, children,
});
const deep = topic(3, "C");
const middle = topic(2, "B", [deep]);
const tree = [topic(1, "A", [middle]), topic(4, "D")];

describe("topic tree", () => {
  it("lists full paths with parents", () => {
    expect(flatten(tree).map((e) => [e.path, e.parent])).toEqual([
      ["A", null], ["A > B", 1], ["A > B > C", 2], ["D", null],
    ]);
  });

  it("never offers a topic itself or its subtopics", () => {
    expect(destinations(tree, middle).map((e) => e.id)).toEqual([1, 4]);
  });
});
