// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Topic } from "./api";

const api = { reorderTopic: vi.fn(async () => {}), renameTopic: vi.fn(), createTopic: vi.fn() };
vi.mock("./context", () => ({ useApi: () => api }));

import TopicTree from "./TopicTree.svelte";
import { closeTreeUi, setCollapsed, treeUi, useCollapsed } from "./tree-ui.svelte";

const topic = (id: number, name: string, children: Topic[] = []): Topic => ({
  id, name, notes: 0, cards: 0, questions: 0, challenges: 0, code: 0, drawings: 0, trashed: 0, due: 0, learned: 0, children,
});
const tree = [topic(1, "Math", [topic(2, "Algebra"), topic(3, "Calculus")]), topic(4, "Art")];
const mounted: ReturnType<typeof mount>[] = [];
const settle = () => new Promise((resolve) => setTimeout(resolve, 10));

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  useCollapsed("p");
  closeTreeUi();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

function show(changed = async () => {}) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(TopicTree, { target, props: { topics: tree, selected: null, select: () => {}, changed, act: () => {} } }));
  return target;
}
const button = (target: HTMLElement, label: string) =>
  [...target.querySelectorAll("button")].find((b) => b.getAttribute("aria-label") === label || b.textContent?.trim() === label)!;

describe("topic tree folding", () => {
  it("hides the subtopics of a collapsed topic and shows them again", () => {
    const target = show();
    expect(target.textContent).toContain("Algebra");
    button(target, "Collapse Math").click();
    flushSync();
    expect(target.textContent).not.toContain("Algebra");
    expect(button(target, "Expand Math").getAttribute("aria-expanded")).toBe("false");
    button(target, "Expand Math").click();
    flushSync();
    expect(target.textContent).toContain("Algebra");
  });

  it("offers a fold only on topics that have subtopics", () => {
    const target = show();
    expect(target.querySelector('[aria-label="Collapse Art"]')).toBeNull();
  });

  it("remembers the folds for the profile", () => {
    setCollapsed(1, true);
    expect(localStorage.getItem("atlas-learn.collapsed.p")).toBe("[1]");
    treeUi.collapsed = [];
    useCollapsed("p");
    expect(treeUi.collapsed).toEqual([1]);
  });
});

describe("topic tree order", () => {
  it("asks to move a topic up or down, and not past either end", async () => {
    const changed = vi.fn(async () => {});
    const target = show(changed);
    treeUi.menu = 3;
    flushSync();
    expect((button(target, "Move down") as HTMLButtonElement).disabled).toBe(true);
    (button(target, "Move up") as HTMLButtonElement).click();
    await settle();
    expect(api.reorderTopic).toHaveBeenCalledWith(3, "up");
    expect(changed).toHaveBeenCalled();
  });

  it("cannot move the first topic up", () => {
    const target = show();
    treeUi.menu = 2;
    flushSync();
    expect((button(target, "Move up") as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("topic tree arrows", () => {
  it("names the topic in each arrow and marks the ends as disabled", () => {
    const target = show();
    const off = (label: string) => button(target, label).getAttribute("aria-disabled");
    expect(off("Move Algebra up")).toBe("true");
    expect(off("Move Algebra down")).toBe("false");
    expect(off("Move Calculus down")).toBe("true");
    button(target, "Move Algebra up").click();
    expect(api.reorderTopic).not.toHaveBeenCalled();
  });

  it("moves the topic and keeps the focus on its arrow, also at the end of the list", async () => {
    const props = $state({ topics: tree, selected: null, select: () => {}, act: () => {}, changed: async () => {
      props.topics = [{ ...tree[0], children: [...tree[0].children].reverse() }, tree[1]];
    } });
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(TopicTree, { target, props }));
    const down = button(target, "Move Algebra down") as HTMLButtonElement;
    down.focus();
    down.click();
    await settle();
    expect(api.reorderTopic).toHaveBeenCalledWith(2, "down");
    expect(document.activeElement).toBe(button(target, "Move Algebra down"));
    expect(document.activeElement?.getAttribute("aria-disabled")).toBe("true");
    expect(treeUi.moving).toBeNull();
  });
});

describe("forgotten folds", () => {
  it("drops folds of topics that are gone", async () => {
    const { pruneCollapsed } = await import("./tree-ui.svelte");
    setCollapsed(1, true);
    setCollapsed(50, true);
    pruneCollapsed(new Set([1, 2]));
    expect(treeUi.collapsed).toEqual([1]);
    expect(localStorage.getItem("atlas-learn.collapsed.p")).toBe("[1]");
  });
});
