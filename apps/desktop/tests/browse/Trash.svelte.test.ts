// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Destination, Restored, TrashEntry } from "$lib/api";
import { draftKey, drafts } from "$lib/drafts.svelte";
import Trash from "$lib/browse/Trash.svelte";

let held: TrashEntry[] = [];
const api = {
  listTrash: vi.fn(async () => held),
  restoreEntry: vi.fn(async (_entry: number, _to: Destination): Promise<Restored> => ({
    outcome: "needs_destination",
  })),
  purgeEntries: vi.fn(async (_entries: number[]) => [5]),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};

const settle = () => new Promise((resolve) => setTimeout(resolve, 10));
const mounted: ReturnType<typeof mount>[] = [];
const entry = (over: Partial<TrashEntry>): TrashEntry => ({
  id: 1,
  at: 0,
  kind: "card",
  title: "t",
  path: ["A"],
  items: 0,
  subtopics: 0,
  ...over,
});

beforeEach(() => {
  api.purgeEntries.mockClear();
  api.restoreEntry.mockClear();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function open(list: TrashEntry[]) {
  held = list;
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(Trash, { target, props: { profile: "p", topics: [], changed: () => {} } }));
  await settle();
  flushSync();
  return target;
}
const button = (target: HTMLElement, text: string) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === text)!;

describe("the Trash screen", () => {
  it("shows titles and topic names as text, never as markup", async () => {
    const hostile = '<img src=x onerror="alert(1)"> **bold**';
    const target = await open([entry({ title: hostile, path: [hostile] })]);
    expect(target.querySelector("img, strong, b, script")).toBeNull();
    expect(target.textContent).toContain(hostile);
  });

  it("says it is empty", async () => {
    const target = await open([]);
    expect(target.textContent).toContain("The Trash is empty.");
    expect(button(target, "Empty Trash")).toBeUndefined();
  });

  it("counts what emptying removes, starts on Cancel, and deletes only what was listed", async () => {
    drafts.source[draftKey("p", 5, 1, "lua", "")] = "x";
    drafts.source[draftKey("p", 50, 1, "lua", "")] = "kept";
    const target = await open([entry({ id: 1 }), entry({ id: 2, kind: "topic", items: 3, subtopics: 1 })]);
    button(target, "Empty Trash").click();
    flushSync();
    await settle();
    const dialog = target.querySelector("dialog")!;
    expect(dialog.textContent).toContain("4 items and 2 topics");
    expect((document.activeElement as HTMLElement).textContent?.trim()).toBe("Cancel");
    dialog.querySelector<HTMLElement>("[data-purge]")!.click();
    await settle();
    expect(api.purgeEntries).toHaveBeenCalledWith([1, 2]);
    expect(Object.values(drafts.source)).toEqual(["kept"]);
  });

  it("closes the question on Cancel and on Escape without deleting", async () => {
    const target = await open([entry({})]);
    for (const close of [
      () => button(target, "Cancel").click(),
      () => target.querySelector("dialog")!.dispatchEvent(new Event("cancel", { cancelable: true })),
    ]) {
      button(target, "Delete permanently").click();
      flushSync();
      close();
      flushSync();
      expect(target.querySelector("dialog")).toBeNull();
    }
    expect(api.purgeEntries).not.toHaveBeenCalled();
  });

  it("asks for a place when the old one is gone", async () => {
    const target = await open([entry({})]);
    button(target, "Restore").click();
    await settle();
    expect(target.textContent).toContain("Choose where to put");
    expect(button(target, "Restore here").disabled).toBe(true);
  });
});
