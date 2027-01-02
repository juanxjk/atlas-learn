// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { outside } from "$lib/outside.svelte";
import Words from "$lib/highlights/Words.svelte";

let at = 0;
const word = (item_id: number, id: string, text: string, status: "" | "study" | "known", note = "") => ({
  item_id,
  topic_id: 2,
  title: `Note ${item_id}`,
  index: at++,
  id,
  text,
  source: text,
  cut: [...text].length >= 200,
  note,
  status,
  card: false,
});
const api = {
  createHighlightCards: vi.fn(async (_item: number, cards: unknown[]) => ({ added: cards.length, skipped: 0 })),
  highlightWords: vi.fn(async (_topic: number | null, after: { item_id: number; skip: number } | null) =>
    after
      ? { words: [word(9, "zzzz", "later", "known")], next: null }
      : {
          words: [
            word(1, "aaaa", "tea", "study", "chá"),
            word(1, "bbbb", "cup", "known"),
            word(3, "cccc", "milk", "", "leite"),
            word(3, "", "plain", ""),
          ],
          next: { item_id: 9, skip: 0 },
        },
  ),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function open() {
  const openTopic = vi.fn();
  const openNote = vi.fn();
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(Words, { target, props: { topicPath: () => "Languages > English", openTopic, openNote } }));
  await settle();
  flushSync();
  return { target, openTopic, openNote };
}
const texts = (target: HTMLElement) => [...target.querySelectorAll("li strong")].map((s) => s.textContent);

describe("the Words screen", () => {
  it("lists the words of every note once, filters them here, and loads more on request", async () => {
    api.highlightWords.mockClear();
    const { target, openTopic, openNote } = await open();
    expect(api.highlightWords).toHaveBeenCalledTimes(1);
    expect(texts(target)).toEqual(["tea", "cup", "milk", "plain"]);
    const tab = (name: string) =>
      [...target.querySelectorAll<HTMLElement>("[role=tab]")].find((b) => b.textContent?.startsWith(name))!;
    // Without a tab or a filter, more pages come on request.
    expect(target.textContent).toContain("Show more");
    // A tab or a filter searches every page: the rest is read for it.
    tab("To learn").click();
    flushSync();
    await settle();
    flushSync();
    expect(api.highlightWords).toHaveBeenCalledTimes(2);
    expect(api.highlightWords).toHaveBeenLastCalledWith(null, { item_id: 9, skip: 0 });
    expect(texts(target)).toEqual(["tea"]);
    tab("All").click();
    flushSync();
    const filter = target.querySelector<HTMLInputElement>("input[type=search]")!;
    filter.value = "leite";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(texts(target)).toEqual(["milk"]);
    // Everything is loaded now, so filtering again asks the core for nothing more.
    expect(api.highlightWords).toHaveBeenCalledTimes(2);
    filter.value = "";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(texts(target)).toEqual(["tea", "cup", "milk", "plain", "later"]);
    expect(target.textContent).not.toContain("Show more");
    // The topic link opens the topic.
    const link = target.querySelector<HTMLElement>('li button[title^="Open the topic"]')!;
    expect(link.textContent).toBe("Languages > English");
    expect(link.title).toBe("Open the topic Languages > English");
    expect(target.textContent).toContain("Highlights shown: 5");
    link.click();
    expect(openTopic).toHaveBeenCalledWith(2);
    // The note's title opens the note itself, in its topic.
    const note = target.querySelector<HTMLElement>('li button[title^="Open the note"]')!;
    expect(note.textContent).toBe("Note 1");
    note.click();
    expect(openNote).toHaveBeenCalledWith(2, 1);
  });

  it("lists a word once when a page gives it again", async () => {
    const tea = word(1, "aaaa", "tea", "study");
    api.highlightWords
      .mockImplementationOnce(async () => ({ words: [tea, tea], next: { item_id: 1, skip: 1 } }))
      .mockImplementationOnce(async () => ({ words: [tea, word(2, "bbbb", "cup", "known")], next: null }));
    const { target } = await open();
    expect(texts(target)).toEqual(["tea"]);
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Show more")) as HTMLElement).click();
    await settle();
    flushSync();
    expect(texts(target)).toEqual(["tea", "cup"]);
  });

  it("shows each status as a tab with its count, moved through with the arrow keys", async () => {
    const { target } = await open();
    const tabs = () => [...target.querySelectorAll<HTMLElement>("[role=tablist] [role=tab]")];
    expect(tabs().map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      "All 4",
      "To learn 1",
      "Known 1",
      "No status 2",
    ]);
    expect(tabs().map((b) => [b.getAttribute("aria-selected"), b.tabIndex])).toEqual([
      ["true", 0],
      ["false", -1],
      ["false", -1],
      ["false", -1],
    ]);
    expect(target.querySelector("[role=tabpanel]")!.getAttribute("aria-labelledby")).toBe(tabs()[0].id);
    tabs()[0].focus();
    target
      .querySelector("[role=tablist]")!
      .dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }));
    flushSync();
    expect(tabs()[3].getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(tabs()[3]);
    expect(texts(target)).toEqual(["milk", "plain"]);
    target
      .querySelector("[role=tablist]")!
      .dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
    flushSync();
    expect(texts(target)).toEqual(["tea", "cup", "milk", "plain"]);
    expect(target.querySelector("select")).toBeNull();
  });

  it("says when the filter matches nothing, and that more may match after Show more", async () => {
    const { target } = await open();
    const filter = target.querySelector<HTMLInputElement>("input[type=search]")!;
    filter.value = "nothing like this";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(target.textContent).toContain("No highlights match among those loaded so far.");
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Show more")) as HTMLElement).click();
    await settle();
    flushSync();
    expect(target.textContent).toContain("No highlights match.");
    expect(target.textContent).not.toContain("loaded so far");
  });

  it("says how to start when there are none", async () => {
    api.highlightWords.mockImplementationOnce(async () => ({ words: [], next: null }));
    const { target } = await open();
    expect(target.textContent).toContain("No highlights yet.");
  });

  it("makes the cards of the To learn tab in one click, for the words that have a note and no card", async () => {
    api.createHighlightCards.mockClear();
    const { target } = await open();
    const tab = (name: string) =>
      [...target.querySelectorAll<HTMLElement>("[role=tab]")].find((b) => b.textContent?.startsWith(name))!;
    const bulk = () => [...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Create cards"));
    // Only the To learn tab offers it, and no row has a button of its own.
    expect(bulk()).toBeUndefined();
    tab("Known").click();
    flushSync();
    expect(bulk()).toBeUndefined();
    tab("To learn").click();
    flushSync();
    expect(bulk()!.textContent).toContain("Create cards (1)");
    bulk()!.click();
    await settle();
    flushSync();
    expect(api.createHighlightCards).toHaveBeenCalledTimes(1);
    expect(api.createHighlightCards).toHaveBeenCalledWith(1, [{ id: "aaaa", front: "**tea**", back: "chá" }]);
    expect(bulk()).toBeUndefined();
    expect(target.querySelector("li")!.textContent).toContain("card made");
    expect(target.querySelector("li button[aria-label^='Make a card']")).toBeNull();
  });

  it("reads the list again from the start when another program writes to the profile", async () => {
    api.highlightWords.mockClear();
    const { target } = await open();
    expect(api.highlightWords).toHaveBeenCalledTimes(1);
    outside.count += 1;
    flushSync();
    await settle();
    flushSync();
    expect(api.highlightWords).toHaveBeenCalledTimes(2);
    expect(api.highlightWords).toHaveBeenLastCalledWith(null, null);
    expect(texts(target)).toEqual(["tea", "cup", "milk", "plain"]);
  });

  it("does not offer a card for a highlight that arrives cut short", async () => {
    const long = "x".repeat(200);
    api.highlightWords.mockImplementationOnce(async () => ({
      words: [word(1, "aaaa", long, "study", "note"), word(1, "bbbb", "tea", "study", "chá")],
      next: null,
    }));
    const { target } = await open();
    [...target.querySelectorAll<HTMLElement>("[role=tab]")].find((b) => b.textContent?.startsWith("To learn"))!.click();
    flushSync();
    expect(
      [...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Create cards"))!.textContent,
    ).toContain("Create cards (1)");
  });
});
