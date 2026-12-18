// @vitest-environment jsdom
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const createNote = vi.fn(async () => 1);
const setNoteHighlights = vi.fn(async (..._args: unknown[]) => {});
const noteHighlights = vi.fn(async (_id: number) => null as string | null);
vi.mock("./context", () => ({
  useApi: () => ({
    createNote,
    updateNote: vi.fn(),
    notePhrases: async () => [],
    noteHighlights,
    setNotePhrases: vi.fn(),
    setNoteHighlights,
  }),
}));

import NoteEditor from "./NoteEditor.svelte";
import { NOTE_VIEW_KEY } from "./noteView";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  localStorage.clear();
  createNote.mockClear();
  setNoteHighlights.mockClear();
  noteHighlights.mockImplementation(async () => null);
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
const hidden = (target: HTMLElement, id: string) => target.querySelector(`[id^="note-panel-"][id$="-${id}"]`)!.classList.contains("hidden");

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

  it("opens on the remembered view", async () => {
    localStorage.setItem(NOTE_VIEW_KEY, "preview");
    const target = open();
    await settle();
    expect(hidden(target, "preview")).toBe(false);
  });
  describe("highlights", () => {
    const switchOf = (target: HTMLElement) => target.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    const saved: Note = { id: 4, revision: 1, title: "T", body: "b", tags: [] };

    it("is off for a note", async () => {
      const target = open(saved);
      await settle();
      expect(switchOf(target).checked).toBe(false);
    });

    it("saves a new note with highlights", async () => {
      const target = open();
      await settle();
      switchOf(target).click();
      flushSync();
        EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!.dispatch({ changes: { from: 0, insert: "texto" } });
      target.querySelector<HTMLButtonElement>(".btn-primary")!.click();
      await settle();
      expect(createNote).toHaveBeenCalled();
      expect(setNoteHighlights).toHaveBeenCalledWith(1, "");
    });

    it("turns highlights on for a saved note at once", async () => {
      const target = open(saved);
      await settle();
      switchOf(target).click();
      await settle();
      expect(setNoteHighlights).toHaveBeenCalledWith(4, "");
    });

    it("switches highlights off for a saved note when it is turned off", async () => {
      noteHighlights.mockImplementation(async () => "ja");
      const target = open(saved);
      await settle();
      switchOf(target).click();
      await settle();
      expect(setNoteHighlights).toHaveBeenCalledWith(4, null);
    });

    it("is not overwritten by a late answer after the switch was used", async () => {
      let answer: (tag: string | null) => void = () => {};
      noteHighlights.mockImplementation(() => new Promise<string | null>((resolve) => (answer = resolve)));
      const target = open(saved);
      switchOf(target).click();
      flushSync();
      answer("ja");
      await settle();
      flushSync();
      expect(switchOf(target).checked).toBe(true);
    });

  });
});
