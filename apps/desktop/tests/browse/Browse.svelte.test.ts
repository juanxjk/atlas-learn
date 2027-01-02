// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Item } from "$lib/api";
import Browse from "$lib/browse/Browse.svelte";
import { setLocale } from "$lib/i18n.svelte";
import { outside } from "$lib/outside.svelte";
import { discard, unsaved } from "$lib/unsaved.svelte";
import { forgetPositions } from "$lib/video/videoPosition";

HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.hasAttribute("open")) return;
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

const note = (id: number, learned_at: number | null = null) =>
  ({
    id,
    revision: 1,
    learned_at,
    content: { type: "note", title: `Note ${id}`, body: "https://youtu.be/dQw4w9WgXcQ\n\n[0:05]", tags: [] },
  }) as unknown as Item;
let stored: Item[] = [];
const api = {
  items: vi.fn(async () => stored.map((item) => ({ ...item }))),
  highlightNotes: vi.fn(async () => []),
  drawing: vi.fn(async () => ({ scene: "{}" })),
  importExcalidraw: vi.fn(async () => 4),
  createItem: vi.fn(async () => 9),
  createNote: vi.fn(async () => 9),
  codeItem: vi.fn(),
  createDrawing: vi.fn(async () => 9),
  noteOwn: vi.fn(async () => true),
  setLearned: vi.fn(async (ids: number[], learned: boolean) => {
    stored = stored.map((item) => (ids.includes(item.id) ? { ...item, learned_at: learned ? 1 : null } : item));
  }),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));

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
  [...root.querySelectorAll("button")]
    .find((b) => name.test(b.textContent || b.getAttribute("aria-label") || ""))!
    .click();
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
      item(4, {
        type: "challenge",
        title: "C",
        prompt: "p",
        difficulty: "easy",
        function: "f",
        any_order: false,
        examples: [],
        hidden: 0,
      }),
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
    ({
      id,
      revision: 1,
      learned_at: null,
      content: { type: "note", title: `Note ${id}`, body, tags: [] },
    }) as unknown as Item;
  const button = (target: HTMLElement, id: number) =>
    article(target, id).querySelector<HTMLButtonElement>('button[aria-label="Copy as Markdown"]')!;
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
    stored = [
      {
        id: 3,
        revision: 1,
        learned_at: null,
        content: { type: "card", front: "f", back: "b", tags: [] },
      } as unknown as Item,
    ];
    const target = await open();
    expect(target.querySelector('button[aria-label="Copy as Markdown"]')).toBeNull();
  });
});

describe("a challenge in the list", () => {
  const challenge = (over: object = {}) =>
    ({
      id: 1,
      revision: 1,
      learned_at: null,
      content: {
        type: "challenge",
        title: "Join",
        prompt: "Join them.",
        difficulty: "easy",
        function: "join",
        any_order: false,
        examples: [{ args: ['"a"', '"b"'], expected: '"ab"' }],
        hidden: 2,
        ...over,
      },
    }) as unknown as Item;
  const values = (target: HTMLElement) =>
    [...target.querySelectorAll("dl.example-list code")].map((c) => c.textContent);

  it("shows its examples under its title, and how many tests are hidden", async () => {
    stored = [challenge()];
    const target = await open();
    expect(target.querySelector("h4")!.textContent).toBe("Examples");
    expect(values(target)).toEqual(['join("a", "b")', '"ab"']);
    expect(target.textContent).toContain("2 hidden tests.");
    expect(target.textContent).not.toContain("Submit");
    expect(target.textContent).not.toContain("does not matter");
  });

  it("counts none, one and two hidden tests in each language", async () => {
    const texts = {
      en: ["There are no hidden tests.", "1 hidden test.", "2 hidden tests."],
      "pt-BR": ["Não há testes ocultos.", "1 teste oculto.", "2 testes ocultos."],
      es: ["No hay pruebas ocultas.", "1 prueba oculta.", "2 pruebas ocultas."],
    } as const;
    for (const locale of ["en", "pt-BR", "es"] as const) {
      setLocale(locale);
      for (const [hidden, text] of texts[locale].entries()) {
        stored = [challenge({ hidden })];
        const target = await open();
        expect(target.textContent).toContain(text);
        target.remove();
      }
    }
  });

  it("says when the order does not matter", async () => {
    stored = [challenge({ any_order: true })];
    expect((await open()).textContent).toContain("The order of the returned list does not matter.");
  });

  it("shows values as plain text, each argument isolated, with its spaces", async () => {
    const markup = '"<img src=x onerror=alert(1)> **b** [x](javascript:alert(1)) $x$"';
    const hebrew = ['"שלום"', '"a  b"'];
    stored = [
      challenge({
        examples: [
          { args: [markup], expected: markup },
          { args: hebrew, expected: "null" },
          { args: hebrew, expected: "null" },
        ],
      }),
    ];
    const target = await open();
    const call = `join(${hebrew.join(", ")})`;
    expect(values(target)).toEqual([`join(${markup})`, markup, call, "null", call, "null"]);
    expect(target.querySelector("dl.example-list :is(img, a, strong, .katex)")).toBeNull();
    const second = target.querySelectorAll("dl.example-list")[1].querySelector("dd code")!;
    expect([...second.querySelectorAll("bdi")].map((b) => b.textContent)).toEqual(hebrew);
  });

  it("lets the keyboard reach a long value, and adds no stop for a short one", async () => {
    stored = [challenge({ examples: [{ args: ['"a"'], expected: `"${"x".repeat(300)}"` }] })];
    const target = await open();
    expect([...target.querySelectorAll("dl.example-list dd")].map((d) => d.getAttribute("tabindex"))).toEqual([
      null,
      "0",
    ]);
  });
});

describe("the filter of the topic", () => {
  const item = (id: number, content: object, learned_at: number | null = null) =>
    ({ id, revision: 1, learned_at, content }) as unknown as Item;
  const listed = (target: HTMLElement) =>
    [...target.querySelectorAll("[data-item]")].map((a) => Number(a.getAttribute("data-item")));
  const type = (target: HTMLElement, value: string) => {
    const input = target.querySelector<HTMLInputElement>('input[type="search"]')!;
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  const chips = (target: HTMLElement) => [...target.querySelectorAll<HTMLButtonElement>("[data-type]")];
  const chipTexts = (target: HTMLElement) => chips(target).map((c) => c.textContent!.replace(/\s+/g, " ").trim());
  const pressed = (target: HTMLElement) =>
    chips(target)
      .filter((c) => c.getAttribute("aria-pressed") === "true")
      .map((c) => c.dataset.type);
  const choose = (target: HTMLElement, value: string) => {
    chips(target)
      .find((c) => c.dataset.type === value)!
      .click();
    flushSync();
  };
  const status = (target: HTMLElement) => target.querySelector('[role="search"] [role="status"]')!.textContent;

  beforeEach(() => {
    stored = [
      item(1, { type: "note", title: "Apples", body: "fruit", tags: [] }),
      item(2, { type: "card", front: "Apple pie", back: "dessert", tags: [] }),
      item(3, { type: "card", front: "Bread", back: "flour", tags: [] }, 1),
    ];
  });

  it("narrows the list by text and type and says how many are shown", async () => {
    const target = await open();
    expect(chipTexts(target)).toEqual(["All 3", "Notes 1", "Cards 2"]);
    expect(pressed(target)).toEqual(["all"]);
    expect(status(target)).toBe("");
    type(target, "apple");
    expect(listed(target)).toEqual([1, 2]);
    choose(target, "card");
    expect(listed(target)).toEqual([2]);
    expect(pressed(target)).toEqual(["card"]);
    expect(status(target)).toBe("Items shown: 1");
    choose(target, "all");
    expect(listed(target)).toEqual([1, 2]);
  });

  it("counts on each type what it would list, and keeps a type without matches", async () => {
    const target = await open();
    choose(target, "card");
    type(target, "fruit");
    expect(chipTexts(target)).toEqual(["All 1", "Notes 1", "Cards 0"]);
    expect(target.textContent).toContain("No item matches the filter.");
    type(target, "");
    target.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
    flushSync();
    expect(chipTexts(target)).toEqual(["All 2", "Notes 1", "Cards 1"]);
    expect(listed(target)).toEqual([2]);
  });

  it("clears the text with its button and gives the focus back to the field", async () => {
    const target = await open();
    const clear = () => target.querySelector<HTMLButtonElement>('button[aria-label="Clear the text"]');
    expect(clear()).toBeNull();
    type(target, "apple");
    clear()!.click();
    flushSync();
    expect(listed(target)).toEqual([1, 2, 3]);
    expect(clear()).toBeNull();
    expect(document.activeElement).toBe(target.querySelector('input[type="search"]'));
  });

  it("starts over when a new item is stored, so that it is in sight", async () => {
    const target = await open();
    type(target, "apple");
    choose(target, "card");
    stored = [...stored, item(4, { type: "drawing", title: "Tree" })];
    const input = target.querySelector<HTMLInputElement>('input[type="file"]')!;
    Object.defineProperty(input, "files", { value: [{ name: "Tree.excalidraw", size: 2, text: async () => "{}" }] });
    input.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(pressed(target)).toEqual(["all"]);
    expect(listed(target)).toEqual([1, 2, 4, 3]);
  });

  it("goes back to all when the chosen type is gone from the topic", async () => {
    const target = await open();
    choose(target, "note");
    stored = [stored[1], stored[2], item(4, { type: "drawing", title: "Tree" })];
    outside.count += 1;
    await settle();
    expect(chipTexts(target)).toEqual(["All 3", "Cards 2", "Drawings 1"]);
    expect(pressed(target)).toEqual(["all"]);
    expect(listed(target)).toEqual([2, 4, 3]);
  });

  it("has no row of types when the topic has only one", async () => {
    stored = stored.slice(1);
    const target = await open();
    expect(target.querySelector('input[type="search"]')).not.toBeNull();
    expect(chips(target)).toEqual([]);
    type(target, "apple");
    // No chip shows the count, so the line for screen readers is on screen too.
    expect(status(target)).toBe("Items shown: 1");
    expect(target.querySelector('[role="search"] [role="status"]')!.classList.contains("sr-only")).toBe(false);
  });

  it("says when nothing matches, or when the matches are learned and hidden", async () => {
    const target = await open();
    type(target, "zzz");
    expect(target.textContent).toContain("No item matches the filter.");
    type(target, "bread");
    expect(listed(target)).toEqual([3]);
    target.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
    flushSync();
    expect(listed(target)).toEqual([]);
    expect(target.textContent).toContain("The matching items are learned and hidden.");
  });

  it("is not there for a single item", async () => {
    stored = stored.slice(2);
    const target = await open();
    expect(target.querySelector('input[type="search"]')).toBeNull();
    // A single learned item can still be hidden and brought back.
    expect(target.querySelector('input[type="checkbox"]')).not.toBeNull();
  });
});

describe("new card and new question", () => {
  it("open their editor, and Cancel returns to the list", async () => {
    const target = await open();
    for (const name of [/^New card$/, /^New question$/]) {
      press(target, new RegExp(name.source.slice(1, -1)));
      expect(target.querySelector("h3")!.textContent).toMatch(name);
      press(target, /Cancel/);
      expect(article(target, 1)).not.toBeNull();
    }
  });

  it("clears the filter after a save, so the new item is in sight", async () => {
    const target = await open();
    const filter = () => target.querySelector<HTMLInputElement>("input[type=search], input[type=text]")!;
    filter().value = "Note 1";
    filter().dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(article(target, 2)).toBeNull();
    press(target, /New card/);
    press(target, /Save/);
    await settle();
    expect(api.createItem).toHaveBeenCalledWith(1, { type: "card", tags: [], front: "", back: "" });
    expect(filter().value).toBe("");
    expect(article(target, 2)).not.toBeNull();
  });
});

describe("something slow that finishes late", () => {
  it("does not close the editor opened after a note was left while saving, and reads the list again", async () => {
    let finish!: (id: number) => void;
    api.createNote.mockImplementationOnce(() => new Promise<number>((r) => (finish = r)));
    const target = await open();
    press(target, /New note/);
    await settle();
    press(target, /^\s*Save/);
    await settle();
    press(target, /Cancel/);
    press(target, /New card/);
    await settle();
    const front = target.querySelector("textarea")!;
    front.value = "half a card";
    front.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    const reads = api.items.mock.calls.length;
    finish(9);
    await settle();
    expect(target.querySelector("textarea")).toBe(front);
    expect(front.value).toBe("half a card");
    expect(unsaved.dirty).toBe(true);
    press(target, /Cancel/);
    discard();
    await settle();
    expect(api.items.mock.calls.length).toBeGreaterThan(reads);
  });

  it("does not replace a note being written with a code item that arrives late", async () => {
    let arrive!: (item: unknown) => void;
    api.codeItem.mockImplementationOnce(() => new Promise((r) => (arrive = r)));
    stored = [
      {
        id: 3,
        revision: 1,
        learned_at: null,
        content: { type: "code", title: "C", description: "", tags: [], files: ["a.lua"] },
      } as unknown as Item,
    ];
    const target = await open();
    press(article(target, 3), /Edit|Open/);
    press(target, /New note/);
    await settle();
    arrive({
      id: 3,
      revision: 1,
      own: true,
      content: { type: "code", title: "C", description: "", tags: [], files: [{ name: "a.lua", content: "" }] },
    });
    await settle();
    expect(target.querySelector('[role="tablist"]')).not.toBeNull();
    expect(target.querySelector(".code-page")).toBeNull();
  });

  it("does not replace a note being written with a drawing that arrives late", async () => {
    let arrive!: (drawing: { scene: string }) => void;
    api.drawing.mockImplementationOnce(() => new Promise<{ scene: string }>((r) => (arrive = r)));
    stored = [
      {
        id: 3,
        revision: 1,
        learned_at: null,
        content: { type: "drawing", title: "D", tags: [], scene: "{}" },
      } as unknown as Item,
    ];
    const target = await open();
    press(article(target, 3), /Edit|Open/);
    press(target, /New note/);
    await settle();
    arrive({ scene: "{}" });
    await settle();
    expect(target.querySelector('[role="tablist"]')).not.toBeNull();
    expect(target.querySelector(".drawing-host")).toBeNull();
  });
});
