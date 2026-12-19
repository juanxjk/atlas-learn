// @vitest-environment jsdom
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const createNote = vi.fn(async () => 1);
vi.mock("./context", () => ({
  useApi: () => ({
    createNote,
    updateNote: vi.fn(),
    highlightNotes: async () => [],
    setHighlightNotes: vi.fn(),
    setNotePhrases: vi.fn(),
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
    const saved: Note = { id: 4, revision: 1, title: "T", body: "b", tags: [] };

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
