// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Topic } from "$lib/api";
import TopicDialog from "$lib/topics/TopicDialog.svelte";

const api = {
  trashTopic: vi.fn(async (_id: number) => 9),
  deleteTopic: vi.fn(async (_id: number, _destination: number | null) => ({ items_moved: 0, renamed_keys: [] })),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const mounted: ReturnType<typeof mount>[] = [];
beforeEach(() => {
  api.trashTopic.mockClear();
  api.deleteTopic.mockClear();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

const topic = (over: Partial<Topic>): Topic => ({
  id: 1,
  name: "Bio",
  notes: 0,
  cards: 0,
  questions: 0,
  challenges: 0,
  code: 0,
  drawings: 0,
  trashed: 0,
  due: 0,
  learned: 0,
  children: [],
  ...over,
});

function open(shown: Topic) {
  const done = vi.fn();
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(
    mount(TopicDialog, {
      target,
      props: { mode: "delete", topic: shown, topics: [shown, topic({ id: 2, name: "Other" })], close: () => {}, done },
    }),
  );
  flushSync();
  const submit = async () => {
    target.querySelector("form")!.dispatchEvent(new Event("submit", { cancelable: true }));
    await settle();
  };
  return { target, done, submit };
}

describe("deleting a topic", () => {
  it("moves a topic with only drawings to the Trash, and offers to move the content instead", async () => {
    const { target, done, submit } = open(topic({ drawings: 2 }));
    expect(target.textContent).toContain("2 items");
    expect(target.textContent).not.toContain("cannot be undone");
    expect(target.querySelector("select")).toBeNull();
    await submit();
    expect(api.trashTopic).toHaveBeenCalledWith(1);
    expect(done).toHaveBeenCalledWith(
      null,
      expect.stringContaining("Bio"),
      9,
      expect.objectContaining({ mode: "delete", left: false }),
    );
  });

  it("says the other choice cannot be undone", () => {
    const { target } = open(topic({ cards: 1 }));
    const move = target.querySelector<HTMLInputElement>('input[value="move"]')!;
    move.click();
    flushSync();
    const select = target.querySelector("select")!;
    select.selectedIndex = [...select.options].findIndex((o) => o.textContent === "Other");
    select.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
    expect(target.textContent).toContain("cannot be undone");
  });

  it("removes a truly empty topic as before, and not one whose content is in the Trash", async () => {
    const empty = open(topic({}));
    await empty.submit();
    expect(api.deleteTopic).toHaveBeenCalledWith(1, null);
    const used = open(topic({ trashed: 3 }));
    await used.submit();
    expect(api.trashTopic).toHaveBeenCalledWith(1);
  });
});

describe("a dialog dismissed before its work ends", () => {
  it("says what it did, so that nothing else is taken for it", async () => {
    const { done, submit } = open(topic({ drawings: 2 }));
    void submit();
    unmount(mounted.pop()!);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(done).toHaveBeenCalledWith(
      null,
      expect.any(String),
      9,
      expect.objectContaining({ mode: "delete", left: true }),
    );
  });
});
