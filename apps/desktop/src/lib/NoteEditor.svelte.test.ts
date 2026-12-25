// @vitest-environment jsdom
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const createNote = vi.fn(async () => 1);
const updateNote = vi.fn(async (_id: number, revision: number, ..._rest: unknown[]) => revision + 1);
const setHighlightNotes = vi.fn(async (_id: number, _notes: unknown[]) => {});
vi.mock("./context", () => ({
  useApi: () => ({
    createNote,
    updateNote,
    highlightNotes: async () => [],
    setHighlightNotes,
    setNotePhrases: vi.fn(),
  }),
}));

import NoteEditor from "./NoteEditor.svelte";
import { unsaved } from "./unsaved.svelte";
import { NOTE_VIEW_KEY } from "./noteView";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  localStorage.clear();
  createNote.mockClear();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

type Note = { id: number; revision: number; title: string; body: string; tags: string[] };

function open(note: Note | null = null, close = () => {}) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(NoteEditor, { target, props: { topic: 7, note, close } }));
  return target;
}

const tab = (target: HTMLElement, id: string) => target.querySelector<HTMLButtonElement>(`[id^="note-tab-"][id$="-${id}"]`)!;
const hidden = (target: HTMLElement, id: string) => {
  const { classList } = target.querySelector(`[id^="note-panel-"][id$="-${id}"]`)!;
  return classList.contains("hidden") || classList.contains("invisible");
};

describe("note editor", () => {
  it("saves an untitled note with a title made from its body", async () => {
    const closed = vi.fn();
    const target = open(null, closed);
    await settle();
    const view = EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;
    view.dispatch({ changes: { from: 0, insert: "## Chain rule\nmore" } });
    target.querySelector<HTMLButtonElement>(".btn-primary")!.click();
    await settle();
    expect(createNote).toHaveBeenCalledWith(7, "Chain rule", "## Chain rule\nmore", []);
    expect(closed).toHaveBeenCalledWith(true);
  });

  it("keeps a title that was typed", async () => {
    const target = open();
    await settle();
    const field = target.querySelector<HTMLInputElement>("input.field")!;
    field.value = "Mine";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!.dispatch({ changes: { from: 0, insert: "body" } });
    target.querySelector<HTMLButtonElement>(".btn-primary")!.click();
    await settle();
    expect(createNote).toHaveBeenCalledWith(7, "Mine", "body", []);
  });

  it("counts a tag typed and not added as unsaved, and saves it with the keyboard", async () => {
    const target = open({ id: 1, revision: 1, title: "t", body: "b", tags: ["old"] });
    await settle();
    const box = target.querySelector<HTMLInputElement>("[role=group] input")!;
    const type = (text: string) => {
      box.value = text;
      box.dispatchEvent(new Event("input", { bubbles: true }));
      flushSync();
    };
    type("typed");
    expect(unsaved.dirty).toBe(true);
    type(" ");
    expect(unsaved.dirty).toBe(false);
    // A tag the note has already adds nothing, so it must not hold up quitting.
    type("old");
    expect(unsaved.dirty).toBe(false);
    type("typed");
    box.dispatchEvent(new KeyboardEvent("keydown", { key: "s", [navigator.platform.startsWith("Mac") ? "metaKey" : "ctrlKey"]: true, bubbles: true, cancelable: true }));
    await settle();
    expect(updateNote).toHaveBeenLastCalledWith(1, 1, "t", "b", ["old", "typed"]);
  });

  it("shows what the title will be as its placeholder", async () => {
    const target = open({ id: 1, revision: 1, title: "", body: "# Limits\nx", tags: [] });
    await settle();
    expect(target.querySelector<HTMLInputElement>("input.field")!.placeholder).toBe("Limits");
  });

  it("shows the editor or the preview, one at a time, and remembers the choice", async () => {
    const target = open({ id: 1, revision: 1, title: "t", body: "**bold**", tags: [] });
    await settle();
    expect(hidden(target, "edit")).toBe(false);
    expect(hidden(target, "preview")).toBe(true);

    tab(target, "preview").click();
    flushSync();
    expect(hidden(target, "edit")).toBe(true);
    expect(hidden(target, "preview")).toBe(false);
    expect(target.querySelector("[id$=-preview] strong")?.textContent).toBe("bold");
    expect(localStorage.getItem(NOTE_VIEW_KEY)).toBe("preview");

    tab(target, "edit").click();
    flushSync();
    expect(target.querySelector(".cm-content")?.textContent).toBe("**bold**");
  });

  it("has one switch over both views, moved with the arrow keys", async () => {
    const target = open({ id: 1, revision: 1, title: "t", body: "b", tags: [] });
    await settle();
    const lists = target.querySelectorAll("[role=tablist]");
    expect(lists).toHaveLength(1);
    expect(lists[0].parentElement!.querySelectorAll(":scope > [role=tabpanel]")).toHaveLength(2);
    const press = async (key: string, now: string) => {
      document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      await settle();
      expect(document.activeElement, key).toBe(tab(target, now));
      expect(tab(target, now).getAttribute("aria-selected"), key).toBe("true");
      expect(hidden(target, now), key).toBe(false);
    };
    tab(target, "edit").focus();
    for (const [key, now] of [["ArrowDown", "preview"], ["ArrowUp", "edit"], ["ArrowRight", "preview"], ["ArrowLeft", "edit"], ["End", "preview"], ["Home", "edit"]]) await press(key, now);
  });

  it("names each view, and keeps the place of the formatting buttons in the preview", async () => {
    const target = open();
    await settle();
    for (const id of ["edit", "preview"]) {
      expect(tab(target, id).getAttribute("aria-label")).toBeTruthy();
      expect(tab(target, id).title).toBe(tab(target, id).getAttribute("aria-label"));
    }
    tab(target, "preview").click();
    flushSync();
    // Gone from the page, the row would move the switch under the pointer.
    const bar = target.querySelector("[role=toolbar]")!;
    expect(bar.classList.contains("invisible")).toBe(true);
    expect(bar.classList.contains("hidden")).toBe(false);
  });

  it("shows code blocks in the preview without Run or any other tool", async () => {
    localStorage.setItem(NOTE_VIEW_KEY, "preview");
    const target = open({ id: 1, revision: 1, title: "t", body: "```lua\nprint(1)\n```", tags: [] });
    await settle();
    expect(target.querySelector("[id$=-preview] pre")?.textContent).toBe("print(1)\n");
    expect(target.querySelector("[data-note-ui]")).toBeNull();
  });

  it("opens on the remembered view", async () => {
    localStorage.setItem(NOTE_VIEW_KEY, "preview");
    const target = open();
    await settle();
    expect(hidden(target, "preview")).toBe(false);
  });
  describe("highlights", () => {
    const saved: Note = { id: 4, revision: 1, title: "T", body: "b", tags: [] };

    /** Selects `text` in the preview and gives it the status "To learn", as the reader would. */
    function study(target: HTMLElement, text: string) {
      const box = target.querySelector("[role=region]")!;
      const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const at = (n as Text).data.indexOf(text);
        if (at < 0) continue;
        const range = document.createRange();
        range.setStart(n, at);
        range.setEnd(n, at + text.length);
        window.getSelection()!.removeAllRanges();
        window.getSelection()!.addRange(range);
        break;
      }
      document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
      flushSync();
      const buttons = [...target.querySelectorAll<HTMLButtonElement>("[role=toolbar] button")];
      buttons.find((b) => b.textContent?.includes("To learn") || b.title.includes("To learn"))!.click();
    }

    it("stores the held statuses after the text, and after a failed part saves again over the new revision", async () => {
      localStorage.setItem(NOTE_VIEW_KEY, "preview");
      updateNote.mockClear();
      setHighlightNotes.mockClear();
      setHighlightNotes.mockImplementationOnce(async () => {
        throw { message: "disk full", code: "database" };
      });
      const closed = vi.fn();
      const target = open({ id: 4, revision: 3, title: "T", body: "A ==cup== of tea.", tags: [] }, closed);
      await settle();
      flushSync();
      study(target, "cup");
      await settle();
      flushSync();
      expect(setHighlightNotes).not.toHaveBeenCalled();
      const save = [...target.querySelectorAll<HTMLButtonElement>(".actions button")].find((b) => b.textContent?.includes("Save"))!;
      save.click();
      await settle();
      flushSync();
      const body = updateNote.mock.calls[0][3] as string;
      const id = /id=([a-z0-9]+)/.exec(body)![1];
      expect(updateNote.mock.calls[0][1]).toBe(3);
      expect(setHighlightNotes).toHaveBeenCalledWith(4, [{ id, note: undefined, status: "study" }]);
      // The text is stored, the status is not: the editor stays open with the error and the status still held.
      expect(closed).not.toHaveBeenCalled();
      expect(target.querySelector(".text-bad")).not.toBeNull();
      save.click();
      await settle();
      expect(updateNote.mock.calls[1][1]).toBe(4);
      expect(setHighlightNotes).toHaveBeenCalledTimes(2);
      expect(setHighlightNotes.mock.calls[1][1]).toEqual([{ id, note: undefined, status: "study" }]);
      expect(closed).toHaveBeenCalledWith(true);
    });

    it("has no switch: every note has highlights", async () => {
      const target = open(saved);
      await settle();
      expect(target.querySelector('input[type="checkbox"]')).toBeNull();
    });

    it("shows the preview of a saved note and of a new note with the highlight tools", async () => {
      localStorage.setItem(NOTE_VIEW_KEY, "preview");
      const saved4 = open(saved);
      await settle();
      expect(saved4.querySelector("[role=region]")).not.toBeNull();
      const fresh = open();
      await settle();
      expect(fresh.querySelector("[role=region]")).not.toBeNull();
    });
  });
});

describe("a note save that finishes after the editor was left", () => {
  it("closes nothing and leaves the newer editor unsaved", async () => {
    let finish!: (id: number) => void;
    createNote.mockImplementationOnce(() => new Promise<number>((r) => (finish = r)));
    const closed = vi.fn();
    const target = open(null, closed);
    await settle();
    target.querySelector<HTMLButtonElement>(".btn-primary")!.click();
    await settle();
    expect(target.querySelector("article")!.inert).toBe(true);
    unmount(mounted.pop()!);
    unsaved.dirty = true;
    finish(1);
    await settle();
    expect(closed).not.toHaveBeenCalled();
    expect(unsaved.dirty).toBe(true);
  });
});
