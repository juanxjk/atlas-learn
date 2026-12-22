// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Item } from "./api";
import Browse from "./Browse.svelte";
import { setLocale } from "./i18n.svelte";
import { forgetPositions } from "./videoPosition";

HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.hasAttribute("open")) return;
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

const note = (id: number, learned_at: number | null = null) =>
  ({ id, revision: 1, learned_at, content: { type: "note", title: `Note ${id}`, body: "https://youtu.be/dQw4w9WgXcQ\n\n[0:05]", tags: [] } }) as unknown as Item;
let stored: Item[] = [];
const api = {
  items: vi.fn(async () => stored.map((item) => ({ ...item }))),
  highlightNotes: vi.fn(async () => []),
  drawing: vi.fn(async () => ({ scene: "{}" })),
  setLearned: vi.fn(async (ids: number[], learned: boolean) => {
    stored = stored.map((item) => (ids.includes(item.id) ? { ...item, learned_at: learned ? 1 : null } : item));
  }),
};
vi.mock("./context", () => ({ useApi: () => api }));

const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve, 10));
  flushSync();
};
const mounted: ReturnType<typeof mount>[] = [];

async function open() {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(Browse, { target, props: { topic: 1, done: () => {}, openChallenge: () => {} } }));
  await settle();
  return target;
}
const article = (target: HTMLElement, id: number) => target.querySelector<HTMLElement>(`[data-item="${id}"]`)!;
const press = (root: ParentNode, name: RegExp) => {
  [...root.querySelectorAll("button")].find((b) => name.test(b.textContent || b.getAttribute("aria-label") || ""))!.click();
  flushSync();
};

beforeEach(() => {
  setLocale("en");
  forgetPositions();
  stored = [note(1), note(2)];
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("a note with a video in the list", () => {
  it("keeps its player when it is marked learned and moves down the list", async () => {
    const target = await open();
    press(article(target, 1), /Load player/);
    const frame = article(target, 1).querySelector("iframe")!;
    expect(frame).not.toBeNull();
    press(article(target, 1), /Mark as learned/);
    await settle();
    expect([...target.querySelectorAll("[data-item]")].map((a) => a.getAttribute("data-item"))).toEqual(["2", "1"]);
    expect(article(target, 1).querySelector("iframe")).toBe(frame);
  });
});

describe("the header of an item", () => {
  it("shows an icon hidden from screen readers beside the name of each type", async () => {
    const item = (id: number, content: object) => ({ id, revision: 1, learned_at: null, content }) as unknown as Item;
    stored = [
      item(1, { type: "note", title: "N", body: "text", tags: [] }),
      item(2, { type: "card", front: "f", back: "b", tags: [] }),
      item(3, { type: "multiple_choice", prompt: "p", options: [], tags: [] }),
      item(4, { type: "challenge", title: "C", prompt: "p", difficulty: "easy" }),
      item(5, { type: "drawing", title: "D" }),
      item(6, { type: "code", title: "S", description: "", files: [] }),
    ];
    const target = await open();
    const names = ["Note", "Card", "Question", "Challenge (Easy)", "Drawing", "Code"];
    names.forEach((name, i) => {
      const header = article(target, i + 1).querySelector(".item-type")!;
      expect(header.textContent?.trim()).toBe(name);
      expect(header.querySelector('[aria-hidden="true"] svg')).not.toBeNull();
    });
  });
});

describe("the copy button of a note", () => {
  const writeText = vi.fn(async (_text: string) => {});
  const noteWith = (id: number, body: string) =>
    ({ id, revision: 1, learned_at: null, content: { type: "note", title: `Note ${id}`, body, tags: [] } }) as unknown as Item;
  const button = (target: HTMLElement, id: number) => article(target, id).querySelector<HTMLButtonElement>('button[aria-label="Copy as Markdown"]')!;
  const said = (target: HTMLElement, id: number) =>
    [...article(target, id).querySelectorAll('[role="status"]')].map((e) => e.textContent?.trim()).join("");

  beforeEach(() => {
    writeText.mockReset();
    writeText.mockImplementation(async () => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    stored = [noteWith(1, "Plain **text**"), noteWith(2, "A ==cup=={blue id=abcd1234} and ==tea=={id=efgh5678}")];
  });

  it("copies a note without highlights as it is, and says so beside that note only", async () => {
    const target = await open();
    expect(button(target, 1).title).toBe("Copy as Markdown");
    button(target, 1).click();
    await settle();
    expect(writeText).toHaveBeenCalledWith("Plain **text**");
    expect(said(target, 1)).toBe("Copied");
    expect(said(target, 2)).not.toContain("Copied");
  });

  it("keeps highlights and colors and leaves the ids out", async () => {
    const target = await open();
    button(target, 2).click();
    await settle();
    expect(writeText).toHaveBeenCalledWith("A ==cup=={blue} and ==tea==");
  });

  it("says when the text could not be copied", async () => {
    writeText.mockRejectedValue(new Error("denied"));
    const target = await open();
    button(target, 1).click();
    await settle();
    expect(article(target, 1).querySelector('[role="alert"]')?.textContent).toBe("Could not copy.");
    expect(said(target, 1)).not.toContain("Copied");
  });

  it("is only on notes", async () => {
    stored = [{ id: 3, revision: 1, learned_at: null, content: { type: "card", front: "f", back: "b", tags: [] } } as unknown as Item];
    const target = await open();
    expect(target.querySelector('button[aria-label="Copy as Markdown"]')).toBeNull();
  });
});
