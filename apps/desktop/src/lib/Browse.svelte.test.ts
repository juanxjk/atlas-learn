// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Item } from "./api";
import Browse from "./Browse.svelte";
import { setLocale } from "./i18n.svelte";
import { forgetConsent } from "./videoConsent";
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
  ({ id, revision: 1, learned_at, content: { type: "note", title: `Note ${id}`, body: "[0:05]", tags: [] } }) as unknown as Item;
let stored: Item[] = [];
const api = {
  items: vi.fn(async () => stored.map((item) => ({ ...item }))),
  videoOf: vi.fn(async (_id: number) => ({ video_id: "dQw4w9WgXcQ", title: "A talk", lang: "en", source: "pasted", transcript: [] })),
  highlightNotes: vi.fn(async () => []),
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
  forgetConsent();
  forgetPositions();
  stored = [note(1), note(2)];
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("a video note in the list", () => {
  it("keeps its player when it is marked learned and moves down the list", async () => {
    const target = await open();
    press(article(target, 1), /Load player/);
    press(document.querySelector("dialog[open]")!, /Load player/);
    const frame = article(target, 1).querySelector("iframe")!;
    expect(frame).not.toBeNull();
    press(article(target, 1), /Mark as learned/);
    await settle();
    expect([...target.querySelectorAll("[data-item]")].map((a) => a.getAttribute("data-item"))).toEqual(["2", "1"]);
    expect(article(target, 1).querySelector("iframe")).toBe(frame);
  });
});
