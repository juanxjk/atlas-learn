// @vitest-environment jsdom
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CodeItem } from "./api";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const api = { createCode: vi.fn(async () => 9), updateItem: vi.fn(async () => 2) };
vi.mock("./context", () => ({ useApi: () => api }));

import CodeItemEditor from "./CodeItemEditor.svelte";
import { drafts } from "./drafts.svelte";
import { setLocale } from "./i18n.svelte";
import { unsaved } from "./unsaved.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 50));
const mounted: ReturnType<typeof mount>[] = [];
const done = { output: "ok", error: null, truncated: false };

const item = (over: Partial<CodeItem> = {}): CodeItem => ({
  id: 5,
  revision: 1,
  own: true,
  content: {
    type: "code",
    title: "Stack",
    description: "",
    tags: [],
    files: [
      { name: "main.lua", content: "print('a')" },
      { name: "util.js", content: "console.log('b')" },
      { name: "notes.md", content: "# hi" },
    ],
  },
  ...over,
});

beforeEach(() => {
  vi.clearAllMocks();
  invoke.mockResolvedValue(done);
  setLocale("en");
  drafts.accepted = {};
  unsaved.dirty = false;
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function open(it: CodeItem | null = item(), close = vi.fn()) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(CodeItemEditor, { target, props: { topic: 1, item: it, close } }));
  await settle();
  return { target, close };
}
const panel = (target: HTMLElement) => target.querySelector<HTMLElement>('[role="tabpanel"]:not([hidden])')!;
const runButton = (target: HTMLElement) => panel(target).querySelector<HTMLButtonElement>(".btn-primary")!;
const visible = (target: HTMLElement) => (target.textContent ?? "").replace(/[\u2068\u2069]/g, "");
const tab = (target: HTMLElement, name: string) => [...target.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent?.includes(name))!;
const editorOf = (el: HTMLElement) => EditorView.findFromDOM(el.querySelector<HTMLElement>(".cm-editor")!)!;
const runCalls = () => invoke.mock.calls.filter(([cmd]) => cmd === "run_script");
const modEnter = (view: EditorView) => view.contentDOM.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true, cancelable: true }));

describe("running a code item", () => {
  it("runs the text and language of the open file, not the first one, and saves nothing", async () => {
    const { target } = await open();
    tab(target, "util.js").click();
    flushSync();
    await settle();
    runButton(target).click();
    await settle();
    expect(runCalls()).toEqual([["run_script", { language: "javascript", source: "console.log('b')" }]]);
    expect(api.updateItem).not.toHaveBeenCalled();
    expect(api.createCode).not.toHaveBeenCalled();
    expect(unsaved.dirty).toBe(false);
  });

  it("runs the unsaved text the reader sees", async () => {
    const { target } = await open();
    editorOf(panel(target)).dispatch({ changes: { from: 0, insert: "-- edit\n" } });
    runButton(target).click();
    await settle();
    expect(runCalls()[0][1]).toEqual({ language: "lua", source: "-- edit\nprint('a')" });
    expect(unsaved.dirty).toBe(true);
  });

  it("runs on Mod-Enter, once", async () => {
    const { target } = await open();
    modEnter(editorOf(panel(target)));
    await settle();
    expect(runCalls()).toHaveLength(1);
  });

  it("does not offer Run for a file the runner cannot run, and says why", async () => {
    const { target } = await open();
    tab(target, "notes.md").click();
    flushSync();
    await settle();
    expect(runButton(target).disabled).toBe(true);
    expect(target.textContent).toContain("Only Lua and JavaScript files run.");
    modEnter(editorOf(panel(target)));
    expect(runCalls()).toHaveLength(0);
  });

  it("follows a rename of the file without reopening", async () => {
    const { target } = await open();
    tab(target, "notes.md").click();
    flushSync();
    await settle();
    const name = target.querySelector<HTMLInputElement>(".file-bar input")!;
    name.value = "notes.lua";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    await settle();
    expect(runButton(target).disabled).toBe(false);
    name.value = "notes.txt";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(runButton(target).disabled).toBe(true);
  });

  it("labels the output with the name the file had when the run started", async () => {
    let finish!: (v: unknown) => void;
    invoke.mockImplementation(() => new Promise((r) => (finish = r)));
    const { target } = await open();
    runButton(target).click();
    await settle();
    const name = target.querySelector<HTMLInputElement>(".file-bar input")!;
    name.value = "renamed.lua";
    name.dispatchEvent(new Event("input", { bubbles: true }));
    finish(done);
    await settle();
    expect(visible(target)).toContain("Output of main.lua");
    expect(visible(target)).not.toContain("Output of renamed.lua");
  });

  it("shows what it prints as text", async () => {
    invoke.mockResolvedValue({ output: "<img src=x onerror=alert(1)>", error: null, truncated: false });
    const { target } = await open();
    runButton(target).click();
    await settle();
    expect(target.querySelector("img")).toBeNull();
    expect(target.textContent).toContain("<img src=x onerror=alert(1)>");
  });

  it("shows a busy refusal in the interface language and stays usable, and leaving does not stop the other script", async () => {
    setLocale("pt-BR");
    invoke.mockRejectedValue({ code: "script_busy", message: "A script is already running." });
    const { target } = await open();
    runButton(target).click();
    await settle();
    expect(target.textContent).not.toContain("A script is already running.");
    expect(runButton(target).disabled).toBe(false);
    unmount(mounted.pop()!);
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "stop_script")).toHaveLength(0);
  });

  it("stops its own run when the editor is left", async () => {
    invoke.mockImplementation((cmd: string) => (cmd === "run_script" ? new Promise(() => {}) : Promise.resolve()));
    const { target } = await open();
    runButton(target).click();
    await settle();
    unmount(mounted.pop()!);
    expect(invoke).toHaveBeenCalledWith("stop_script");
    target.remove();
  });
});

describe("code that did not start in the app", () => {
  const foreign = () => item({ own: false });

  it("cannot run, by button or key, until the user ticks", async () => {
    const { target } = await open(foreign());
    expect(runButton(target).disabled).toBe(true);
    modEnter(editorOf(panel(target)));
    await settle();
    expect(runCalls()).toHaveLength(0);
    target.querySelector<HTMLInputElement>('[role="note"] input[type="checkbox"]')!.click();
    flushSync();
    expect(runButton(target).disabled).toBe(false);
    runButton(target).click();
    await settle();
    expect(runCalls()).toHaveLength(1);
  });

  it("treats a missing own as not the user's", async () => {
    const { target } = await open(item({ own: undefined }));
    expect(runButton(target).disabled).toBe(true);
  });

  it("keeps the tick for the same revision, and not for a saved revision or another item", async () => {
    const first = await open(foreign());
    first.target.querySelector<HTMLInputElement>('[role="note"] input[type="checkbox"]')!.click();
    flushSync();
    unmount(mounted.pop()!);
    const again = await open(foreign());
    expect(runButton(again.target).disabled).toBe(false);
    const edited = await open({ ...foreign(), revision: 2 });
    expect(runButton(edited.target).disabled).toBe(true);
    const other = await open({ ...foreign(), id: 6 });
    expect(runButton(other.target).disabled).toBe(true);
  });

  it("does not carry a tick to other code that comes back under the same number and revision", async () => {
    const first = await open(foreign());
    first.target.querySelector<HTMLInputElement>('[role="note"] input[type="checkbox"]')!.click();
    flushSync();
    const swapped = foreign();
    swapped.content.files[0].content = "os.exit()";
    const other = await open(swapped);
    expect(runButton(other.target).disabled).toBe(true);
  });

  it("never asks for a tick on an item being written here", async () => {
    const { target } = await open(null);
    expect(target.querySelector('[role="note"] input[type="checkbox"]')).toBeNull();
    expect(runButton(target).disabled).toBe(false);
  });
});

describe("a new item", () => {
  it("starts as main.lua and runs it", async () => {
    const { target } = await open(null);
    expect(tab(target, "main.lua")).toBeTruthy();
    runButton(target).click();
    await settle();
    expect(runCalls()[0][1]).toMatchObject({ language: "lua" });
  });
});

describe("the details header", () => {
  it("opens with the title focused, folds away, and shows the title when folded", async () => {
    const { target } = await open(item());
    expect(document.activeElement).toBe(target.querySelector('input[type="text"]'));
    const toggle = [...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Hide details"))!;
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    toggle.click();
    flushSync();
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(target.querySelector<HTMLElement>("#code-details")!.hidden).toBe(true);
    expect(target.textContent).toContain("Stack");
  });

  it("opens again when saving fails for the title", async () => {
    api.updateItem.mockRejectedValueOnce({ message: "not saved", details: ["title: is empty"] });
    const { target } = await open(item());
    [...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Hide details"))!.click();
    flushSync();
    expect(target.querySelector<HTMLElement>("#code-details")!.hidden).toBe(true);
    [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Save")!.click();
    await settle();
    expect(target.querySelector<HTMLElement>("#code-details")!.hidden).toBe(false);
  });

  it("stays folded when saving fails for a file", async () => {
    api.updateItem.mockRejectedValueOnce({ message: "not saved", details: ["file 2.name: is empty"] });
    const { target } = await open(item());
    [...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Hide details"))!.click();
    flushSync();
    [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Save")!.click();
    await settle();
    expect(target.querySelector<HTMLElement>("#code-details")!.hidden).toBe(true);
  });
});
