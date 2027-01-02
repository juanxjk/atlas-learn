// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Topic } from "$lib/api";

const api = { reorderTopic: vi.fn(async () => {}), renameTopic: vi.fn(), createTopic: vi.fn() };
vi.mock("$lib/context", () => ({ useApi: () => api }));

import TopicTree from "$lib/topics/TopicTree.svelte";
import { closeTreeUi, setCollapsed, treeUi, useCollapsed } from "$lib/topics/tree-ui.svelte";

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

function show(changed = async () => {}, extra: Record<string, unknown> = {}) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(
    mount(TopicTree, {
      target,
      props: { topics: tree, selected: null, select: () => {}, changed, act: () => {}, go: () => {}, ...extra },
    }),
  );
  return target;
}
const button = (_: HTMLElement, label: string) =>
  [...document.body.querySelectorAll("button")].find(
    (b) => b.getAttribute("aria-label") === label || b.textContent?.trim() === label,
  )!;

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
    button(target, "More actions for Calculus").click();
    flushSync();
    expect((button(target, "Move down") as HTMLButtonElement).disabled).toBe(true);
    (button(target, "Move up") as HTMLButtonElement).click();
    await settle();
    expect(api.reorderTopic).toHaveBeenCalledWith(3, "up");
    expect(changed).toHaveBeenCalled();
  });

  it("cannot move the first topic up", () => {
    const target = show();
    button(target, "More actions for Algebra").click();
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
    const props = $state({
      topics: tree,
      selected: null,
      select: () => {},
      act: () => {},
      go: () => {},
      changed: async () => {
        props.topics = [{ ...tree[0], children: [...tree[0].children].reverse() }, tree[1]];
      },
    });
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
    const { pruneCollapsed } = await import("$lib/topics/tree-ui.svelte");
    setCollapsed(1, true);
    setCollapsed(50, true);
    pruneCollapsed(new Set([1, 2]));
    expect(treeUi.collapsed).toEqual([1]);
    expect(localStorage.getItem("atlas-learn.collapsed.p")).toBe("[1]");
  });
});

describe("topic right-click menu", () => {
  const menu = () => document.querySelector<HTMLElement>('[role="menu"]');
  const items = () => [...menu()!.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
  const item = (label: string) => items().find((one) => one.textContent!.trim() === label)!;
  const name = (target: HTMLElement, id: number) => target.querySelector<HTMLButtonElement>(`[data-topic="${id}"]`)!;
  function rightClick(element: Element) {
    const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 40, clientY: 60 });
    element.dispatchEvent(event);
    flushSync();
    return event;
  }
  function press(key: string, extra: KeyboardEventInit = {}) {
    document.activeElement!.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...extra }),
    );
    flushSync();
  }

  it("replaces the webview's menu and acts on the nested topic, not its parent", () => {
    const act = vi.fn();
    const target = show(undefined, { act });
    expect(rightClick(name(target, 3)).defaultPrevented).toBe(true);
    expect(menu()!.getAttribute("aria-label")).toBe("Actions for Calculus");
    expect(document.querySelectorAll('[role="menu"]')).toHaveLength(1);
    item("Delete…").click();
    flushSync();
    expect(act).toHaveBeenCalledWith("delete", tree[0].children[1]);
    expect(menu()).toBeNull();
    expect(document.activeElement).toBe(name(target, 3));
  });

  it("opens the screens of its topic", () => {
    const go = vi.fn();
    const target = show(undefined, { go });
    for (const [label, screen] of [
      ["Browse", "browse"],
      ["Drill (0)", "drill"],
      ["Exam", "exam"],
      ["Import", "import"],
    ]) {
      rightClick(name(target, 4));
      item(label).click();
      flushSync();
      expect(go).toHaveBeenLastCalledWith(screen, 4);
    }
  });

  it("renames, adds a subtopic and folds", () => {
    const target = show();
    rightClick(name(target, 4));
    item("Rename").click();
    flushSync();
    expect(treeUi.input).toEqual({ id: 4, kind: "rename" });
    rightClick(name(target, 1));
    item("Add subtopic").click();
    flushSync();
    expect(treeUi.input).toEqual({ id: 1, kind: "add" });
    rightClick(name(target, 1));
    item("Collapse").click();
    flushSync();
    expect(target.textContent).not.toContain("Algebra");
  });

  it("opens with Shift+F10 and the menu key, and Escape gives the focus back", () => {
    const target = show();
    for (const [key, extra] of [
      ["F10", { shiftKey: true }],
      ["ContextMenu", {}],
    ] as const) {
      name(target, 2).focus();
      press(key, extra);
      expect(document.activeElement).toBe(item("Browse"));
      press("Escape");
      expect(menu()).toBeNull();
      expect(document.activeElement).toBe(name(target, 2));
    }
  });

  it("moves through the entries with the arrows, skipping what is disabled", () => {
    const target = show();
    rightClick(name(target, 2));
    expect(item("Move up").disabled).toBe(true);
    press("ArrowUp");
    expect(document.activeElement).toBe(item("Delete…"));
    press("ArrowDown");
    expect(document.activeElement).toBe(item("Browse"));
    press("End");
    expect(document.activeElement).toBe(item("Delete…"));
    press("Home");
    for (let i = 0; i < 6; i++) press("ArrowDown");
    expect(document.activeElement).toBe(item("Move down"));
  });

  it("moves the topic and keeps the focus on it", async () => {
    const changed = vi.fn(async () => {});
    const target = show(changed);
    rightClick(name(target, 3));
    expect(item("Move down").disabled).toBe(true);
    item("Move up").click();
    await settle();
    expect(api.reorderTopic).toHaveBeenCalledWith(3, "up");
    expect(document.activeElement).toBe(name(target, 3));
  });

  it("closes on a press or a scroll outside it, and on Tab, but not from inside", () => {
    const target = show();
    rightClick(name(target, 4));
    item("Rename").dispatchEvent(new Event("pointerdown", { bubbles: true }));
    menu()!.dispatchEvent(new Event("scroll"));
    flushSync();
    expect(menu()).not.toBeNull();
    for (const leave of [
      () => document.body.dispatchEvent(new Event("pointerdown", { bubbles: true })),
      () => target.querySelector("ul")!.dispatchEvent(new Event("scroll")),
      () => window.dispatchEvent(new Event("resize")),
      () => press("Tab"),
    ]) {
      rightClick(name(target, 4));
      expect(menu()).not.toBeNull();
      leave();
      flushSync();
      expect(menu()).toBeNull();
    }
  });

  it("floats in the body and adds nothing to the list that scrolls", () => {
    const target = show();
    const before = target.querySelector("ul")!.querySelectorAll("button").length;
    for (const open of [
      () => rightClick(name(target, 2)),
      () => (button(target, "More actions for Calculus").click(), flushSync()),
    ]) {
      open();
      expect(menu()!.parentElement).toBe(document.body);
      expect(menu()!.classList).toContain("fixed");
      expect(target.querySelector("ul")!.querySelectorAll("button")).toHaveLength(before);
      press("Escape");
      expect(menu()).toBeNull();
    }
    expect(document.activeElement).toBe(button(target, "More actions for Calculus"));
  });

  it("is closed by the button that opened it", () => {
    const target = show();
    const more = button(target, "More actions for Art");
    more.click();
    flushSync();
    expect(more.getAttribute("aria-expanded")).toBe("true");
    more.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    more.click();
    flushSync();
    expect(menu()).toBeNull();
  });
});

describe("a rename that finishes late", () => {
  it("does not close the name box opened meanwhile", async () => {
    let finish!: () => void;
    api.renameTopic.mockImplementationOnce(() => new Promise<void>((r) => (finish = r)));
    const target = show();
    treeUi.input = { id: 1, kind: "rename" };
    flushSync();
    target.querySelector<HTMLFormElement>("form")!.dispatchEvent(new Event("submit", { cancelable: true }));
    flushSync();
    expect(target.querySelector<HTMLInputElement>("form input")!.readOnly).toBe(true);
    closeTreeUi();
    treeUi.input = { id: 4, kind: "rename" };
    flushSync();
    finish();
    await settle();
    expect(treeUi.input).toEqual({ id: 4, kind: "rename" });
  });
});
