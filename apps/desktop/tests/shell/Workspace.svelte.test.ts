// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { unsaved } from "$lib/unsaved.svelte";
import Workspace from "$lib/shell/Workspace.svelte";

const art = {
  id: 7,
  name: "Art",
  notes: 0,
  cards: 0,
  questions: 0,
  challenges: 0,
  drawings: 0,
  code: 0,
  due: 0,
  children: [],
};
const calls: Record<string, ReturnType<typeof vi.fn>> = {};
const answers: Record<string, unknown> = { topics: [art], items: [], importPrompt: "" };
// Every command answers; only the ones the screen reads need a real value.
const api = new Proxy({}, { get: (_, name: string) => (calls[name] ??= vi.fn(async () => answers[name] ?? [])) });
vi.mock("$lib/context", () => ({ useApi: () => api, provideApi: () => api }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ setTitle: vi.fn(async () => {}), onFocusChanged: vi.fn(async () => () => {}) }),
}));

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
// jsdom has no dialog methods, and no scrolling.
Element.prototype.scrollIntoView ??= () => {};
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
};
let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  document.body.innerHTML = "";
  Object.assign(unsaved, { dirty: false, pasted: false, importing: false, exam: false, pending: null });
});

describe("pasted import text", () => {
  it("survives a topic action and is asked about on the way out", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    app = mount(Workspace, { target, props: { profile: "p" } });
    await settle();
    const press = async (name: string) => {
      const found = [...document.body.querySelectorAll("button, [role=menuitem]")].find((one) =>
        (one.getAttribute("aria-label") ?? one.textContent!.trim()).startsWith(name),
      );
      (found as HTMLElement).click();
      await settle();
      flushSync();
    };
    await press("Import");
    const box = target.querySelectorAll<HTMLTextAreaElement>("article textarea")[1]!;
    box.value = "{}";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();

    await press("More actions for Art");
    await press("Delete");
    expect(target.querySelector("[role=alertdialog]")).toBeNull();
    expect(target.querySelector("dialog")).not.toBeNull();
    expect(box.isConnected).toBe(true);

    await press("Study tools");
    expect(target.querySelector("[role=alertdialog]")!.textContent).toContain("pasted text");
    expect(box.isConnected).toBe(true);
  });
});

describe("leaving during an import", () => {
  it("says the import goes on, and only then", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    app = mount(Workspace, { target, props: { profile: "p" } });
    await settle();
    const press = async (name: string) => {
      const found = [...target.querySelectorAll("button")].find((one) => one.textContent!.trim().startsWith(name));
      found!.click();
      await settle();
      flushSync();
    };
    const asked = () => target.querySelector("[role=alertdialog]")!.textContent!;
    await press("Import");
    const box = target.querySelectorAll<HTMLTextAreaElement>("article textarea")[1]!;
    box.value = "{}";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    await press("Study tools");
    expect(asked()).toContain("pasted text");
    expect(asked()).toContain("Discard");

    unsaved.importing = true;
    flushSync();
    expect(asked()).toContain("does not stop it");
    expect(asked()).not.toContain("Discard");
    await press("Stay");
    expect(target.querySelector("[role=alertdialog]")).toBeNull();
    expect(box.isConnected).toBe(true);

    await press("Study tools");
    await press("Leave");
    expect(box.isConnected).toBe(false);
  });
});

describe("undoing the deletion of a topic", () => {
  it("asks before closing an editor with unsaved text", async () => {
    answers.topics = [{ ...art, notes: 1, trashed: 0 }];
    answers.trashTopic = 3;
    const target = document.body.appendChild(document.createElement("div"));
    app = mount(Workspace, { target, props: { profile: "p" } });
    await settle();
    const press = async (name: string) => {
      const found = [...document.body.querySelectorAll("button, [role=menuitem]")].find((one) =>
        (one.getAttribute("aria-label") ?? one.textContent!.trim()).startsWith(name),
      );
      (found as HTMLElement).click();
      await settle();
      flushSync();
    };
    await press("More actions for Art");
    await press("Delete");
    target.querySelector("dialog form")!.dispatchEvent(new Event("submit", { cancelable: true, bubbles: true }));
    await settle();
    flushSync();
    unsaved.dirty = true;
    await press("Undo");
    expect(target.querySelector("[role=alertdialog]")).not.toBeNull();
    expect(calls.restoreEntry?.mock.calls ?? []).toEqual([]);
    answers.topics = [art];
  });
});

describe("a discard made to undo the deletion of a topic", () => {
  const music = { ...art, id: 8, name: "Music" };

  /** Deletes Art, types a new note in Music, and presses Undo. */
  async function typeAndUndo() {
    answers.topics = [{ ...art, notes: 1, trashed: 0 }, music];
    answers.trashTopic = 3;
    const target = document.body.appendChild(document.createElement("div"));
    app = mount(Workspace, { target, props: { profile: "p" } });
    await settle();
    const press = async (name: string) => {
      const found = [...document.body.querySelectorAll("button, [role=menuitem]")].find((one) =>
        (one.getAttribute("aria-label") ?? one.textContent!.trim()).startsWith(name),
      );
      (found as HTMLElement).click();
      await settle();
      flushSync();
    };
    const title = () => [...target.querySelectorAll("input")].find((one) => one.closest("main") && one.type === "text");
    const type = async (text: string) => {
      await press("New note");
      const box = title()!;
      box.value = text;
      box.dispatchEvent(new Event("input", { bubbles: true }));
      await settle();
      flushSync();
      expect(unsaved.dirty).toBe(true);
    };
    await press("More actions for Art");
    await press("Delete");
    answers.topics = [music];
    target.querySelector("dialog form")!.dispatchEvent(new Event("submit", { cancelable: true, bubbles: true }));
    await settle();
    flushSync();
    await type("to discard");
    answers.topics = [art, music];
    await press("Undo");
    expect(target.querySelector("[role=alertdialog]")).not.toBeNull();
    return { target, press, type, title, shown: () => target.querySelector("main h2")!.textContent };
  }

  afterEach(() => {
    answers.topics = [art];
    delete answers.trashTopic;
    delete calls.restoreEntry;
  });

  it("opens the restored topic", async () => {
    calls.restoreEntry = vi.fn(async () => ({ outcome: "topic", id: art.id, renamed: null }));
    const { press, shown, title } = await typeAndUndo();
    await press("Discard");
    expect(calls.restoreEntry).toHaveBeenCalledOnce();
    expect(shown()).toBe("Art");
    expect(title()).toBeUndefined();
  });

  it("keeps what is typed again while the restore runs", async () => {
    let restore!: (value: unknown) => void;
    calls.restoreEntry = vi.fn(() => new Promise((resolve) => (restore = resolve)));
    const { press, shown, title, type } = await typeAndUndo();
    await press("Discard");
    await type("typed later");
    restore({ outcome: "topic", id: art.id, renamed: null });
    await settle();
    flushSync();
    expect(shown()).toBe("Music");
    expect(title()!.value).toBe("typed later");
  });
});

describe("opening a topic's screen from its right-click menu", () => {
  it("asks about unsaved work once, then lands on that topic and screen", async () => {
    answers.topics = [art, { ...art, id: 8, name: "Music" }];
    const target = document.body.appendChild(document.createElement("div"));
    app = mount(Workspace, { target, props: { profile: "p" } });
    await settle();
    unsaved.dirty = true;
    target
      .querySelector('[data-topic="8"]')!
      .dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
    flushSync();
    [...document.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')]
      .find((one) => one.textContent!.trim() === "Exam")!
      .click();
    flushSync();
    expect(target.querySelector("main h2")!.textContent).toBe("Art");
    target.querySelector<HTMLButtonElement>("[role=alertdialog] .btn-primary")!.click();
    await settle();
    flushSync();
    expect(target.querySelector("[role=alertdialog]")).toBeNull();
    expect(target.querySelector("main h2")!.textContent).toBe("Music");
    expect(target.querySelector("nav button.active")!.textContent!.trim()).toBe("Exam");
    answers.topics = [art];
  });
});

describe("the command picker chord", () => {
  it("opens over a highlight's panel, and not over a dialog or menu", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    app = mount(Workspace, { target, props: { profile: "p" } });
    await settle();
    const front = document.body.appendChild(document.createElement("div"));
    const chord = async () => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true, cancelable: true }));
      flushSync();
      await settle();
      return !!target.querySelector('input[role="combobox"]');
    };
    front.setAttribute("role", "alertdialog");
    expect(await chord()).toBe(false);
    front.removeAttribute("role");
    front.className = "phrase-toolbar";
    expect(await chord()).toBe(true);
  });
});
