// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { unsaved } from "./unsaved.svelte";
import Workspace from "./Workspace.svelte";

const art = { id: 7, name: "Art", notes: 0, cards: 0, questions: 0, challenges: 0, drawings: 0, code: 0, due: 0, children: [] };
const calls: Record<string, ReturnType<typeof vi.fn>> = {};
const answers: Record<string, unknown> = { topics: [art], items: [], importPrompt: "" };
// Every command answers; only the ones the screen reads need a real value.
const api = new Proxy({}, { get: (_, name: string) => (calls[name] ??= vi.fn(async () => answers[name] ?? [])) });
vi.mock("./context", () => ({ useApi: () => api, provideApi: () => api }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setTitle: vi.fn(async () => {}), onFocusChanged: vi.fn(async () => () => {}) }) }));

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
// jsdom has no dialog methods.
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
      const found = [...target.querySelectorAll("button, [role=menuitem]")].find((one) => (one.getAttribute("aria-label") ?? one.textContent!.trim()).startsWith(name));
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
      const found = [...target.querySelectorAll("button, [role=menuitem]")].find((one) => (one.getAttribute("aria-label") ?? one.textContent!.trim()).startsWith(name));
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
