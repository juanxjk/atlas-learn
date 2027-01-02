// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import HighlightCardsDialog from "$lib/highlights/HighlightCardsDialog.svelte";
import type { CardWord } from "$lib/highlights/highlightWords";

const api = {
  highlightCardsMade: vi.fn(async (_itemId: number) => [] as number[]),
  createHighlightCards: vi.fn(async (_itemId: number, cards: { id: string }[]) => ({
    added: cards.length,
    skipped: 0,
  })),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});
beforeEach(() => {
  api.highlightCardsMade.mockReset();
  api.highlightCardsMade.mockImplementation(async () => []);
  api.createHighlightCards.mockClear();
});

// As a note writes it: literal marks are escaped.
const literal = (text: string) => text.replace(/[\\$*~]/g, "\\$&");
const word = (index: number, shown: string, note = "", status: CardWord["status"] = ""): CardWord => ({
  indexes: [index],
  index,
  shown,
  source: literal(shown),
  sentence: `I like ${literal(shown)}.`,
  note,
  status,
});

type Prepare = (chosen: { index: number; note: string }[]) => Promise<{ ids: string[] } | { error: string }>;
async function open(
  words: CardWord[],
  prepare = vi.fn<Prepare>(async (chosen) => ({ ids: chosen.map((c) => `id${c.index}xx`) })),
) {
  const close = vi.fn();
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(HighlightCardsDialog, { target, props: { itemId: 5, words, prepare, close } }));
  await settle();
  flushSync();
  return { target, prepare, close };
}
const boxes = (target: HTMLElement) => [...target.querySelectorAll<HTMLInputElement>("li input[type=checkbox]")];
const create = (target: HTMLElement) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Create cards"))!;

describe("cards from highlighted words", () => {
  it("lists words to learn first, ticks those with a note, and leaves known words unticked", async () => {
    const { target } = await open([word(0, "milk", "leite", "known"), word(1, "tea", "chá", "study"), word(2, "cup")]);
    expect([...target.querySelectorAll("li strong")].map((s) => s.textContent)).toEqual(["tea", "cup", "milk"]);
    expect(boxes(target).map((b) => b.checked)).toEqual([true, false, false]);
    expect(create(target).textContent).toContain("Create cards (1)");
    expect(target.textContent).toContain("Select words with a note");
  });

  it("shows words whose card exists as made, never ticked", async () => {
    api.highlightCardsMade.mockImplementation(async () => [1]);
    const { target } = await open([word(1, "tea", "chá"), word(2, "cup", "xícara")]);
    expect(boxes(target).map((b) => [b.checked, b.disabled])).toEqual([
      [false, true],
      [true, false],
    ]);
    expect(target.textContent).toContain("card made");
    expect(target.textContent).not.toContain("already has its card");
  });

  it("says so when every word already has its card", async () => {
    api.highlightCardsMade.mockImplementation(async () => [1, 2]);
    const { target } = await open([word(1, "tea", "chá"), word(2, "cup", "xícara")]);
    expect(target.textContent).toContain("Every word here already has its card.");
    expect(create(target).disabled).toBe(true);
  });

  it("stores the notes, then makes escaped cards by id and reports", async () => {
    const { target, prepare, close } = await open([word(3, "*tea*", "chá ==x==", "study")]);
    create(target).click();
    await settle();
    expect(prepare).toHaveBeenCalledWith([{ index: 3, note: "chá ==x==" }]);
    expect(api.createHighlightCards).toHaveBeenCalledWith(5, [
      { id: "id3xx", front: "**\\*tea\\***\n\n> I like \\*tea\\*.", back: "chá \\=\\=x\\=\\=" },
    ]);
    expect(close).toHaveBeenCalledWith({ added: 1, skipped: 0 });
  });

  it("refuses a ticked word without a note, and keeps the dialog open when the notes cannot be stored", async () => {
    const failing = vi.fn<Prepare>(async () => ({ error: "nope" }));
    const { target, close } = await open([word(0, "tea"), word(1, "cup", "x")], failing);
    boxes(target)[0].click();
    flushSync();
    expect(target.textContent).toContain("needs a note");
    // Create waits for the note, and its title says why.
    expect(create(target).disabled).toBe(true);
    expect(create(target).title).toBe("Write a note for each selected word first.");
    create(target).click();
    await settle();
    expect(failing).not.toHaveBeenCalled();
    boxes(target)[0].click();
    flushSync();
    create(target).click();
    await settle();
    expect(target.textContent).toContain("nope");
    expect(api.createHighlightCards).not.toHaveBeenCalled();
    expect(close).not.toHaveBeenCalled();
  });
});
