// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = {
  notePhrases: vi.fn(async () => [{ shown: "house", norm: "house", meaning: "", places: [] as unknown[] }]),
  addPhrasePlace: vi.fn(async (..._args: unknown[]) => {}),
  removePhrasePlace: vi.fn(async (..._args: unknown[]) => {}),
  setPhraseScope: vi.fn(async (..._args: unknown[]) => {}),
  reanchorPlaces: vi.fn(async (..._args: unknown[]) => {}),
  renamePhrase: vi.fn(async (..._args: unknown[]) => {}),
  removeHighlights: vi.fn(async (..._args: unknown[]) => [] as unknown[]),
  restorePhrases: vi.fn(async (..._args: unknown[]) => ({ restored: 0, skipped: 0 })),
  setPhraseColor: vi.fn(async (..._args: unknown[]) => {}),
  setPhraseColors: vi.fn(async (..._args: unknown[]) => {}),
  setPhraseMeaning: vi.fn(async (..._args: unknown[]) => {}),
  setPhraseMeanings: vi.fn(async (..._args: unknown[]) => {}),
  noteHighlights: vi.fn(async () => "en" as string | null),
  setNotePhrases: vi.fn(async () => {}),
  setNoteHighlights: vi.fn(async () => {}),
  phraseCardsMade: vi.fn(async () => [] as string[]),
  createPhraseCards: vi.fn(async (..._args: unknown[]) => ({ added: 2, skipped: 0 })),
};
vi.mock("./context", () => ({ useApi: () => api }));

import NotePhrases from "./NotePhrases.svelte";
import { contextAround } from "./markPhrases";
import { DEFAULT_COLOR_KEY, defaultColor, setDefaultColor } from "./defaultColor.svelte";

// jsdom has no layout: a selection sits at the top left of the window.
Range.prototype.getBoundingClientRect = () => new DOMRect(300, 200, 60, 18);

const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  api.noteHighlights.mockImplementation(async () => "en");
  api.notePhrases.mockImplementation(async () => [{ shown: "house", norm: "house", meaning: "", places: [] }]);
  api.addPhrasePlace.mockClear();
  api.removePhrasePlace.mockClear();
  api.setPhraseScope.mockClear();
  api.reanchorPlaces.mockClear();
  api.renamePhrase.mockClear();
  api.removeHighlights.mockClear();
  api.restorePhrases.mockClear();
  api.setPhraseColor.mockClear();
  api.setPhraseColors.mockClear();
  setDefaultColor("");
  defaultColor.marker = false;
  defaultColor.eraser = false;
  api.noteHighlights.mockClear();
  api.notePhrases.mockClear();
  api.setNotePhrases.mockClear();
  api.setPhraseMeaning.mockClear();
  api.setPhraseMeanings.mockClear();
  api.setNoteHighlights.mockClear();
  api.phraseCardsMade.mockImplementation(async () => []);
  api.createPhraseCards.mockClear();
});

// jsdom has no modal dialogs.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
  window.getSelection()?.removeAllRanges();
});

async function open(source: string, language?: string | null) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source, language } }));
  await settle();
  flushSync();
  return target;
}

/** What a person does to select: the range is made, and the mouse is let go. */
function finish() {
  document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
  flushSync();
}
const toolbar = (target: HTMLElement) => target.querySelector<HTMLElement>("[role=toolbar]");
const popupButton = (target: HTMLElement, at: number) => toolbar(target)!.querySelectorAll("button")[at];
const phrase = (shown: string, meaning = "", places: { nth: number; before: string; after: string }[] = [], color = "") => ({ shown, norm: shown.toLowerCase(), meaning, places, color });
const toggleMarker = (target: HTMLElement) => {
  target.querySelector<HTMLButtonElement>('button[aria-label="Highlighter"]')!.click();
  flushSync();
};
const press = (target: HTMLElement, key: string, init: KeyboardEventInit = {}) =>
  target.querySelector("[role=region]")!.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...init }));
const named = (target: HTMLElement, text: string) =>
  [...toolbar(target)!.querySelectorAll("button")].find((b) => b.textContent?.includes(text) || b.title.includes(text))!;
const meaningField = (target: HTMLElement) => toolbar(target)!.querySelector<HTMLInputElement>("input")!;
const write = (field: HTMLInputElement, value: string) => {
  field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
};

function select(node: Node, from: number, to: number) {
  const range = document.createRange();
  range.setStart(node, from);
  range.setEnd(node, to);
  const chosen = window.getSelection()!;
  chosen.removeAllRanges();
  chosen.addRange(range);
}

describe("note phrases", () => {
  it("shows two buttons next to a selection, and hides them when it ends", async () => {
    const target = await open("alpha beta gamma");
    expect(toolbar(target)).toBeNull();
    select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
    expect(toolbar(target)).toBeNull();
    finish();
    const buttons = [...toolbar(target)!.querySelectorAll("button")];
    expect(buttons.map((b) => b.textContent!.trim())).toEqual(["Highlight", "Note"]);
    expect(buttons.map((b) => b.title)).toEqual(["Highlight this text", "Add a note to this phrase"]);
    expect(buttons.every((b) => b.querySelector("svg"))).toBe(true);
    window.getSelection()!.removeAllRanges();
    document.dispatchEvent(new Event("selectionchange"));
    flushSync();
    expect(toolbar(target)).toBeNull();
  });

  it("shows no buttons for a selection outside the note, with only punctuation, or taking in code", async () => {
    const target = await open("some `code` here, ...");
    const outside = document.body.appendChild(document.createElement("p"));
    outside.textContent = "elsewhere";
    select(outside.firstChild!, 0, 5);
    finish();
    expect(toolbar(target)).toBeNull();

    const paragraph = target.querySelector("[role=region] p")!;
    select(paragraph.lastChild!, paragraph.lastChild!.textContent!.indexOf(","), paragraph.lastChild!.textContent!.length);
    finish();
    expect(toolbar(target)).toBeNull();

    const range = document.createRange();
    range.setStartBefore(paragraph.firstChild!);
    range.setEndAfter(paragraph.lastChild!);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    finish();
    expect(toolbar(target)).toBeNull();
    expect(api.setNotePhrases).not.toHaveBeenCalled();
  });

  it("highlights the selection plain, trimmed of edge punctuation, with nothing else opening", async () => {
    const target = await open("Good morning, friend");
    select(target.querySelector("[role=region] p")!.firstChild!, 0, 13);
    finish();
    popupButton(target, 0).click();
    await settle();
    flushSync();
    // Highlight marks this place only: the place is stored, not the phrase everywhere.
    expect(api.addPhrasePlace).toHaveBeenCalledWith(5, "Good morning", { nth: 0, before: "", after: ", friend " });
    expect(api.setNotePhrases).not.toHaveBeenCalled();
    expect(api.setPhraseMeaning).not.toHaveBeenCalled();
    expect(toolbar(target)).toBeNull();
  });

  describe("a selection that starts or ends inside a word", () => {
    it("takes in the whole words at both ends", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("No, thank you. How much is it? Fine.");
      // From "ou" of "you" to "mu" of "much".
      select(target.querySelector("[role=region] p")!.firstChild!, 11, 22);
      finish();
      popupButton(target, 0).click();
      await settle();
      expect(api.addPhrasePlace).toHaveBeenCalledTimes(1);
      expect((api.addPhrasePlace.mock.calls[0] as unknown[])[1]).toBe("you. How much");
    });

    it("works with the marker on, up to the end of the line", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("**Anna:** No, thank you. How much is it?");
      toggleMarker(target);
      const text = target.querySelector("[role=region] p")!.lastChild as Text;
      select(text, text.data.indexOf("ou.") , text.data.length);
      finish();
      await settle();
      expect((api.addPhrasePlace.mock.calls[0] as unknown[])[1]).toBe("you. How much is it");
    });
  });

  it("offers only Highlight for a selection over 200 characters, which can only mark its parts, and a part that long is refused", async () => {
    const long = "word ".repeat(50).trim();
    const target = await open(long);
    select(target.querySelector("[role=region] p")!.firstChild!, 0, long.length);
    finish();
    expect([...toolbar(target)!.querySelectorAll("button")].map((b) => b.textContent?.trim())).toEqual(["Highlight"]);
    press(target, "h");
    await settle();
    flushSync();
    // One paragraph of one text node that is longer than a phrase has no part that can be highlighted.
    expect(api.addPhrasePlace).not.toHaveBeenCalled();
    expect(api.setNotePhrases).not.toHaveBeenCalled();
    expect(target.querySelector("[role=alert]")).toBeNull();
    expect(target.textContent).toContain("Nothing in the selection can be highlighted");
  });

  describe("a selection across paragraphs or formatting", () => {
    // What the note says it holds follows what was sent to be stored, as the real core would.
    const storing = () => {
      const held = new Map<string, { nth: number; before: string; after: string }[]>();
      api.addPhrasePlace.mockImplementation(async (_id: unknown, text: unknown, place: unknown) => {
        const key = String(text);
        held.set(key, [...(held.get(key) ?? []), place as { nth: number; before: string; after: string }]);
      });
      api.notePhrases.mockImplementation(async () => [...held].map(([shown, places]) => phrase(shown, "", places)));
      return held;
    };
    const dialogue = "**Waiter:** Good afternoon! What would you like?\n\n**Anna:** A cup of tea, please.\n\n**Waiter:** Of course.";
    const selectAll = (target: HTMLElement) => {
      const range = document.createRange();
      range.selectNodeContents(target.querySelector("[role=region]")!);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
    };

    it("highlights each piece of text in its own place, says how many, and Undo takes them off", async () => {
      storing();
      const target = await open(dialogue);
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      flushSync();
      const added = api.addPhrasePlace.mock.calls.map((c) => (c as unknown[])[1]);
      // Each speaker label and each line is a highlight of its own, never one phrase across them.
      // (The colons and full stops at the ends of a piece are trimmed, as for any selection; "Waiter" is two places.)
      expect(added).toEqual(["Waiter", "Good afternoon! What would you like", "Anna", "A cup of tea, please", "Waiter", "Of course"]);
      expect(target.textContent).toContain("Highlighted 6 parts");
      api.removeHighlights.mockImplementation(async () => []);
      [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!.click();
      await settle();
      const removed = (api.removeHighlights.mock.calls[0] as unknown[])[1] as { norm: string; place: unknown }[];
      expect(removed.length).toBe(6);
      expect(removed.every((r) => r.place !== null && typeof r.place === "object")).toBe(true);
    });

    it("removes both halves of a line again when the whole line is selected", async () => {
      storing();
      const target = await open("**Anna:** A cup of tea, please, and a slice of lemon cake.");
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      flushSync();
      expect(target.querySelectorAll("mark.phrase-mark").length).toBeGreaterThan(1);
      const line = target.querySelector("[role=region] p")!;
      const range = document.createRange();
      range.selectNodeContents(line);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
      const button = [...toolbar(target)!.querySelectorAll<HTMLButtonElement>("button")].find((b) => /Remove highlight/.test(b.textContent ?? ""))!;
      expect(button.textContent).toContain("(2)");
    });

    it("takes off the whole bar when one half of a line is removed from its panel, with one Undo", async () => {
      storing();
      const target = await open("**Anna:** A cup of tea, please, and a slice of lemon cake.");
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      flushSync();
      const marks = [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")];
      expect(marks.map((m) => m.dataset.join).filter(Boolean).length).toBe(2);
      api.removeHighlights.mockImplementation(async () => []);
      marks[marks.length - 1].click();
      flushSync();
      named(target, "Remove highlight").click();
      await settle();
      const sent = (api.removeHighlights.mock.calls.at(-1) as unknown[])[1] as { norm: string; place: unknown }[];
      expect(sent.map((r) => r.norm).sort()).toEqual(["a cup of tea, please, and a slice of lemon cake", "anna"]);
      expect(api.removePhrasePlace).not.toHaveBeenCalled();
    });

    it("leaves a part that is already highlighted alone", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("Of course")]);
      const target = await open(dialogue);
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      const added = api.addPhrasePlace.mock.calls.map((c) => (c as unknown[])[1]);
      expect(added).not.toContain("Of course");
      expect(added.length).toBe(5);
    });

    it("does nothing while the text has unsaved edits", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source: dialogue, language: "en", locked: true } }));
      await settle();
      selectAll(target);
      press(target, "h");
      await settle();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
    });

    it("is all or none: a refusal halfway takes off what was stored, and says so", async () => {
      api.notePhrases.mockImplementation(async () => []);
      let calls = 0;
      api.addPhrasePlace.mockImplementation(async () => {
        if (++calls === 3) throw { code: "limit", message: "too many" };
      });
      api.removeHighlights.mockImplementation(async () => []);
      const target = await open(dialogue);
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      flushSync();
      expect(calls).toBe(3);
      expect(target.querySelector("[role=alert]")).not.toBeNull();
      // The two places stored before the refusal are taken off in one call.
      expect(api.removeHighlights).toHaveBeenCalledTimes(1);
      expect(((api.removeHighlights.mock.calls[0] as unknown[])[1] as unknown[]).length).toBe(2);
      expect(target.textContent).not.toContain("Undo");
    });

    it("when taking them off fails too, they stay and an Undo is offered", async () => {
      api.notePhrases.mockImplementation(async () => []);
      let calls = 0;
      api.addPhrasePlace.mockImplementation(async () => {
        if (++calls === 3) throw { code: "limit", message: "too many" };
      });
      api.removeHighlights.mockImplementation(async () => {
        throw { code: "internal", message: "no" };
      });
      const target = await open(dialogue);
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      flushSync();
      expect(target.textContent).toContain("Undo");
    });

    it("Undo keeps a highlight that has a note, and one that applies everywhere, and says how many", async () => {
      const held = storing();
      const target = await open("**Hi:** one\n\n**Yo:** two\n\n**Ho:** three");
      selectAll(target);
      // By the time Undo is pressed, "Yo" has a note and "Ho" has been switched to apply everywhere.
      api.notePhrases.mockImplementation(async () => [
        phrase("Hi", "", held.get("Hi")),
        phrase("Yo", "a note", held.get("Yo")),
        phrase("Ho", "", []),
        phrase("one", "", held.get("one")),
        phrase("two", "", held.get("two")),
        phrase("three", "", held.get("three")),
      ]);
      popupButton(target, 0).click();
      await settle();
      api.removeHighlights.mockImplementation(async () => []);
      [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!.click();
      await settle();
      flushSync();
      const sent = ((api.removeHighlights.mock.calls[0] as unknown[])[1] as { norm: string }[]).map((r) => r.norm).sort();
      expect(sent).toEqual(["hi", "one", "three", "two"]);
      expect(target.textContent).toContain("2 kept");
    });

    it("refuses a selection of more than 100 pieces, and stores nothing", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const many = Array.from({ length: 101 }, (_, i) => `**L${i}:** text ${i}`).join("\n\n");
      const target = await open(many);
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      flushSync();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
      expect(target.textContent).toContain("at most 100");
    });

    it("a repeated piece of text is sent with its own place each time, and Undo sends the same places", async () => {
      storing();
      const target = await open("**Hi:** one\n\n**Hi:** two");
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      const sent = api.addPhrasePlace.mock.calls.filter((c) => (c as unknown[])[1] === "Hi").map((c) => (c as unknown[])[2] as { nth: number });
      expect(sent.map((x) => x.nth)).toEqual([0, 1]);
      api.removeHighlights.mockImplementation(async () => []);
      [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!.click();
      await settle();
      const removed = (api.removeHighlights.mock.calls[0] as unknown[])[1] as { norm: string; place: { nth: number } }[];
      expect(removed.filter((r) => r.norm === "hi").map((r) => r.place.nth)).toEqual([0, 1]);
    });

    it("is offered when the selection takes in a link, which is left out", async () => {
      storing();
      const target = await open("**A:** see [the docs](https://x.y/a) here\n\n**B:** two");
      selectAll(target);
      expect(toolbar(target)).not.toBeNull();
      popupButton(target, 0).click();
      await settle();
      const added = api.addPhrasePlace.mock.calls.map((c) => (c as unknown[])[1]);
      expect(added).toContain("two");
      expect(added.join(" ")).not.toContain("https");
    });

    it("adds a place for a piece whose phrase is highlighted somewhere else only, and skips one that is everywhere", async () => {
      const held = storing();
      // "Hi" is highlighted at its first place only; "Yo" applies everywhere.
      api.notePhrases.mockImplementation(async () => [phrase("Hi", "", [{ nth: 0, before: "", after: "one" }]), phrase("Yo", "", []), ...[...held].filter(([shown]) => shown !== "Hi" && shown !== "Yo").map(([shown, places]) => phrase(shown, "", places))]);
      const target = await open("**Hi:** one\n\n**Hi:** two\n\n**Yo:** three");
      selectAll(target);
      popupButton(target, 0).click();
      await settle();
      const added = api.addPhrasePlace.mock.calls.map((c) => [(c as unknown[])[1], ((c as unknown[])[2] as { nth: number }).nth]);
      expect(added).toContainEqual(["Hi", 1]);
      expect(added.some(([text]) => text === "Yo")).toBe(false);
    });

    it("refuses a selection that touches code, and stores nothing", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("**A:** one\n\n```\ncode here\n```\n\n**B:** two");
      selectAll(target);
      press(target, "h");
      await settle();
      flushSync();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
    });

    it("does not offer Note for it, only Highlight", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = await open(dialogue);
      selectAll(target);
      // The selection is short enough to be a phrase, so both buttons show; Note says it needs one place.
      popupButton(target, 1).click();
      await settle();
      flushSync();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
      expect(target.textContent).toContain("cannot be highlighted in one place");
    });
  });

  it("opens a note field only from Note, highlighting plain first, and saves the note", async () => {
    const target = await open("alpha beta");
    select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
    finish();
    api.notePhrases.mockImplementation(async () => [phrase("alpha")]);
    popupButton(target, 1).click();
    await settle();
    flushSync();
    expect(api.addPhrasePlace).toHaveBeenCalledWith(5, "alpha", { nth: 0, before: "", after: " beta " });
    expect(meaningField(target).value).toBe("");
    expect(document.activeElement).toBe(meaningField(target));
    write(meaningField(target), "primero");
    meaningField(target).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await settle();
    expect(api.setPhraseMeaning).toHaveBeenCalledWith(5, "alpha", "primero");
  });

  it("keeps the status when Highlight is chosen on text that is already highlighted", async () => {
    api.notePhrases.mockImplementation(async () => [phrase("alpha")]);
    const target = await open("alpha beta");
    select(target.querySelector("mark.phrase-mark")!.firstChild!, 0, 5);
    finish();
    popupButton(target, 0).click();
    await settle();
    expect(api.setNotePhrases).not.toHaveBeenCalled();
  });

  it("uses H and N on a selection, but not while typing or with a modifier", async () => {
    const target = await open("alpha beta");
    select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
    const region = target.querySelector("[role=region]")!;
    const field = region.appendChild(document.createElement("input"));
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "h", bubbles: true }));
    press(target, "h", { ctrlKey: true });
    press(target, "x");
    await settle();
    expect(api.setNotePhrases).not.toHaveBeenCalled();
    press(target, "h");
    await settle();
    expect(api.addPhrasePlace).toHaveBeenLastCalledWith(5, "alpha", expect.objectContaining({ nth: 0 }));
  });

  it("marks a whole sentence, and shortens its label on the remove button", async () => {
    const sentence = "the quick brown fox jumps over the lazy dog and then runs far away";
    api.notePhrases.mockImplementation(async () => [phrase(sentence, "study")]);
    const target = await open(`Look: ${sentence}.`);
    const mark = target.querySelector<HTMLElement>("mark.phrase-mark")!;
    expect(mark.textContent).toBe(`${sentence}.`);
    mark.click();
    flushSync();
    const button = named(target, "Remove highlight");
    expect(button.textContent!.trim()).toBe("Remove highlight");
    expect(button.title).toContain("Remove the highlight on the quick brown fox jumps over the lazy…");
    expect(button.title).not.toContain("far away");
  });

  describe("clicking a highlight", () => {
    const firstMark = (target: HTMLElement) => target.querySelector<HTMLElement>("mark.phrase-mark")!;

    it("opens its panel with note and remove, for exactly that phrase whatever its case", async () => {
      const target = await open("The House is near.");
      expect(firstMark(target).textContent).toBe("House");
      firstMark(target).click();
      flushSync();
      expect(named(target, "Remove highlight").title).toBe("Remove the highlight on house");
      named(target, "Remove highlight").click();
      await settle();
      flushSync();
      expect(api.setNotePhrases).toHaveBeenCalledWith(5, ["house"], false);
      expect(toolbar(target)).toBeNull();
    });

    it("shows the note of the phrase and saves an edit of it", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "casa")]);
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      expect(meaningField(target).value).toBe("casa");
      expect(document.activeElement).toBe(meaningField(target));
      write(meaningField(target), "  la casa  ");
      meaningField(target).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      await settle();
      flushSync();
      expect(api.setPhraseMeaning).toHaveBeenCalledWith(5, "house", "la casa");
      expect(toolbar(target)).toBeNull();
    });

    it("does not save when the note did not change, and can clear it", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "casa")]);
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      expect(named(target, "Save").disabled).toBe(true);
      write(meaningField(target), "  casa ");
      flushSync();
      expect(named(target, "Save").disabled).toBe(true);
      write(meaningField(target), "casas");
      flushSync();
      expect(named(target, "Save").disabled).toBe(false);
      write(meaningField(target), "casa");
      flushSync();
      named(target, "Save").click();
      await settle();
      expect(api.setPhraseMeaning).not.toHaveBeenCalled();
      firstMark(target).click();
      flushSync();
      write(meaningField(target), "");
      flushSync();
      named(target, "Save").click();
      await settle();
      expect(api.setPhraseMeaning).toHaveBeenCalledWith(5, "house", "");
    });

    it("asks twice before removing a phrase that has a note", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "casa")]);
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      named(target, "Remove highlight").click();
      flushSync();
      expect(api.setNotePhrases).not.toHaveBeenCalled();
      expect(named(target, "Confirm").title).toBe("Click again to remove the highlight and its note");
      named(target, "Confirm").click();
      await settle();
      expect(api.setNotePhrases).toHaveBeenCalledWith(5, ["house"], false);
    });

    it("keeps the panel when the mouse is released on it", async () => {
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      toolbar(target)!.querySelector("button")!.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
      flushSync();
      expect(toolbar(target)).not.toBeNull();
    });

    it("goes away on a click elsewhere or on Escape", async () => {
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      expect(toolbar(target)).not.toBeNull();
      document.body.click();
      flushSync();
      expect(toolbar(target)).toBeNull();
      firstMark(target).click();
      flushSync();
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      flushSync();
      expect(toolbar(target)).toBeNull();
      expect(api.setNotePhrases).not.toHaveBeenCalled();
    });

    it("is not offered at the end of a drag that selects text", async () => {
      const target = await open("The house is near.");
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 3);
      firstMark(target).click();
      flushSync();
      expect(toolbar(target)).toBeNull();
    });
  });

  it("keeps a note that was typed when the panel is left by a click elsewhere or by scrolling, but not on Escape", async () => {
    api.notePhrases.mockImplementation(async () => [phrase("house")]);
    const target = await open("The house is near.");
    const mark = () => target.querySelector<HTMLElement>("mark.phrase-mark")!;
    mark().click();
    flushSync();
    write(meaningField(target), "casa");
    document.body.click();
    await settle();
    expect(api.setPhraseMeaning).toHaveBeenLastCalledWith(5, "house", "casa");

    api.setPhraseMeaning.mockClear();
    mark().click();
    flushSync();
    write(meaningField(target), "hogar");
    window.dispatchEvent(new Event("scroll"));
    await settle();
    expect(api.setPhraseMeaning).toHaveBeenLastCalledWith(5, "house", "hogar");

    api.setPhraseMeaning.mockClear();
    mark().click();
    flushSync();
    write(meaningField(target), "lost");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await settle();
    expect(api.setPhraseMeaning).not.toHaveBeenCalled();
  });

  describe("the list under the text", () => {
    const items = (target: HTMLElement) => [...target.querySelectorAll("details li")];

    it("lists the highlights one row each, with their notes and no groups", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("garden", "jardim"), phrase("house")]);
      const target = await open("The house and the garden.");
      const text = target.querySelector("details")!.textContent!;
      expect(text).toContain("Highlights: 2");
      expect(items(target).length).toBe(2);
      expect(items(target)[0].textContent).toContain("garden — jardim");
      expect(text).not.toContain("To learn");
    });

    it("marks a phrase that is no longer in the text, and removes it", async () => {
      const target = await open("no match here");
      expect(target.querySelector("details")!.textContent).toContain("Not in the text (1)");
      items(target)[0].querySelectorAll("button")[1].click();
      await settle();
      expect(api.setNotePhrases).toHaveBeenCalledWith(5, ["house"], false);
    });

    it("asks twice before removing a phrase that has a note", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "casa")]);
      const target = await open("The house is near.");
      const remove = () => items(target)[0].querySelectorAll<HTMLButtonElement>("button")[1];
      remove().click();
      flushSync();
      expect(api.setNotePhrases).not.toHaveBeenCalled();
      remove().click();
      await settle();
      expect(api.setNotePhrases).toHaveBeenCalledWith(5, ["house"], false);
    });
  });

  it("leaves a note without highlights as plain text, with no controls and no phrase lookup", async () => {
    api.noteHighlights.mockImplementation(async () => null);
    const target = await open("The house is near the house.");
    expect(target.querySelector("button, input, [role=region], [role=status], mark")).toBeNull();
    expect(target.textContent).toContain("The house is near the house.");
    expect(api.notePhrases).not.toHaveBeenCalled();
  });

  it("does not ask for the highlights setting when the screen already knows it", async () => {
    const plain = await open("no highlights here", null);
    expect(plain.querySelector("button, [role=region]")).toBeNull();
    const learning = await open("The house is here.", "en");
    expect(learning.querySelectorAll("mark.phrase-mark").length).toBe(1);
    expect(api.noteHighlights).not.toHaveBeenCalled();
  });

  it("works for a note with highlights and no language", async () => {
    const target = await open("The house is here.", "");
    expect(target.querySelector("[role=region]")).not.toBeNull();
    expect(target.querySelectorAll("mark.phrase-mark").length).toBe(1);
  });

  it("uses the language of the note to match", async () => {
    api.noteHighlights.mockImplementation(async () => "ja");
    api.notePhrases.mockImplementationOnce(async () => [phrase("学校")]);
    const target = await open("私は学校に行きます。");
    expect([...target.querySelectorAll("mark.phrase-mark")].map((m) => m.textContent)).toEqual(["学校"]);
  });

  describe("the color new highlights start in", () => {
    const control = (target: HTMLElement) => target.querySelector<HTMLElement>("button[aria-haspopup]")!;
    const pen = (target: HTMLElement) => target.querySelector<HTMLElement>("button[aria-pressed][aria-label=Highlighter]")!;
    const swatch = (target: HTMLElement, name: string) => target.querySelector<HTMLElement>(`[aria-labelledby=default-color-label] [aria-label="${name}"]`)!;
    const selectContents = (target: HTMLElement) => {
      const range = document.createRange();
      range.selectNodeContents(target.querySelector("[role=region] p")!);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
    };

    it("is chosen next to the note, kept on this computer, and starts as none", async () => {
      const target = await open("alpha beta");
      expect(defaultColor.value).toBe("");
      expect(target.querySelector("[aria-labelledby=default-color-label]")).toBeNull();
      control(target).click();
      flushSync();
      swatch(target, "Blue").click();
      flushSync();
      expect(defaultColor.value).toBe("blue");
      expect(localStorage.getItem(DEFAULT_COLOR_KEY)).toBe("blue");
      // The palette closes after a pick, and shows the chosen color when it is opened again.
      expect(target.querySelector("[aria-labelledby=default-color-label]")).toBeNull();
      expect(pen(target).querySelector(".hl-color.pen")!.getAttribute("data-color")).toBe("blue");
      control(target).click();
      flushSync();
      expect(swatch(target, "Blue").getAttribute("aria-checked")).toBe("true");
      swatch(target, "No color").click();
      flushSync();
      expect(localStorage.getItem(DEFAULT_COLOR_KEY)).toBeNull();
    });

    it("highlights the selection when the pen is pressed, in the chosen color", async () => {
      setDefaultColor("yellow");
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("alpha beta");
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
      finish();
      api.notePhrases.mockImplementation(async () => [phrase("alpha")]);
      pen(target).click();
      await settle();
      expect(api.addPhrasePlace).toHaveBeenCalledWith(5, "alpha", expect.objectContaining({ nth: 0 }));
      expect(api.setPhraseColors).toHaveBeenCalledWith(5, ["alpha"], "yellow");
      // With text selected the pen highlights; it does not turn the marker on.
      expect(pen(target).getAttribute("aria-pressed")).toBe("false");
    });

    it("turns the marker on with nothing selected, highlights each selection at once, and Escape turns it off", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("alpha beta");
      expect(pen(target).getAttribute("aria-pressed")).toBe("false");
      pen(target).click();
      flushSync();
      expect(pen(target).getAttribute("aria-pressed")).toBe("true");
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
      finish();
      await settle();
      // No toolbar: the selection was highlighted by finishing it.
      expect(api.addPhrasePlace).toHaveBeenCalledTimes(1);
      expect(toolbar(target)).toBeNull();
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      flushSync();
      expect(pen(target).getAttribute("aria-pressed")).toBe("false");
    });

    it("shows the toolbar as before when the marker is off", async () => {
      const target = await open("alpha beta");
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
      finish();
      expect(toolbar(target)).not.toBeNull();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
    });

    it("gives a new highlight the color, once it is stored", async () => {
      setDefaultColor("pink");
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("alpha beta");
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
      finish();
      api.notePhrases.mockImplementation(async () => [phrase("alpha")]);
      popupButton(target, 0).click();
      await settle();
      expect(api.addPhrasePlace).toHaveBeenCalledWith(5, "alpha", expect.objectContaining({ nth: 0 }));
      expect(api.setPhraseColors).toHaveBeenCalledWith(5, ["alpha"], "pink");
    });

    it("gives Highlight the color too, and leaves a highlight that is already there alone", async () => {
      setDefaultColor("green");
      api.notePhrases.mockImplementation(async () => []);
      const target = await open("alpha beta");
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
      finish();
      api.notePhrases.mockImplementation(async () => [phrase("alpha")]);
      popupButton(target, 0).click();
      await settle();
      expect(api.setPhraseColors).toHaveBeenCalledWith(5, ["alpha"], "green");
      // A highlight that already exists is only changed by choosing its color in its panel.
      api.setPhraseColors.mockClear();
      api.notePhrases.mockImplementation(async () => [phrase("beta")]);
      document.body.innerHTML = "";
      const again = await open("alpha beta");
      select(again.querySelector("mark.phrase-mark")!.firstChild!, 0, 4);
      finish();
      popupButton(again, 1).click();
      await settle();
      expect(api.setPhraseColors).not.toHaveBeenCalled();
    });

  });

  describe("a note with text that is not saved", () => {
    it("adds no highlights: no toolbar, no shortcut, no pen, and says to save first", async () => {
      api.notePhrases.mockImplementation(async () => []);
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source: "alpha beta", language: "en", locked: true } }));
      await settle();
      flushSync();
      select(target.querySelector("[role=region] p")!.firstChild!, 0, 5);
      finish();
      expect(toolbar(target)).toBeNull();
      expect(target.textContent).toContain("Save the note before changing highlights");
      press(target, "h");
      await settle();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
      expect(api.setNotePhrases).not.toHaveBeenCalled();
    });

    it("still lets a highlight that exists change its color, and hides what needs the text", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha beta")]);
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source: "alpha beta", language: "en", locked: true } }));
      await settle();
      flushSync();
      target.querySelector<HTMLElement>("mark.phrase-mark")!.click();
      flushSync();
      expect(named(target, "Blue")).toBeDefined();
      expect(toolbar(target)!.textContent).not.toContain("Split into words");
    });
  });

  describe("highlights that are no longer in the text", () => {
    const lostPlace = { nth: 5, before: "nothing like it", after: "nothing like it" };

    it("can be highlighted everywhere again when their text is still there, keeping the note", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "nota", [lostPlace])]);
      const target = await open("alpha beta alpha");
      expect(target.querySelectorAll("mark.phrase-mark").length).toBe(0);
      const button = [...target.querySelectorAll<HTMLElement>("details button")].find((b) => b.textContent?.includes("Highlight everywhere"))!;
      button.click();
      await settle();
      expect(api.setPhraseScope).toHaveBeenCalledWith(5, "alpha", null);
      // A highlight that matches nothing at all has nothing to recover.
      document.body.innerHTML = "";
      api.notePhrases.mockImplementation(async () => [phrase("zzz", "", [lostPlace])]);
      const none = await open("alpha beta");
      expect([...none.querySelectorAll("details button")].some((b) => b.textContent?.includes("Highlight everywhere"))).toBe(false);
    });

    it("are removed in bulk only when they have no note", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("one"), phrase("two"), phrase("kept", "nota")]);
      const target = await open("alpha beta");
      const button = [...target.querySelectorAll<HTMLElement>("details button")].find((b) => b.textContent?.includes("Remove those without a note"))!;
      button.click();
      await settle();
      expect(api.setNotePhrases).toHaveBeenCalledWith(5, ["one", "two"], false);
    });
  });

  describe("places found again with out-of-date surroundings", () => {
    const text = "alpha beta alpha gamma";
    // The second alpha, with the text after it stale: found by the text before it.
    const stale = { nth: 1, before: "alpha beta ", after: " old text " };

    it("are brought up to date quietly, once", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [stale])]);
      const target = await open(text);
      expect(target.querySelectorAll("mark.phrase-mark").length).toBe(1);
      expect(api.reanchorPlaces).toHaveBeenCalledTimes(1);
      const call = api.reanchorPlaces.mock.calls[0] as unknown[];
      expect(call[0]).toBe(5);
      expect((call[1] as { norm: string; old: unknown; new: { before: string; after: string } }[])[0]).toMatchObject({ norm: "alpha", old: stale, new: { before: "alpha beta ", after: " gamma " } });
    });

    it("cannot be recovered or removed in bulk from text that is not saved", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [{ nth: 5, before: "nothing like it", after: "nothing like it" }]), phrase("two")]);
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source: "alpha beta alpha", language: "en", locked: true } }));
      await settle();
      flushSync();
      const texts = [...target.querySelectorAll("details button")].map((b) => b.textContent ?? "");
      expect(texts.some((t) => t.includes("Highlight everywhere") || t.includes("Remove those without a note"))).toBe(false);
      expect(target.querySelector("details")!.textContent).toContain("Not in the text (2)");
    });

    it("are never written from text that is not saved", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [stale])]);
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source: text, language: "en", locked: true } }));
      await settle();
      flushSync();
      expect(target.querySelectorAll("mark.phrase-mark").length).toBe(1);
      expect(api.reanchorPlaces).not.toHaveBeenCalled();
    });
  });

  describe("renaming a highlight", () => {
    const renameField = (target: HTMLElement) => toolbar(target)!.querySelector<HTMLInputElement>("input[aria-label='New text for this highlight']")!;

    it("opens a field with the text, stores the new one and keeps the panel on the renamed highlight", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("colour", "nota")]);
      const target = await open("The colour is red.");
      target.querySelector<HTMLElement>("mark.phrase-mark")!.click();
      flushSync();
      named(target, "Rename highlight").click();
      flushSync();
      expect(renameField(target).value).toBe("colour");
      api.notePhrases.mockImplementation(async () => [phrase("color", "nota")]);
      write(renameField(target), "color");
      renameField(target).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      await settle();
      flushSync();
      expect(api.renamePhrase).toHaveBeenCalledWith(5, "colour", "color");
      // The field is closed and the panel is the renamed highlight's, with its note.
      expect(toolbar(target)).not.toBeNull();
      expect(renameField(target)).toBeNull();
      expect(meaningField(target).value).toBe("nota");
    });

    it("does nothing for the same text, and shows the refusal when the text is already highlighted", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha"), phrase("beta")]);
      const target = await open("alpha beta");
      target.querySelector<HTMLElement>("mark.phrase-mark")!.click();
      flushSync();
      named(target, "Rename highlight").click();
      flushSync();
      renameField(target).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      await settle();
      expect(api.renamePhrase).not.toHaveBeenCalled();
      // The same text only closes the field.
      expect(renameField(target)).toBeNull();
      named(target, "Rename highlight").click();
      flushSync();
      api.renamePhrase.mockImplementationOnce(async () => {
        throw { message: "a phrase with that text is already highlighted in this note", code: "rejected" };
      });
      write(renameField(target), "beta");
      renameField(target).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      await settle();
      flushSync();
      expect(target.querySelector("[role=alert]")!.textContent).toContain("A highlight with that text already exists");
    });
  });

  describe("removing the highlights in a selection", () => {
    const words = ["quick", "brown", "fox"];
    const text = "The quick brown fox jumps.";
    const selectAll = (target: HTMLElement) => {
      const range = document.createRange();
      range.selectNodeContents(target.querySelector("[role=region] p")!);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
    };
    const removeButton = (target: HTMLElement) => [...toolbar(target)!.querySelectorAll<HTMLButtonElement>("button")].find((b) => /Remove highlight|Confirm/.test(b.textContent ?? ""))!;
    const removed = (norm: string) => ({ norm, shown: norm, meaning: "", color: "", at: 1, places: [], whole: true });

    it("offers a button with the number of highlights fully inside the selection, and removes them in one call", async () => {
      api.notePhrases.mockImplementation(async () => [...words.map((w) => phrase(w)), phrase("jumps")]);
      const target = await open(text);
      const from = target.querySelector("[role=region] p")!;
      const range = document.createRange();
      range.setStart(from.childNodes[1].firstChild!, 0);
      range.setEnd(from.childNodes[5].firstChild!, 3);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
      const button = removeButton(target);
      expect(button.textContent).toContain("Remove highlights (3)");
      api.removeHighlights.mockImplementation(async () => words.map(removed));
      button.click();
      await settle();
      flushSync();
      expect(api.removeHighlights).toHaveBeenCalledWith(5, words.map((w) => ({ norm: w, place: null })));
      // The Undo bar says what went and puts it all back with one call.
      expect(target.textContent).toContain("Removed 3 highlights");
      const undoButton = [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!;
      undoButton.click();
      await settle();
      expect(api.restorePhrases).toHaveBeenCalledWith(5, words.map(removed));
      expect(target.textContent).not.toContain("Removed 3 highlights");
    });

    it("asks once before taking notes with it, and Delete does the same as the button", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick", "rápido"), phrase("brown")]);
      const target = await open(text);
      selectAll(target);
      press(target, "Delete");
      flushSync();
      expect(api.removeHighlights).not.toHaveBeenCalled();
      expect(removeButton(target).textContent).toContain("Confirm");
      expect(removeButton(target).title).toBe("Click again to remove 2 highlights and 1 notes");
      press(target, "Delete");
      await settle();
      expect(api.removeHighlights).toHaveBeenCalledTimes(1);
    });

    it("is offered for a selection too long to be a phrase, next to Highlight", async () => {
      const long = "alpha beta ".repeat(30).trim();
      api.notePhrases.mockImplementation(async () => [phrase("alpha"), phrase("beta")]);
      const target = await open(long);
      selectAll(target);
      const buttons = [...toolbar(target)!.querySelectorAll("button")].map((b) => b.textContent?.trim());
      expect(buttons).toEqual(["Highlight", "Remove highlights (2)"]);
    });

    it("is not offered when no highlight is in the selection, nor in text that is not saved", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("jumps")]);
      const target = await open(text);
      const p = target.querySelector("[role=region] p")!;
      select(p.firstChild!, 0, 9);
      finish();
      // "The quick" has no highlight: only the add buttons.
      expect([...toolbar(target)!.querySelectorAll("button")].map((b) => b.textContent?.trim())).toEqual(["Highlight", "Note"]);
      document.body.innerHTML = "";
      const locked = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target: locked, props: { itemId: 5, source: text, language: "en", locked: true } }));
      await settle();
      flushSync();
      selectAll(locked);
      expect(toolbar(locked)).toBeNull();
      press(locked, "Delete");
      await settle();
      expect(api.removeHighlights).not.toHaveBeenCalled();
    });

    it("says how many could not be put back", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick"), phrase("brown")]);
      api.removeHighlights.mockImplementation(async () => ["quick", "brown"].map(removed));
      api.restorePhrases.mockImplementation(async () => ({ restored: 1, skipped: 1 }));
      const target = await open(text);
      selectAll(target);
      removeButton(target).click();
      await settle();
      flushSync();
      [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!.click();
      await settle();
      flushSync();
      expect(target.textContent).toContain("1 could not be put back because the note changed.");
    });
  });

  describe("the eraser and Alt+click", () => {
    const text = "The quick brown fox jumps.";
    const gone = (norm: string) => ({ norm, shown: norm, meaning: "", color: "", at: 1, places: [], whole: true });
    const selectAll = (target: HTMLElement) => {
      const range = document.createRange();
      range.selectNodeContents(target.querySelector("[role=region] p")!);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
    };
    const toggle = (target: HTMLElement) => target.querySelector<HTMLElement>("button[aria-haspopup]")!;
    const eraserButton = (target: HTMLElement) => target.querySelector<HTMLButtonElement>('button[aria-label="Eraser"]')!;

    it("takes off the highlights in a selection at once, keeps those with a note, and goes off with Escape", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick"), phrase("brown", "marrom"), phrase("fox")]);
      api.removeHighlights.mockImplementation(async () => ["quick", "fox"].map(gone));
      const target = await open(text);
      // The eraser is a button of its own next to the pen, always in view.
      eraserButton(target).click();
      flushSync();
      const pen = eraserButton(target);
      expect(pen.getAttribute("aria-pressed")).toBe("true");
      selectAll(target);
      await settle();
      flushSync();
      // The one with a note stays; the others go, with no toolbar, and the Undo bar is there.
      expect(api.removeHighlights).toHaveBeenCalledWith(5, [{ norm: "quick", place: null }, { norm: "fox", place: null }]);
      expect(toolbar(target)).toBeNull();
      expect(target.textContent).toContain("1 with a note kept.");
      expect(target.textContent).toContain("Removed 2 highlights");
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      flushSync();
      expect(pen.getAttribute("aria-pressed")).toBe("false");
    });

    describe("erasing part of a highlight", () => {
      const sentence = "one two three four";
      const place = { nth: 0, before: "so then ", after: " and then more words" };
      const original = { norm: sentence, shown: sentence, meaning: "", color: "green", at: 1, places: [place], whole: true };
      const cutOpen = async (meaning = "", places = [place]) => {
        // After the press, the note holds the pieces that were stored, as the real core would say.
        api.notePhrases.mockImplementation(async () => [
          ...(api.removeHighlights.mock.calls.length > 0 ? [] : [phrase(sentence, meaning, places, "green")]),
          ...api.addPhrasePlace.mock.calls.map((c) => phrase((c as unknown[])[1] as string, "", [(c as unknown[])[2] as typeof place])),
        ]);
        const target = await open(`so then ${sentence} and then more words`);
        eraserButton(target).click();
        flushSync();
        return target;
      };
      const erase = async (target: HTMLElement, from: number, to: number) => {
        select(target.querySelector("mark.phrase-mark")!.firstChild!, from, to);
        finish();
        await settle();
        flushSync();
      };
      const added = () => api.addPhrasePlace.mock.calls.map((c) => (c as unknown[])[1]);
      afterEach(() => {
        api.addPhrasePlace.mockReset();
        api.addPhrasePlace.mockResolvedValue(undefined as never);
      });

      it("erasing the middle leaves the two sides as highlights of their own, in the same color", async () => {
        api.removeHighlights.mockImplementation(async () => [original]);
        const target = await cutOpen();
        await erase(target, 4, 7);
        expect(api.removeHighlights).toHaveBeenCalledWith(5, [{ norm: sentence, place }]);
        expect(added()).toEqual(["one", "three four"]);
        // The pieces take the color of what they were cut from.
        expect(api.setPhraseColors).toHaveBeenCalledWith(5, expect.arrayContaining(["one"]), "green");
        expect(target.textContent).toContain("Highlights trimmed: 1");
      });

      it("erasing the start or the end leaves one side only", async () => {
        api.removeHighlights.mockImplementation(async () => [original]);
        const target = await cutOpen();
        await erase(target, 0, 4);
        expect(added()).toEqual(["two three four"]);
      });

      it("erasing a whole word at the edge does not leave punctuation or empty pieces", async () => {
        api.removeHighlights.mockImplementation(async () => [original]);
        const target = await cutOpen();
        await erase(target, 0, 3);
        expect(added()).toEqual(["two three four"]);
      });

      it("carries the note to the longer piece", async () => {
        api.removeHighlights.mockImplementation(async () => [{ ...original, meaning: "a note" }]);
        const target = await cutOpen("a note");
        await erase(target, 4, 7);
        expect(api.setPhraseMeaning).toHaveBeenCalledWith(5, "three four", "a note");
        expect(target.textContent).toContain("Highlights trimmed");
      });

      it("keeps a highlight that applies everywhere, and says to switch it to one place", async () => {
        const target = await cutOpen("", []);
        await erase(target, 4, 7);
        expect(api.removeHighlights).not.toHaveBeenCalled();
        expect(target.textContent).toContain("apply everywhere and were kept");
      });

      it("Undo takes the pieces off and puts the original back", async () => {
        api.removeHighlights.mockImplementation(async () => [original]);
        const target = await cutOpen();
        await erase(target, 4, 7);
        api.removeHighlights.mockClear();
        api.removeHighlights.mockImplementation(async () => []);
        [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!.click();
        await settle();
        expect(api.removeHighlights).toHaveBeenCalledTimes(1);
        expect(api.restorePhrases).toHaveBeenCalledWith(5, [original]);
      });

      it("is all or none: a refusal while adding a piece puts the original back", async () => {
        api.removeHighlights.mockImplementation(async () => [original]);
        let calls = 0;
        api.addPhrasePlace.mockImplementation(async () => {
          if (++calls === 2) throw { code: "limit", message: "too many" };
        });
        const target = await cutOpen();
        await erase(target, 4, 7);
        expect(api.restorePhrases).toHaveBeenCalledWith(5, [original]);
        expect(target.querySelector("[role=alert]")).not.toBeNull();
      });
    });

    it("is never on together with the marker", async () => {
      const target = await open(text);
      const pen = target.querySelector<HTMLElement>('button[aria-label="Highlighter"], button[aria-pressed]')!;
      pen.click();
      flushSync();
      expect([defaultColor.marker, defaultColor.eraser]).toEqual([true, false]);
      eraserButton(target).click();
      flushSync();
      expect([defaultColor.marker, defaultColor.eraser]).toEqual([false, true]);
      // The pen turns the marker on again, and the eraser goes off.
      pen.click();
      flushSync();
      expect([defaultColor.marker, defaultColor.eraser]).toEqual([true, false]);
    });

    it("Alt+click takes off one highlight with no panel, and asks first when its note would go", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick"), phrase("brown", "marrom")]);
      api.removeHighlights.mockImplementation(async () => [gone("quick")]);
      const target = await open(text);
      const [quick] = [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")];
      quick.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
      await settle();
      flushSync();
      expect(api.removeHighlights).toHaveBeenCalledWith(5, [{ norm: "quick", place: null }]);
      expect(toolbar(target)).toBeNull();
      expect(target.textContent).toContain("Removed 1 highlight");
      api.removeHighlights.mockClear();
      // The page was drawn again: the mark is a new one.
      const brownNow = [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")].find((m) => m.dataset.phrase === "brown")!;
      brownNow.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
      await settle();
      flushSync();
      // Its note would be lost: the panel opens with the confirmation ready, and nothing is removed yet.
      expect(api.removeHighlights).not.toHaveBeenCalled();
      expect(toolbar(target)!.textContent).toContain("Confirm");
    });

    it("Alt+click leaves text that is not saved alone", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick")]);
      const target = document.body.appendChild(document.createElement("div"));
      mounted.push(mount(NotePhrases, { target, props: { itemId: 5, source: text, language: "en", locked: true } }));
      await settle();
      flushSync();
      target.querySelector<HTMLElement>("mark.phrase-mark")!.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
      await settle();
      expect(api.removeHighlights).not.toHaveBeenCalled();
    });
  });

  describe("a selection that runs past the text of the note", () => {
    it("still offers the buttons, as a triple click on the last line does (it ends where the next thing starts)", async () => {
      const target = await open("first line\n\nthe last line");
      const paragraphs = target.querySelectorAll("[role=region] p");
      const last = paragraphs[paragraphs.length - 1];
      const range = document.createRange();
      range.setStart(last.firstChild!, 0);
      // The end is outside the note: the start of the next element after the whole note.
      range.setEnd(target, target.childNodes.length);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
      expect(toolbar(target)).not.toBeNull();
      // The selection itself is cut back to the note, so nothing beyond it is painted as selected.
      const kept = window.getSelection()!.getRangeAt(0);
      expect(target.querySelector("[role=region]")!.contains(kept.endContainer)).toBe(true);
      popupButton(target, 0).click();
      await settle();
      // The phrase is the line, not what lies beyond it.
      expect(api.addPhrasePlace).toHaveBeenCalledTimes(1);
      expect((api.addPhrasePlace.mock.calls[0] as unknown[])[1]).toBe("the last line");
    });

    it("is pulled back to the note as soon as it changes, not only when the mouse is let go", async () => {
      const target = await open("first line\n\nthe last line");
      const paragraphs = target.querySelectorAll("[role=region] p");
      const last = paragraphs[paragraphs.length - 1];
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.setBaseAndExtent(last.firstChild!, 0, target, target.childNodes.length);
      document.dispatchEvent(new Event("selectionchange"));
      flushSync();
      const region = target.querySelector("[role=region]")!;
      expect(region.contains(chosen.focusNode)).toBe(true);
      expect(region.contains(chosen.anchorNode)).toBe(true);
      expect(chosen.toString()).toContain("the last line");
    });

    it("also works when the selection starts before the note", async () => {
      const target = await open("first line\n\nthe last line");
      const range = document.createRange();
      range.setStart(target, 0);
      range.setEnd(target.querySelector("[role=region] p")!.firstChild!, 5);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
      expect(toolbar(target)).not.toBeNull();
    });

    it("offers nothing for a selection that has none of the note's text", async () => {
      const target = await open("a line");
      const outside = target.appendChild(document.createElement("p"));
      outside.textContent = "somewhere else";
      select(outside.firstChild!, 0, 9);
      finish();
      expect(toolbar(target)).toBeNull();
    });
  });

  describe("what the review of removing many found", () => {
    const text = "The quick brown fox jumps.";
    const gone = (norm: string) => ({ norm, shown: norm, meaning: "", color: "", at: 1, places: [], whole: true });
    const selectAll = (target: HTMLElement) => {
      const range = document.createRange();
      range.selectNodeContents(target.querySelector("[role=region] p")!);
      const chosen = window.getSelection()!;
      chosen.removeAllRanges();
      chosen.addRange(range);
      finish();
    };

    it("Alt+click closes an open panel, whose place index the removal would make wrong", async () => {
      const whole = "bus x bus y\n";
      const a = { nth: 0, ...contextAround(whole, 0, 3) };
      const b = { nth: 1, ...contextAround(whole, 6, 9) };
      api.notePhrases.mockImplementation(async () => [phrase("bus", "", [a, b])]);
      api.removeHighlights.mockImplementation(async () => [{ ...gone("bus"), whole: false, places: [a] }]);
      const target = await open("bus x bus y");
      const [first, second] = [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")];
      second.click();
      flushSync();
      expect(toolbar(target)).not.toBeNull();
      first.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
      await settle();
      flushSync();
      expect(toolbar(target)).toBeNull();
    });

    it("Shift-click with a start row that is hidden only changes the row clicked", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha"), phrase("beta"), phrase("gamma")]);
      const target = await open("alpha beta gamma");
      const boxes = () => [...target.querySelectorAll<HTMLInputElement>("details li input[type=checkbox]")];
      boxes()[0].click();
      boxes()[1].click();
      flushSync();
      const filterField = target.querySelector<HTMLInputElement>("details input[type=search]")!;
      filterField.value = "alpha";
      filterField.dispatchEvent(new Event("input", { bubbles: true }));
      flushSync();
      // "beta" was the last ticked and is hidden: Shift-click on "alpha" unticks just "alpha".
      boxes()[0].dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true }));
      flushSync();
      expect(boxes()[0].checked).toBe(false);
      filterField.value = "";
      filterField.dispatchEvent(new Event("input", { bubbles: true }));
      flushSync();
      expect(boxes().map((c) => c.checked)).toEqual([false, true, false]);
    });

    it("Delete confirms when notes would go: letting go of the key does not withdraw it", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick", "rápido"), phrase("brown")]);
      const target = await open(text);
      selectAll(target);
      press(target, "Delete");
      flushSync();
      target.querySelector("[role=region]")!.dispatchEvent(new KeyboardEvent("keyup", { key: "Delete", bubbles: true }));
      document.dispatchEvent(new KeyboardEvent("keyup", { key: "Delete", bubbles: true }));
      flushSync();
      expect(toolbar(target)!.textContent).toContain("Confirm");
      press(target, "Delete");
      await settle();
      expect(api.removeHighlights).toHaveBeenCalledTimes(1);
    });

    it("keeps the Undo of the last removal when a second press removes nothing, and when a restore is refused", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("quick"), phrase("brown")]);
      api.removeHighlights.mockImplementationOnce(async () => ["quick", "brown"].map(gone));
      const target = await open(text);
      selectAll(target);
      [...toolbar(target)!.querySelectorAll<HTMLButtonElement>("button")].find((b) => /Remove highlights/.test(b.textContent ?? ""))!.click();
      await settle();
      flushSync();
      expect(target.textContent).toContain("Removed 2 highlights");
      // The same targets again remove nothing: the Undo of the first removal stays.
      api.removeHighlights.mockImplementationOnce(async () => []);
      selectAll(target);
      [...toolbar(target)!.querySelectorAll<HTMLButtonElement>("button")].find((b) => /Remove highlights/.test(b.textContent ?? ""))!.click();
      await settle();
      flushSync();
      expect(target.textContent).toContain("Removed 2 highlights");
      // A restore that is refused keeps the snapshot, so it can be tried again.
      api.restorePhrases.mockImplementationOnce(async () => {
        throw { message: "a note can keep at most 2000 phrases", code: "rejected" };
      });
      const undoButton = () => [...target.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === "Undo")!;
      undoButton().click();
      await settle();
      flushSync();
      expect(undoButton()).toBeDefined();
    });
  });

  describe("several highlights at once from the list", () => {
    const list = ["alpha", "beta", "gamma", "delta"];
    const rows = (target: HTMLElement) => [...target.querySelectorAll<HTMLInputElement>("details li input[type=checkbox]")];
    const header = (target: HTMLElement) => target.querySelector<HTMLElement>("details")!;
    const removeSelected = (target: HTMLElement) => [...header(target).querySelectorAll<HTMLButtonElement>("button")].find((b) => /Remove selected|Confirm/.test(b.textContent ?? ""));
    const gone = (norm: string) => ({ norm, shown: norm, meaning: "", color: "", at: 1, places: [], whole: true });

    it("ticks rows, a range with Shift, and all of them, and removes what is ticked with an Undo", async () => {
      api.notePhrases.mockImplementation(async () => list.map((w) => phrase(w)));
      const target = await open("alpha beta gamma delta");
      expect(removeSelected(target)).toBeUndefined();
      rows(target)[0].click();
      rows(target)[2].dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true }));
      flushSync();
      expect(rows(target).map((r) => r.checked)).toEqual([true, true, true, false]);
      expect(removeSelected(target)!.textContent).toContain("Remove selected (3)");
      api.removeHighlights.mockImplementation(async () => ["alpha", "beta", "gamma"].map(gone));
      removeSelected(target)!.click();
      await settle();
      flushSync();
      expect(api.removeHighlights).toHaveBeenCalledWith(5, ["alpha", "beta", "gamma"].map((norm) => ({ norm, place: null })));
      expect(target.textContent).toContain("Removed 3 highlights");
      // Select all ticks every row that is shown.
      const all = header(target).querySelector<HTMLInputElement>("label input[type=checkbox]")!;
      all.click();
      flushSync();
      expect(rows(target).every((r) => r.checked)).toBe(true);
    });

    it("narrows the list with the filter, and Select all then means the rows that are shown", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha"), phrase("beta", "um bicho"), phrase("gamma")]);
      const target = await open("alpha beta gamma");
      const filterField = header(target).querySelector<HTMLInputElement>("input[type=search]")!;
      filterField.value = "bicho";
      filterField.dispatchEvent(new Event("input", { bubbles: true }));
      flushSync();
      expect(rows(target).length).toBe(1);
      header(target).querySelector<HTMLInputElement>("label input[type=checkbox]")!.click();
      flushSync();
      expect(removeSelected(target)!.textContent).toContain("Remove selected (1)");
    });

    it("asks once before taking notes with it", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "nota"), phrase("beta")]);
      const target = await open("alpha beta");
      rows(target).forEach((r) => r.click());
      flushSync();
      removeSelected(target)!.click();
      flushSync();
      expect(api.removeHighlights).not.toHaveBeenCalled();
      expect(removeSelected(target)!.textContent).toContain("Confirm");
      removeSelected(target)!.click();
      await settle();
      expect(api.removeHighlights).toHaveBeenCalledTimes(1);
    });
  });

  describe("a row of the list", () => {
    it("opens the panel of its highlight, even one that shows nowhere on the page", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("gone", "nota")]);
      const target = await open("nothing here");
      expect(target.querySelectorAll("mark.phrase-mark").length).toBe(0);
      target.querySelector<HTMLElement>("details li button[title='Open the highlight']")!.click();
      flushSync();
      expect(meaningField(target).value).toBe("nota");
      // There is no place on the page to work on: Where and Split are not offered.
      expect(toolbar(target)!.textContent).not.toContain("Where");
    });
  });

  describe("highlights that overlap", () => {
    const marksOf = (target: HTMLElement) => [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")];

    it("shows the smaller highlight on top, opens the panel of the piece that was clicked, and knows the whole stretch", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("new york", "", [], "pink"), phrase("york", "", [], "blue")]);
      const target = await open("I live in New York today");
      const [rest, small] = marksOf(target);
      expect([rest.textContent, small.textContent]).toEqual(["New ", "York"]);
      expect(Number(rest.dataset.to) - Number(rest.dataset.from)).toBe(8);
      small.click();
      flushSync();
      expect(named(target, "Blue").getAttribute("aria-checked")).toBe("true");
      rest.click();
      flushSync();
      expect(named(target, "Pink").getAttribute("aria-checked")).toBe("true");
    });

    it("lists a highlight that another one covers completely as covered, not as missing from the text", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("bus", "", [{ nth: 0, before: "a big ", after: " stop " }]), phrase("big bus stop", "", [{ nth: 0, before: "a ", after: " " }])]);
      const target = await open("a big bus stop");
      expect(marksOf(target).map((m) => m.dataset.phrase)).toEqual(["big bus stop"]);
      const text = target.querySelector("details")!.textContent!;
      expect(text).toContain("covered by “big bus stop”");
      expect(text).not.toContain("not in the text");
    });
  });

  describe("splitting a highlight into words", () => {
    const splitButton = (target: HTMLElement) => [...toolbar(target)!.querySelectorAll("button")].find((b) => b.textContent?.includes("Split into words") || b.textContent?.includes("Click again to split"));
    const open1 = async (source: string, list: ReturnType<typeof phrase>[]) => {
      api.notePhrases.mockImplementation(async () => list);
      const target = await open(source);
      target.querySelector<HTMLElement>("mark.phrase-mark")!.click();
      flushSync();
      return target;
    };

    it("is offered in the panel of a highlight of two or more words, not of one word", async () => {
      const many = await open1("The quick brown fox.", [phrase("quick brown")]);
      expect(splitButton(many)).toBeDefined();
      document.body.innerHTML = "";
      const one = await open1("The quick brown fox.", [phrase("quick")]);
      expect(splitButton(one)).toBeUndefined();
    });

    it("replaces the highlight by one per word with its color, the phrase last", async () => {
      const list = [phrase("quick brown", "", [], "pink")];
      const target = await open1("The quick brown fox.", list);
      api.notePhrases.mockImplementation(async () => [phrase("quick"), phrase("brown"), ...list]);
      splitButton(target)!.click();
      await settle();
      expect(api.setNotePhrases.mock.calls.map((c) => [(c as unknown[])[1], (c as unknown[])[2]])).toEqual([
        [["quick", "brown"], true],
        [["quick brown"], false],
      ]);
      expect(api.setPhraseColors).toHaveBeenCalledWith(5, ["quick", "brown"], "pink");
      expect(target.textContent).toContain("Split into 2 words");
    });

    it("splits a highlight made in one place only inside that place, and takes only that place off the phrase", async () => {
      const second = { nth: 1, before: "alpha beta ", after: " " };
      const list = [phrase("alpha beta", "nota", [{ nth: 0, before: "", after: " alpha beta " }, second], "pink")];
      api.notePhrases.mockImplementation(async () => list);
      const again = await open("alpha beta alpha beta");
      // The second mark is the one that is split: the phrase keeps its first place and its note.
      [...again.querySelectorAll<HTMLElement>("mark.phrase-mark")][1].click();
      flushSync();
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [{ nth: 1, before: "alpha beta ", after: " beta " }]), phrase("beta", "", [{ nth: 1, before: "alpha beta alpha ", after: " " }]), ...list]);
      splitButton(again)!.click();
      await settle();
      // Each word is stored at its own place, never everywhere; the phrase is not removed as a whole.
      expect(api.setNotePhrases).not.toHaveBeenCalled();
      const added = api.addPhrasePlace.mock.calls.map((c) => [(c as unknown[])[1], ((c as unknown[])[2] as { nth: number }).nth]);
      expect(added).toEqual([["alpha", 1], ["beta", 1]]);
      expect(api.setPhraseColors).toHaveBeenCalledWith(5, ["alpha", "beta"], "pink");
      expect(api.removePhrasePlace).toHaveBeenCalledWith(5, "alpha beta", second);
    });

    it("keeps words that are already highlighted, and asks twice when the phrase has a note", async () => {
      const list = [phrase("quick brown", "rápido", []), phrase("brown")];
      const target = await open1("The quick brown fox.", list);
      splitButton(target)!.click();
      flushSync();
      expect(api.setNotePhrases).not.toHaveBeenCalled();
      expect(splitButton(target)!.textContent).toContain("its note will be lost");
      splitButton(target)!.click();
      await settle();
      // Only the word that was not highlighted is added.
      expect((api.setNotePhrases.mock.calls[0] as unknown[]).slice(1)).toEqual([["quick"], true]);
      expect((api.setNotePhrases.mock.calls[1] as unknown[]).slice(1)).toEqual([["quick brown"], false]);
    });
  });

  describe("highlight colors", () => {
    const firstMark = (target: HTMLElement) => target.querySelector<HTMLElement>("mark.phrase-mark")!;
    const swatches = (target: HTMLElement) => [...toolbar(target)!.querySelectorAll<HTMLElement>("[aria-labelledby=phrase-color-label] [role=radio]")];

    it("shows a small icon on a highlight that has a note, and on none that has not", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "casa"), phrase("near")]);
      const target = await open("The house is near.");
      const [house, near] = [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")];
      expect(house.dataset.note).toBeDefined();
      expect(near.dataset.note).toBeUndefined();
      expect(house.dataset.noteText).toBe("casa");
      expect(near.dataset.noteText).toBeUndefined();
    });

    it("shows the note in a card when the mouse is over the highlight, and hides it when the mouse leaves or the page moves", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "casa"), phrase("near")]);
      const target = await open("The house is near.");
      const [house, near] = [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")];
      const card = () => target.querySelector("[role=tooltip]");
      near.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
      await new Promise((resolve) => setTimeout(resolve, 150));
      flushSync();
      // A highlight with no note has no card.
      expect(card()).toBeNull();
      house.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
      // A short wait, not a long one.
      await new Promise((resolve) => setTimeout(resolve, 150));
      flushSync();
      // The card says it is a note, then shows the text of the note.
      expect(card()!.textContent).toContain("Note");
      expect(card()!.querySelector(".phrase-tip-text")!.textContent).toBe("casa");
      house.dispatchEvent(new MouseEvent("mouseout", { bubbles: true, relatedTarget: target }));
      flushSync();
      expect(card()).toBeNull();
      // Leaving before the wait is over shows nothing; a click on the highlight hides the card for its panel.
      house.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
      house.dispatchEvent(new MouseEvent("mouseout", { bubbles: true, relatedTarget: target }));
      await new Promise((resolve) => setTimeout(resolve, 150));
      flushSync();
      expect(card()).toBeNull();
      house.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
      await new Promise((resolve) => setTimeout(resolve, 150));
      flushSync();
      expect(card()).not.toBeNull();
      house.click();
      flushSync();
      expect(card()).toBeNull();
    });

    it("draws a colored highlight in its color and shows a dot in the list", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "", [], "pink")]);
      const target = await open("The house is near.");
      expect(firstMark(target).dataset.color).toBe("pink");
      expect(target.querySelector("details li .hl-color.dot")!.getAttribute("aria-label")).toBe("Pink");
    });

    it("offers none and six colors in the panel, with the current one checked, and stores a choice", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house", "", [], "green")]);
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      const choices = swatches(target);
      expect(choices.map((b) => b.getAttribute("aria-label"))).toEqual(["No color", "Yellow", "Green", "Blue", "Pink", "Orange", "Purple"]);
      expect(choices.filter((b) => b.getAttribute("aria-checked") === "true").map((b) => b.getAttribute("aria-label"))).toEqual(["Green"]);
      choices[3].click();
      await settle();
      expect(api.setPhraseColor).toHaveBeenCalledWith(5, "house", "blue");
      // Choosing the color it already has changes nothing; none clears it.
      api.setPhraseColor.mockClear();
      swatches(target)[2].click();
      await settle();
      expect(api.setPhraseColor).not.toHaveBeenCalled();
      swatches(target)[0].click();
      await settle();
      expect(api.setPhraseColor).toHaveBeenCalledWith(5, "house", "");
    });

    it("moves the color with the arrow keys", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("house")]);
      const target = await open("The house is near.");
      firstMark(target).click();
      flushSync();
      toolbar(target)!.querySelector("[aria-labelledby=phrase-color-label]")!.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
      await settle();
      expect(api.setPhraseColor).toHaveBeenCalledWith(5, "house", "yellow");
    });
  });

  describe("phrases marked in one place only", () => {
    const text = "alpha beta alpha";
    // The second `alpha`, as the interface stores its surroundings.
    const second = { nth: 1, before: "alpha beta ", after: " " };
    const firstMark = (target: HTMLElement) => target.querySelector<HTMLElement>("mark.phrase-mark")!;
    const items = (target: HTMLElement) => [...target.querySelectorAll("details li")];

    it("draws only the stored place, and says how many places the list row has", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [second])]);
      const target = await open(text);
      const marks = [...target.querySelectorAll("mark.phrase-mark")];
      expect(marks.length).toBe(1);
      expect(marks[0].previousSibling?.textContent).toBe("alpha beta ");
      expect(target.querySelector("details li")!.textContent).toContain("1 place");
    });

    it("keeps the highlight of a place when Highlight is chosen on it, and adds a place on another copy", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [second])]);
      const target = await open(text);
      select(firstMark(target).firstChild!, 0, 5);
      finish();
      popupButton(target, 0).click();
      await settle();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
      // The first copy is not marked: choosing Highlight there adds its place, keeping the status.
      const p = target.querySelector("[role=region] p")!;
      select(p.firstChild!, 0, 5);
      finish();
      expect(popupButton(target, 0).getAttribute("aria-pressed")).toBe("false");
      popupButton(target, 0).click();
      await settle();
      expect(api.addPhrasePlace).toHaveBeenCalledWith(5, "alpha", { nth: 0, before: "", after: " beta alpha " });
    });

    it("shows Where in the panel, and switches to everywhere and back to one place", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [second])]);
      const target = await open(text);
      firstMark(target).click();
      flushSync();
      const group = target.querySelector("[aria-labelledby=phrase-where-label]")!;
      expect(group.querySelector("[aria-checked=true]")!.textContent).toContain("This place");
      expect(group.textContent).toContain("Everywhere (2)");
      named(target, "Everywhere").click();
      await settle();
      expect(api.setPhraseScope).toHaveBeenCalledWith(5, "alpha", null);
      // Back to one place, from a phrase that is now marked everywhere.
      api.notePhrases.mockImplementation(async () => [phrase("alpha")]);
      document.body.innerHTML = "";
      const again = await open(text);
      [...again.querySelectorAll<HTMLElement>("mark.phrase-mark")][1].click();
      flushSync();
      named(again, "This place").click();
      await settle();
      expect(api.setPhraseScope).toHaveBeenLastCalledWith(5, "alpha", { nth: 1, before: "alpha beta ", after: " " });
    });

    it("removes only the clicked place from the panel, and the whole phrase from the list", async () => {
      const first = { nth: 0, before: "", after: " beta alpha " };
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "nota", [first, second])]);
      const target = await open(text);
      expect(target.querySelectorAll("mark.phrase-mark").length).toBe(2);
      [...target.querySelectorAll<HTMLElement>("mark.phrase-mark")][1].click();
      flushSync();
      named(target, "Remove highlight").click();
      await settle();
      expect(api.removePhrasePlace).toHaveBeenCalledWith(5, "alpha", second);
      expect(api.setNotePhrases).not.toHaveBeenCalled();
      // The list removes the phrase with all its places.
      items(target)[0].querySelectorAll("button")[1].click();
      flushSync();
      items(target)[0].querySelectorAll("button")[1].click();
      await settle();
      expect(api.setNotePhrases).toHaveBeenCalledWith(5, ["alpha"], false);
    });

    it("sees a mark when the selection starts at its edge", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [second])]);
      const target = await open(text);
      const mark = firstMark(target);
      // From the end of the text before the mark, through the mark.
      const range = document.createRange();
      range.setStart(mark.previousSibling!, (mark.previousSibling as Text).data.length);
      range.setEnd(mark.firstChild!, 5);
      const sel = window.getSelection()!;
      sel.removeAllRanges();
      sel.addRange(range);
      finish();
      // Highlight is on, so the selection is the highlighted place, and Highlight changes nothing.
      popupButton(target, 0).click();
      await settle();
      expect(api.addPhrasePlace).not.toHaveBeenCalled();
    });

    it("never removes the whole phrase when its place is not there any more", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "nota", [second])]);
      const target = await open(text);
      firstMark(target).click();
      flushSync();
      // The stored places changed under the panel: the mark's place index is past the end.
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "nota", [])]);
      named(target, "Remove highlight").click();
      flushSync();
      named(target, "Confirm").click();
      await settle();
      expect(api.removePhrasePlace).toHaveBeenCalledTimes(1);
      expect(api.setNotePhrases).not.toHaveBeenCalled();
    });

    it("does not show Where for text that occurs once", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("beta")]);
      const target = await open(text);
      firstMark(target).click();
      flushSync();
      expect(target.querySelector("[aria-labelledby=phrase-where-label]")).toBeNull();
    });

    it("lists a phrase whose places were all lost as not in the text", async () => {
      api.notePhrases.mockImplementation(async () => [phrase("alpha", "", [{ nth: 5, before: "x", after: "y" }])]);
      const target = await open(text);
      expect(target.querySelectorAll("mark.phrase-mark").length).toBe(0);
      expect(target.querySelector("details")!.textContent).toContain("Not in the text (1)");
    });
  });
});
