// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { unsaved } from "$lib/unsaved.svelte";

const api = { createItem: vi.fn(async () => 1), updateItem: vi.fn() };
vi.mock("$lib/context", () => ({ useApi: () => api }));

import { blankItem } from "$lib/browse/itemDraft";
import ItemEditor from "$lib/browse/ItemEditor.svelte";

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
let app: ReturnType<typeof mount> | undefined;
let target: HTMLElement;
const close = vi.fn();

beforeEach(() => vi.clearAllMocks());
afterEach(() => {
  if (app) unmount(app);
  document.body.innerHTML = "";
  Object.assign(unsaved, { dirty: false, pending: null });
});

function open(type: "card" | "multiple_choice") {
  target = document.body.appendChild(document.createElement("div"));
  app = mount(ItemEditor, { target, props: { item: { topic: 4, content: blankItem(type) }, close } });
  flushSync();
}
const button = (name: string) => [...target.querySelectorAll("button")].find((b) => b.textContent!.trim() === name)!;
function type(index: number, text: string) {
  const box = target.querySelectorAll("textarea")[index]!;
  box.value = text;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
}

const tagBox = () => target.querySelector<HTMLInputElement>("[role=group] input")!;
function typeTag(text: string) {
  tagBox().value = text;
  tagBox().dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
}
function press(key: string) {
  tagBox().dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  flushSync();
}
const chips = () => [...target.querySelectorAll("[role=group] > span")].map((c) => c.firstChild!.textContent!.trim());

describe("tags of a card or question", () => {
  const stored = { type: "card" as const, front: "f", back: "b", tags: ["a, b", "c", "c"] };
  function edit() {
    target = document.body.appendChild(document.createElement("div"));
    app = mount(ItemEditor, { target, props: { item: { id: 7, revision: 2, content: stored }, close } });
    flushSync();
  }

  it("adds with Enter and saves them on a new item", async () => {
    open("multiple_choice");
    typeTag(" x ");
    press("Enter");
    expect(chips()).toEqual(["x"]);
    button("Save").click();
    await settle();
    expect(api.createItem.mock.calls[0]).toMatchObject([4, { tags: ["x"] }]);
  });

  it("saves a half-typed tag when the field never lost focus", async () => {
    open("multiple_choice");
    typeTag("typed");
    button("Save").click();
    await settle();
    expect(api.createItem.mock.calls[0]).toMatchObject([4, { tags: ["typed"] }]);
  });

  it("keeps a half-typed tag, still unsaved, when the save is refused", async () => {
    api.createItem.mockRejectedValueOnce({ message: "no", details: [] });
    open("card");
    typeTag("typed");
    button("Save").click();
    await settle();
    expect(chips()).toEqual(["typed"]);
    expect(unsaved.dirty).toBe(true);
  });

  it("shows stored tags, repeated or with a comma, and saves a removal", async () => {
    edit();
    expect(chips()).toEqual(["a, b", "c", "c"]);
    expect(unsaved.dirty).toBe(false);
    target.querySelector<HTMLButtonElement>('button[aria-label="Remove tag c"]')!.click();
    flushSync();
    expect(unsaved.dirty).toBe(true);
    button("Save").click();
    await settle();
    expect(api.updateItem.mock.calls[0]).toEqual([7, 2, { ...stored, tags: ["a, b"] }]);
  });

  it("counts a half-typed tag as unsaved, but not an empty field", () => {
    open("card");
    tagBox().focus();
    tagBox().blur();
    flushSync();
    expect(unsaved.dirty).toBe(false);
    typeTag("half");
    expect(unsaved.dirty).toBe(true);
  });

  it("changes no tag while saving", async () => {
    api.updateItem.mockImplementationOnce(() => new Promise(() => {}));
    edit();
    button("Save").click();
    flushSync();
    press("Backspace");
    typeTag("late");
    press("Enter");
    expect(chips()).toEqual(["a, b", "c", "c"]);
    expect([...target.querySelectorAll<HTMLButtonElement>("[role=group] button")].every((b) => b.disabled)).toBe(true);
  });
});

describe("a new card or question", () => {
  it("creates a card once, however often Save is pressed", async () => {
    open("card");
    expect(target.textContent).toContain("New card");
    expect(target.textContent).not.toContain("progress is kept");
    type(0, "front");
    type(1, "back");
    button("Save").click();
    button("Save").click();
    await settle();
    expect(api.createItem.mock.calls).toEqual([[4, { type: "card", tags: [], front: "front", back: "back" }]]);
    expect(api.updateItem).not.toHaveBeenCalled();
    expect(close).toHaveBeenCalledWith(true);
  });

  it("opens a question with two empty options, none marked correct", () => {
    open("multiple_choice");
    expect(target.textContent).toContain("New question");
    const radios = [...target.querySelectorAll<HTMLInputElement>("input[type=radio]")];
    expect(radios.map((r) => r.checked)).toEqual([false, false]);
    expect(unsaved.dirty).toBe(false);
  });

  it("keeps the text and says why when the save is refused", async () => {
    api.createItem.mockRejectedValueOnce({ message: "invalid content", details: ["back: must not be empty"] });
    open("card");
    type(0, "front");
    button("Save").click();
    await settle();
    flushSync();
    expect(target.textContent).toContain("back: must not be empty");
    expect(target.querySelector("textarea")!.value).toBe("front");
    expect(close).not.toHaveBeenCalled();
    expect(unsaved.dirty).toBe(true);
  });

  it("closes nothing when the save finishes after the editor was left", async () => {
    let finish!: (id: number) => void;
    api.createItem.mockImplementationOnce(() => new Promise<number>((resolve) => (finish = resolve)));
    open("card");
    type(0, "front");
    button("Save").click();
    flushSync();
    expect(button("Cancel").disabled).toBe(true);
    expect(
      [...target.querySelectorAll<HTMLTextAreaElement>("textarea, input[type=text]")].every((f) => f.readOnly),
    ).toBe(true);
    unmount(app!);
    app = undefined;
    unsaved.dirty = true;
    finish(1);
    await settle();
    expect(close).not.toHaveBeenCalled();
    expect(unsaved.dirty).toBe(true);
  });

  it("closes at once when untouched and asks when typed in", () => {
    open("card");
    button("Cancel").click();
    expect(close).toHaveBeenCalledWith(false);
    close.mockClear();
    type(0, "text");
    button("Cancel").click();
    expect(close).not.toHaveBeenCalled();
    expect(unsaved.pending).not.toBeNull();
  });
});
