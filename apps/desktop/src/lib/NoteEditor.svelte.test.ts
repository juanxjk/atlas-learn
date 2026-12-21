// @vitest-environment jsdom
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const createNote = vi.fn(async () => 1);
const updateNote = vi.fn(async (_id: number, revision: number, ..._rest: unknown[]) => revision + 1);
const setHighlightNotes = vi.fn(async (_id: number, _notes: unknown[]) => {});
let video: unknown = null;
vi.mock("./context", () => ({
  useApi: () => ({
    createNote,
    updateNote,
    highlightNotes: async () => [],
    videoOf: async () => video,
    setHighlightNotes,
    setNotePhrases: vi.fn(),
  }),
}));

import NoteEditor from "./NoteEditor.svelte";
import { forgetConsent } from "./videoConsent";
import { forgetPositions } from "./videoPosition";
import { NOTE_VIEW_KEY } from "./noteView";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  video = null;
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

describe("note editor with a video", () => {
  const note = { id: 9, revision: 1, title: "t", body: "start", tags: [] };
  const saved = { video_id: "dQw4w9WgXcQ", title: "A talk", lang: "en", source: "pasted", transcript: [{ t: 3, text: "hi" }] };
  const insert = (target: HTMLElement) => target.querySelector<HTMLButtonElement>('button[aria-label="Insert the current video time"]');

  // jsdom has no modal dialogs.
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
    if (!this.hasAttribute("open")) return;
    this.removeAttribute("open");
    this.dispatchEvent(new Event("close"));
  };

  it("has no Insert time button for a note with no video", async () => {
    const target = open(note);
    await settle();
    expect(insert(target)).toBeNull();
  });

  const agree = () => {
    [...document.querySelectorAll<HTMLButtonElement>("dialog[open] button")].at(-1)!.click();
    flushSync();
  };
  const say = (target: HTMLElement, currentTime: number) =>
    window.dispatchEvent(
      new MessageEvent("message", { origin: "https://www.youtube-nocookie.com", source: target.querySelector("iframe")!.contentWindow, data: JSON.stringify({ event: "infoDelivery", info: { currentTime } }) }),
    );
  const text = (target: HTMLElement) => EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!.state.doc.toString();
  const altT = (on: Element, init: KeyboardEventInit = {}) => {
    const event = new KeyboardEvent("keydown", { key: "†", code: "KeyT", altKey: true, bubbles: true, cancelable: true, ...init });
    on.dispatchEvent(event);
    flushSync();
    return event;
  };

  it("loads the player through the consent when there is none, then writes [0:00] or the time, with a space", async () => {
    forgetConsent();
    forgetPositions();
    video = saved;
    const target = open(note);
    await settle();
    const button = insert(target)!;
    expect(button.disabled).toBe(false);
    button.click();
    flushSync();
    expect(target.querySelector("iframe")).toBeNull();
    agree();
    expect(target.querySelector("iframe")).not.toBeNull();
    expect(text(target)).toBe("start");
    const view = EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;
    view.dispatch({ selection: { anchor: 5 } });
    button.click();
    expect(text(target)).toBe("start[0:00] ");
    say(target, 3723.9);
    button.click();
    expect(text(target)).toBe("start[0:00] [1:02:03] ");
  });

  it("has Alt+T for it, listed in the keys, and leaves other chords alone", async () => {
    forgetConsent();
    forgetPositions();
    video = saved;
    const target = open(note);
    await settle();
    expect(insert(target)!.getAttribute("aria-keyshortcuts")).toBe("Alt+T");
    expect(target.textContent).toMatch(/(Alt|Option)\+T inserts the current video time/);
    const content = target.querySelector(".cm-content")!;
    expect(altT(content).defaultPrevented).toBe(true);
    agree();
    for (const other of [{ ctrlKey: true }, { metaKey: true }, { shiftKey: true }, { altKey: false }]) altT(content, other);
    expect(text(target)).toBe("start");
    altT(content);
    expect(text(target)).toContain("[0:00] ");
  });

  it("puts the video beside the text and keeps the video's title once", async () => {
    video = { ...saved, title: "t" };
    const target = open(note);
    await settle();
    expect(target.querySelector(".video-edit.split .video-column")).not.toBeNull();
    expect(target.querySelector("section[aria-label='Video: t']")).not.toBeNull();
    expect(target.querySelector(".video-column strong")).toBeNull();
  });
});
