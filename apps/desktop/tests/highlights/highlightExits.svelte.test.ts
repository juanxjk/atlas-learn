// @vitest-environment jsdom
// The ways out of a highlight's panel that are not a click on the page: each stores the note typed there first.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { HighlightChange, Item } from "$lib/api";

const api = vi.hoisted(() => ({
  items: vi.fn(),
  updateNote: vi.fn(),
  highlightNotes: vi.fn(),
  setHighlightNotes: vi.fn(),
  noteOwn: vi.fn(),
}));
vi.mock("$lib/context", () => ({ useApi: () => api }));
const destroy = vi.hoisted(() => vi.fn(async () => {}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ destroy }) }));

import Browse from "$lib/browse/Browse.svelte";
import CloseDialog from "$lib/shell/CloseDialog.svelte";
import { closeRequested, closing, losses } from "$lib/closeGuard.svelte";
import { setLocale } from "$lib/i18n.svelte";
import NoteEditor from "$lib/notes/NoteEditor.svelte";
import { NOTE_VIEW_KEY } from "$lib/notes/noteView";
import { leave, panelPending, unsaved } from "$lib/unsaved.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect(300, 200, 60, 18);
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.removeAttribute("open");
};

const BODY = "==cup== and tea\n\n```lua\nprint(1)\n```\n\n```python\nprint(2)\n```";
const mounted: ReturnType<typeof mount>[] = [];
let stored: Item[] = [];
const note = (id: number, body: string) =>
  ({
    id,
    revision: 1,
    learned_at: null,
    content: { type: "note", title: `Note ${id}`, body, tags: [] },
  }) as unknown as Item;
const storedBody = () => (stored[0].content as { body: string }).body;

const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve, 30));
  flushSync();
};

beforeEach(() => {
  setLocale("en");
  localStorage.clear();
  stored = [note(1, BODY)];
  api.items.mockReset().mockImplementation(async () => stored.map((item) => ({ ...item })));
  api.updateNote
    .mockReset()
    .mockImplementation(async (id: number, revision: number, title: string, body: string, tags: string[]) => {
      stored = stored.map((item) =>
        item.id === id
          ? ({ ...item, revision: revision + 1, content: { type: "note", title, body, tags } } as unknown as Item)
          : item,
      );
      return revision + 1;
    });
  api.highlightNotes.mockReset().mockImplementation(async () => []);
  api.setHighlightNotes.mockReset().mockImplementation(async () => {});
  api.noteOwn.mockReset().mockImplementation(async () => true);
  destroy.mockClear();
  Object.assign(unsaved, { dirty: false, pasted: false, importing: false, exam: false, pending: null });
  Object.assign(closing, { asked: false, error: "" });
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

const root = () => document.body.appendChild(document.createElement("div"));
async function browse(props: { openScratchpad?: (code: unknown) => void } = {}) {
  const target = root();
  mounted.push(mount(Browse, { target, props: { topic: 1, done: () => {}, openChallenge: () => {}, ...props } }));
  await settle();
  return target;
}
async function editor(body: string) {
  localStorage.setItem(NOTE_VIEW_KEY, "preview");
  const target = root();
  mounted.push(
    mount(NoteEditor, {
      target,
      props: { topic: 1, note: { id: 1, revision: 1, title: "Note 1", body, tags: [] }, close: () => {} },
    }),
  );
  await settle();
  return target;
}
const field = (target: ParentNode) => target.querySelector<HTMLInputElement>(".phrase-toolbar input");
/** Opens the panel of the first highlight and types a note in it, without storing it. */
async function type(target: ParentNode, text = "hot") {
  const mark = target.querySelector<HTMLElement>("mark.hl")!;
  window.getSelection()!.removeAllRanges();
  mark.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  await settle();
  field(target)!.value = text;
  field(target)!.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
}
const key = (on: Element | Document, name: string, init: KeyboardEventInit = {}) => {
  on.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...init }));
  flushSync();
};
const written = () =>
  api.setHighlightNotes.mock.calls.flatMap(([, list]) => list as HighlightChange[]).filter((n) => n.note);
/** The note went to the database under the id that the stored text gives the highlight. */
function expectStored(text = "hot") {
  const id = /==cup==\{id=([a-z0-9]+)\}/.exec(storedBody())?.[1];
  expect(id).toBeTruthy();
  expect(written()).toContainEqual(expect.objectContaining({ id, note: text }));
  // Only the id was added to the note.
  expect(storedBody().replace(`{id=${id}}`, "")).toBe(BODY);
}
const openButtons = (target: ParentNode) => [...target.querySelectorAll<HTMLButtonElement>('[data-part="open"]')];
const failing = () => api.updateNote.mockRejectedValue({ code: "conflict", message: "no", details: [] });

describe("the note editor's preview", () => {
  const source = "==cup=={blue id=aaaaaaaa} and ==tea== and milk";

  it("shows highlights, colors, notes and statuses", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "aaaaaaaa", note: "hot", status: "known" }]);
    const target = await editor(source);
    const mark = target.querySelector<HTMLElement>("mark.hl")!;
    expect(mark.dataset.color).toBe("blue");
    expect(mark.hasAttribute("data-note")).toBe(true);
    expect(mark.dataset.status).toBe("known");
    mark.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(target.querySelector("[role=tooltip]")?.textContent).toContain("hot");
  });

  it("offers nothing that makes, changes or removes one", async () => {
    const target = await editor(source);
    const preview = target.querySelector<HTMLElement>("[id^=note-panel-][id$=-preview]")!;
    expect(preview.querySelectorAll("button")).toHaveLength(0);
    const region = preview.querySelector<HTMLElement>("[role=region]")!;
    const walker = document.createTreeWalker(region, NodeFilter.SHOW_TEXT);
    let text = walker.nextNode() as Text;
    while (!text.data.includes("milk")) text = walker.nextNode() as Text;
    const range = document.createRange();
    range.setStart(text, text.data.indexOf("milk"));
    range.setEnd(text, text.data.indexOf("milk") + 4);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    region.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    document.dispatchEvent(new Event("selectionchange"));
    for (const name of ["h", "n", "l", "k", "w", "Delete"]) key(region, name);
    const mark = preview.querySelector<HTMLElement>("mark.hl")!;
    window.getSelection()!.removeAllRanges();
    mark.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    mark.dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
    await settle();
    expect(preview.querySelector(".phrase-toolbar")).toBeNull();
    expect(preview.querySelectorAll("mark.hl")).toHaveLength(2);
    expect(panelPending()).toBe(false);
    expect(unsaved.dirty).toBe(false);
    expect(api.setHighlightNotes).not.toHaveBeenCalled();
  });
});

describe("the list of notes with a note typed in a highlight's panel", () => {
  it("stores it before anything that leaves", async () => {
    const target = await browse();
    await type(target);
    const action = vi.fn(() => expectStored());
    leave(action);
    await settle();
    expect(action).toHaveBeenCalledOnce();
  });

  it("stays, with what was typed, when it cannot be stored", async () => {
    const target = await browse();
    await type(target);
    failing();
    const action = vi.fn();
    leave(action);
    await settle();
    expect(action).not.toHaveBeenCalled();
    expect(field(target)!.value).toBe("hot");
  });

  it("waits for a save of the note that is still running", async () => {
    const target = await browse();
    await type(target);
    let release = () => {};
    api.setHighlightNotes.mockImplementationOnce(() => new Promise<void>((resolve) => (release = resolve)));
    key(field(target)!, "Enter");
    const action = vi.fn();
    leave(action);
    await settle();
    expect(action).not.toHaveBeenCalled();
    release();
    await settle();
    expect(action).toHaveBeenCalledOnce();
  });

  it.each([0, 1])("stores it when Open under code block %i is pressed", async (at) => {
    const openScratchpad = vi.fn((_code: unknown) => leave(() => {}));
    const target = await browse({ openScratchpad });
    await type(target);
    openButtons(target)[at].click();
    await settle();
    await settle();
    expectStored();
    if (at === 0) expect(openScratchpad).toHaveBeenCalledOnce();
    else expect(target.querySelector("mark.hl")).toBeNull();
  });

  it("stores it when the keyboard goes to a field elsewhere", async () => {
    stored = [note(1, BODY), note(2, "other")];
    const target = await browse();
    await type(target);
    target.querySelector<HTMLInputElement>("input[type=search]")!.focus();
    await settle();
    expectStored();
  });

  it("stores only the note of the panel that holds one", async () => {
    stored = [note(1, BODY), note(2, "==milk==")];
    const target = await browse();
    await type(target);
    leave(() => {});
    await settle();
    expect(api.updateNote).toHaveBeenCalledOnce();
    expectStored();
  });

  /** Holds the next write of notes until it is released. */
  function held() {
    let release = () => {};
    api.setHighlightNotes.mockImplementationOnce(() => new Promise<void>((resolve) => (release = resolve)));
    return () => release();
  }
  const button = (target: ParentNode, name: RegExp) =>
    [...target.querySelectorAll<HTMLButtonElement>("button")].find((b) => name.test(b.textContent ?? ""))!;

  it("waits for an Undo that is writing, without hanging", async () => {
    stored = [note(1, "==cup=={id=aaaaaaaa} and tea")];
    const target = await browse();
    await type(target);
    target.querySelector<HTMLButtonElement>('.phrase-toolbar [role=radio][data-color="blue"]')!.click();
    await settle();
    let release = () => {};
    api.updateNote.mockImplementationOnce(() => new Promise<number>((resolve) => (release = () => resolve(3))));
    button(target.querySelector(".phrase-undo")!, /Undo/).click();
    await settle();
    const action = vi.fn();
    leave(action);
    await settle();
    expect(action).not.toHaveBeenCalled();
    release();
    await settle();
    expect(action).toHaveBeenCalledOnce();
    expect(written()).toContainEqual(expect.objectContaining({ note: "hot" }));
  });

  it("opens the editor only once a save in flight has ended, on the saved text", async () => {
    const target = await browse();
    await type(target);
    const release = held();
    key(field(target)!, "Enter");
    button(target, /^\s*Edit\s*$/).click();
    await settle();
    expect(target.querySelector(".cm-editor")).toBeNull();
    release();
    await settle();
    await settle();
    expect(target.querySelector(".cm-content")?.textContent).toContain("==cup=={id=");
  });

  it("leaves the selection outside the note alone", async () => {
    const target = await browse();
    await type(target);
    const other = document.body.appendChild(document.createElement("p"));
    other.textContent = "elsewhere";
    window.getSelection()!.selectAllChildren(other);
    leave(() => {});
    await settle();
    expectStored();
    expect(window.getSelection()!.toString()).toBe("elsewhere");
  });

  it("keeps it on Escape in a dialog over the note", async () => {
    const target = await browse();
    await type(target);
    const dialog = document.body.appendChild(document.createElement("dialog"));
    key(dialog, "Escape");
    expect(field(target)!.value).toBe("hot");
  });

  it.each(["Escape", "Remove"])("still discards it with %s", async (how) => {
    const target = await browse();
    await type(target);
    if (how === "Escape") key(field(target)!, "Escape");
    else
      [...target.querySelectorAll<HTMLButtonElement>(".phrase-toolbar button")]
        .find((b) => /unmark|remove/i.test(b.textContent ?? ""))!
        .click();
    await settle();
    expect(panelPending()).toBe(false);
    expect(written()).toEqual([]);
  });
});

describe("closing the window with a note typed in a highlight's panel", () => {
  async function close() {
    const event = { preventDefault: vi.fn() };
    await closeRequested(event);
    flushSync();
    return event.preventDefault;
  }

  it("stores it and closes, from the list", async () => {
    const target = await browse();
    await type(target);
    expect(await close()).not.toHaveBeenCalled();
    expectStored();
  });

  it("asks when it cannot be stored; Escape keeps the text and closing anyway works", async () => {
    const dialog = root();
    mounted.push(mount(CloseDialog, { target: dialog }));
    const target = await browse();
    await type(target);
    failing();
    expect(await close()).toHaveBeenCalled();
    expect(losses()).toEqual(["note"]);
    key(dialog.querySelector("[data-keep]")!, "Escape");
    expect(field(target)!.value).toBe("hot");
    dialog.querySelector<HTMLButtonElement>("[data-close]")!.click();
    await settle();
    expect(destroy).toHaveBeenCalledOnce();
  });
});
