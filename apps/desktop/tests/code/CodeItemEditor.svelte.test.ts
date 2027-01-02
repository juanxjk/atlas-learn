// @vitest-environment jsdom
import { undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CodeItem } from "$lib/api";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const api = { createCode: vi.fn(async () => 9), updateItem: vi.fn(async () => 2) };
vi.mock("$lib/context", () => ({ useApi: () => api }));

import CodeItemEditor from "$lib/code/CodeItemEditor.svelte";
import { drafts } from "$lib/drafts.svelte";
import { examplesFor, loadExample } from "$lib/code/examples";
import { setLocale } from "$lib/i18n.svelte";
import { discard, leave, unsaved } from "$lib/unsaved.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = (ms = 50) => new Promise((resolve) => setTimeout(resolve, ms));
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
const tab = (target: HTMLElement, name: string) =>
  [...target.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent?.includes(name))!;
const editorOf = (el: HTMLElement) => EditorView.findFromDOM(el.querySelector<HTMLElement>(".cm-editor")!)!;
const key = (el: Element, k: string, init: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...init });
  el.dispatchEvent(event);
  flushSync();
  return event;
};
const renameInput = (target: HTMLElement) => target.querySelector<HTMLInputElement>("input.file-rename");
const typeName = (input: HTMLInputElement, value: string) => {
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
};
async function rename(target: HTMLElement, from: string, to: string) {
  key(tab(target, from), "F2");
  await settle();
  typeName(renameInput(target)!, to);
  key(renameInput(target)!, "Enter");
  await settle();
}
const closeButton = (target: HTMLElement, name: string) =>
  target.querySelector<HTMLButtonElement>(`button.file-close[aria-label*="${name}"]`)!;
const names = (target: HTMLElement) =>
  [...target.querySelectorAll('[role="tab"]')].map((t) =>
    t.textContent?.trim().replace("unsaved", "").replace("●", "").trim(),
  );
const runCalls = () => invoke.mock.calls.filter(([cmd]) => cmd === "run_script");
const modEnter = (view: EditorView) =>
  view.contentDOM.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true, cancelable: true }),
  );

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

  it("guards the text again when the editor stays open after a Discard", async () => {
    const { target } = await open();
    editorOf(panel(target)).dispatch({ changes: { from: 0, insert: "one" } });
    flushSync();
    leave(() => {});
    discard();
    flushSync();
    expect(unsaved.dirty).toBe(true);
  });

  it("does not run a hidden file when the key is pressed in its editor", async () => {
    const { target } = await open();
    tab(target, "util.js").click();
    flushSync();
    await settle();
    const hidden = target.querySelector<HTMLElement>('[role="tabpanel"][hidden]')!;
    modEnter(editorOf(hidden));
    await settle();
    expect(runCalls()).toHaveLength(0);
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
    await rename(target, "notes.md", "notes.lua");
    expect(runButton(target).disabled).toBe(false);
    await rename(target, "notes.lua", "notes.txt");
    expect(runButton(target).disabled).toBe(true);
  });

  it("labels the output with the name the file had when the run started", async () => {
    let finish!: (v: unknown) => void;
    invoke.mockImplementation(() => new Promise((r) => (finish = r)));
    const { target } = await open();
    runButton(target).click();
    await settle();
    await rename(target, "main.lua", "renamed.lua");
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
  it("starts a new item with the files of a note's block: Cancel asks nothing, Run says why not, and nothing is saved until Save", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    const close = vi.fn();
    mounted.push(
      mount(CodeItemEditor, {
        target,
        props: { topic: 1, item: null, files: [{ name: "example.py", content: "print('p')" }], close },
      }),
    );
    await settle();
    expect(tab(target, "example.py")).toBeTruthy();
    expect(editorOf(panel(target)).state.doc.toString()).toBe("print('p')");
    expect(unsaved.dirty).toBe(false);
    // No language to choose: the file is the note's.
    expect(target.querySelector("select")).toBeNull();
    expect(runButton(target).disabled).toBe(true);
    expect(visible(target)).toContain("Only Lua and JavaScript files run.");
    expect(api.createCode).not.toHaveBeenCalled();
    [...target.querySelectorAll<HTMLButtonElement>(".actions .btn")]
      .find((b) => b.textContent?.includes("Cancel"))!
      .click();
    flushSync();
    expect(unsaved.pending).toBeNull();
    expect(close).toHaveBeenCalledWith(false);
    expect(invoke).not.toHaveBeenCalled();
  });

  it("saves the files of a note's block as a new item on Save", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    const close = vi.fn();
    mounted.push(
      mount(CodeItemEditor, {
        target,
        props: { topic: 3, item: null, files: [{ name: "example.py", content: "print('p')" }], close },
      }),
    );
    await settle();
    target.querySelector<HTMLButtonElement>(".actions .btn-primary")!.click();
    await settle();
    expect(api.createCode).toHaveBeenCalledWith(3, {
      type: "code",
      title: "Untitled code",
      description: "",
      tags: [],
      files: [{ name: "example.py", content: "print('p')" }],
    });
  });

  it("counts a tag typed and not added as unsaved, and saves it with the keyboard", async () => {
    const { target, close } = await open();
    const box = target.querySelector<HTMLInputElement>("[role=group] input")!;
    typeName(box, "typed");
    expect(unsaved.dirty).toBe(true);
    const mac = navigator.platform.startsWith("Mac");
    key(box, "s", mac ? { metaKey: true } : { ctrlKey: true });
    await settle();
    expect(api.updateItem).toHaveBeenCalledWith(5, 1, expect.objectContaining({ tags: ["typed"] }));
    expect(close).toHaveBeenCalledWith(true);
  });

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

describe("closing a file from its tab", () => {
  it("closes a tab that is not active, naming that file, and nothing is saved", async () => {
    const { target } = await open();
    closeButton(target, "util.js").click();
    flushSync();
    const ask = target.querySelector('[role="alertdialog"]')!;
    expect(visible(ask as HTMLElement)).toContain("util.js");
    expect(tab(target, "main.lua").getAttribute("aria-selected")).toBe("true");
    [...ask.querySelectorAll("button")].find((b) => b.textContent === "Delete")!.click();
    await settle();
    expect(names(target)).toEqual(["main.lua", "notes.md"]);
    expect(tab(target, "main.lua").getAttribute("aria-selected")).toBe("true");
    expect(api.updateItem).not.toHaveBeenCalled();
  });

  it("keeps the file on Escape in the confirm, focuses its tab, and does not cancel the editor", async () => {
    const { target, close } = await open();
    closeButton(target, "util.js").click();
    flushSync();
    await settle();
    const keep = target.querySelector<HTMLElement>(".confirm-file .btn")!;
    expect(document.activeElement).toBe(keep);
    key(keep, "Escape");
    await settle();
    expect(target.querySelector('[role="alertdialog"]')).toBeNull();
    expect(names(target)).toHaveLength(3);
    expect(document.activeElement).toBe(tab(target, "util.js"));
    expect(close).not.toHaveBeenCalled();
  });

  it("asks on Delete in a focused tab", async () => {
    const { target } = await open();
    key(tab(target, "notes.md"), "Delete");
    await settle();
    expect(visible(target.querySelector<HTMLElement>('[role="alertdialog"]')!)).toContain("notes.md");
  });

  it("has no close button on the last file", async () => {
    const one = item();
    one.content.files = [one.content.files[0]];
    const { target } = await open(one);
    expect(target.querySelector(".file-close")).toBeNull();
    key(tab(target, "main.lua"), "Delete");
    expect(target.querySelector('[role="alertdialog"]')).toBeNull();
  });

  it("puts the close button next to the tab, reachable by keyboard, and keeps one tab stop among tabs", async () => {
    const { target } = await open();
    const close = closeButton(target, "main.lua");
    expect(close.closest('[role="tab"]')).toBeNull();
    expect(close.tabIndex).toBe(0);
    expect(close.getAttribute("aria-label")).toBe(
      `Close ${String.fromCharCode(0x2068)}main.lua${String.fromCharCode(0x2069)}`,
    );
    expect([...target.querySelectorAll<HTMLElement>('[role="tab"]')].map((t) => t.tabIndex)).toEqual([0, -1, -1]);
  });

  it("does not bring a deleted file back when the highest id is deleted and another is added", async () => {
    const { target } = await open();
    closeButton(target, "notes.md").click();
    flushSync();
    [...target.querySelectorAll<HTMLButtonElement>('[role="alertdialog"] button')]
      .find((b) => b.textContent === "Delete")!
      .click();
    await settle();
    target.querySelector<HTMLButtonElement>(".file-add")!.click();
    await settle();
    key(renameInput(target)!, "Enter");
    await settle();
    expect(editorOf(panel(target)).state.doc.toString()).toBe("");
  });
});

describe("renaming a file in its tab", () => {
  it("starts on F2 and on double-click", async () => {
    const { target } = await open();
    key(tab(target, "main.lua"), "F2");
    await settle();
    expect(renameInput(target)!.value).toBe("main.lua");
    expect(document.activeElement).toBe(renameInput(target));
    key(renameInput(target)!, "Escape");
    await settle();
    tab(target, "util.js").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    await settle();
    expect(renameInput(target)!.value).toBe("util.js");
  });

  it("reverts on Escape, and a second Escape leaves the editor", async () => {
    const { target, close } = await open();
    key(tab(target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, "other.lua");
    key(renameInput(target)!, "Escape");
    await settle();
    expect(renameInput(target)).toBeNull();
    expect(names(target)[0]).toBe("main.lua");
    expect(close).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(tab(target, "main.lua"));
    key(document.activeElement!, "Escape");
    await settle();
    expect(close).toHaveBeenCalledWith(false);
  });

  it("commits on Enter, keeps the id so the content stays, and marks it unsaved", async () => {
    const { target } = await open();
    await rename(target, "main.lua", "start.lua");
    expect(names(target)[0]).toContain("start.lua");
    expect(unsaved.dirty).toBe(true);
    expect(editorOf(panel(target)).state.doc.toString()).toBe("print('a')");
  });

  it("commits on Ctrl-PageDown first, then moves; stays when invalid", async () => {
    const { target } = await open();
    key(tab(target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, "bad/name");
    key(renameInput(target)!, "PageDown", { ctrlKey: true });
    await settle();
    expect(renameInput(target)).not.toBeNull();
    typeName(renameInput(target)!, "first.lua");
    key(renameInput(target)!, "PageDown", { ctrlKey: true });
    await settle();
    expect(renameInput(target)).toBeNull();
    expect(names(target)[0]).toContain("first.lua");
    expect(tab(target, "util.js").getAttribute("aria-selected")).toBe("true");
  });

  it("keeps the focus in the editor from file to file, so the keys go on working", async () => {
    const { target } = await open();
    const focused = () => document.activeElement!;
    editorOf(panel(target)).focus();
    // The second and third files have no editor yet: it loads after the move.
    for (const name of ["util.js", "notes.md", "main.lua", "util.js"]) {
      key(focused(), "PageDown", { ctrlKey: true });
      await settle();
      expect(tab(target, name).getAttribute("aria-selected")).toBe("true");
      expect(panel(target).querySelector(".cm-content")).toBe(focused());
    }
    key(focused(), "PageUp", { ctrlKey: true });
    await settle();
    expect(panel(target).querySelector(".cm-content")).toBe(focused());
  });

  it("moves the focus to the new tab when Ctrl-PageDown is pressed on a tab", async () => {
    const { target } = await open();
    tab(target, "main.lua").focus();
    key(document.activeElement!, "PageDown", { ctrlKey: true });
    await settle();
    expect(document.activeElement).toBe(tab(target, "util.js"));
  });

  it("commits on blur when valid and reverts when not", async () => {
    const { target } = await open();
    key(tab(target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, "blur.lua");
    renameInput(target)!.dispatchEvent(new FocusEvent("blur"));
    await settle();
    expect(names(target)[0]).toContain("blur.lua");
    key(tab(target, "blur.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, "");
    renameInput(target)!.dispatchEvent(new FocusEvent("blur"));
    await settle();
    expect(names(target)[0]).toContain("blur.lua");
    expect(target.querySelector('[role="alert"]')).toBeNull();
  });

  it.each([
    ["", "is empty"],
    ["a/b", "cannot contain"],
    ["MAIN.lua", "already has this name"],
    ["util.js", "already has this name"],
  ])("refuses %j with a message and stays in rename", async (value, message) => {
    const { target } = await open();
    key(tab(target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, value);
    if (value === "MAIN.lua") typeName(renameInput(target)!, "UTIL.js");
    key(renameInput(target)!, "Enter");
    await settle();
    expect(target.querySelector('[role="alert"]')!.textContent).toContain(message);
    expect(renameInput(target)).not.toBeNull();
  });

  it("compares names after NFC", async () => {
    const it = item();
    it.content.files[1].name = "caf\u00e9.lua";
    const { target } = await open(it);
    key(tab(target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, "cafe\u0301.lua");
    key(renameInput(target)!, "Enter");
    await settle();
    expect(target.querySelector('[role="alert"]')!.textContent).toContain("already has this name");
  });

  it("shows the error in the interface language", async () => {
    setLocale("es");
    const { target } = await open();
    key(tab(target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(target)!, "");
    key(renameInput(target)!, "Enter");
    await settle();
    expect(target.querySelector('[role="alert"]')!.textContent).toContain("vacío");
  });

  it("does not disturb a run in progress", async () => {
    let finish!: (v: unknown) => void;
    invoke.mockImplementation(() => new Promise((r) => (finish = r)));
    const { target } = await open();
    runButton(target).click();
    await settle();
    await rename(target, "main.lua", "later.lua");
    finish({ output: "fine", error: null, truncated: false });
    await settle();
    expect(visible(target)).toContain("fine");
    expect(visible(target)).toContain("Output of main.lua");
  });

  it("adding a file starts its rename", async () => {
    const { target } = await open();
    target.querySelector<HTMLButtonElement>(".file-add")!.click();
    await settle();
    const input = renameInput(target)!;
    expect(input.value).toBe("untitled.lua");
    expect(input.selectionStart).toBe(0);
    expect(input.selectionEnd).toBe(input.value.length);
  });
});

describe("examples in a code item", () => {
  const picker = (target: HTMLElement) => panel(target).querySelector<HTMLButtonElement>("[aria-haspopup]")!;
  const listed = (target: HTMLElement) =>
    [...panel(target).querySelectorAll<HTMLElement>("[data-example]")].map((b) => b.dataset.example);
  const pick = async (target: HTMLElement, id: string, sure = false) => {
    picker(target).click();
    await settle();
    panel(target).querySelector<HTMLButtonElement>(`[data-example="${id}"]`)!.click();
    // The examples are modules loaded on demand, which takes as long as the machine takes: wait for the answer,
    // either the question or the closed menu.
    await vi.waitFor(
      () => {
        const cancel = panel(target).querySelector("[data-cancel]");
        if (!cancel) expect(picker(target).getAttribute("aria-expanded")).toBe("false");
        expect(document.activeElement).toBe(cancel ?? picker(target));
      },
      { timeout: 20_000 },
    );
    if (sure) {
      panel(target).querySelector<HTMLButtonElement>("[data-replace]")!.click();
      await settle();
    }
  };
  const showTab = async (target: HTMLElement, name: string) => {
    tab(target, name).click();
    flushSync();
    await settle();
  };
  const textOf = (target: HTMLElement) => editorOf(panel(target)).state.doc.toString();
  const dot = (target: HTMLElement, name: string) => tab(target, name).textContent!.includes("●");

  it("lists the examples of the open file's language, and none for a note", async () => {
    const { target } = await open();
    picker(target).click();
    await settle();
    expect(listed(target)).toEqual(examplesFor("lua").map((e) => e.id));
    picker(target).click();
    await showTab(target, "util.js");
    picker(target).click();
    await settle();
    expect(listed(target)).toEqual(examplesFor("javascript").map((e) => e.id));
    picker(target).click();
    await showTab(target, "notes.md");
    expect(picker(target).disabled).toBe(true);
    expect(picker(target).title).toBe("Examples are for Lua and JavaScript files.");
  });

  it("changes the list when the file is renamed, without a remount, and never renames it", async () => {
    const { target } = await open();
    await showTab(target, "notes.md");
    await rename(target, "notes.md", "notes.js");
    const before = panel(target).querySelector(".cm-editor");
    expect(picker(target).disabled).toBe(false);
    picker(target).click();
    await settle();
    expect(listed(target)).toEqual(examplesFor("javascript").map((e) => e.id));
    expect(panel(target).querySelector(".cm-editor")).toBe(before);
    picker(target).click();
    await settle();
    await pick(target, "classes", true);
    expect(tab(target, "notes.js")).toBeTruthy();
    expect(panel(target).querySelector(".cm-editor")).toBe(before);
  });

  it("fills the open file, marks it and the item as unsaved, runs nothing, and Undo restores", async () => {
    const { target } = await open();
    expect(unsaved.dirty).toBe(false);
    expect(dot(target, "main.lua")).toBe(false);
    await pick(target, "tables", true);
    expect(textOf(target)).not.toBe("print('a')");
    expect(dot(target, "main.lua")).toBe(true);
    expect(unsaved.dirty).toBe(true);
    expect(tab(target, "main.lua")).toBeTruthy();
    expect(runCalls()).toHaveLength(0);
    expect(api.updateItem).not.toHaveBeenCalled();
    undo(editorOf(panel(target)));
    flushSync();
    expect(textOf(target)).toBe("print('a')");
    expect(dot(target, "main.lua")).toBe(false);
    expect(unsaved.dirty).toBe(false);
  });

  it("asks before replacing the user's text, and Escape keeps it without leaving the editor", async () => {
    const { target, close } = await open();
    await pick(target, "tables");
    expect(panel(target).querySelector("[data-cancel]")).not.toBeNull();
    key(panel(target).querySelector("[data-cancel]")!, "Escape");
    await settle();
    expect(textOf(target)).toBe("print('a')");
    expect(close).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(picker(target));
  });

  it("changes only the file on show, and a hidden tab's picker cannot be used", async () => {
    const { target } = await open();
    await showTab(target, "util.js");
    const second = panel(target);
    const hiddenFirst = target.querySelector<HTMLElement>('[role="tabpanel"][hidden]')!;
    expect(hiddenFirst.querySelector<HTMLButtonElement>("[aria-haspopup]")!.disabled).toBe(true);
    await pick(target, "classes", true);
    expect(editorOf(second).state.doc.toString()).not.toBe("console.log('b')");
    expect(editorOf(hiddenFirst).state.doc.toString()).toBe("print('a')");
    await showTab(target, "main.lua");
    expect(textOf(target)).toBe("print('a')");
    expect(dot(target, "main.lua")).toBe(false);
    expect(dot(target, "util.js")).toBe(true);
  });

  it("is disabled for a file with mixed line breaks", async () => {
    const mixed = item();
    mixed.content.files[0].content = "a\r\nb\nc";
    const { target } = await open(mixed);
    expect(picker(target).disabled).toBe(true);
    expect(picker(target).title).toContain("line breaks");
  });

  it("is disabled while a script runs", async () => {
    let finish!: (v: unknown) => void;
    invoke.mockReturnValue(new Promise((resolve) => (finish = resolve)));
    const { target } = await open();
    runButton(target).click();
    await new Promise((resolve) => setTimeout(resolve, 250)); // long enough to show as running
    await settle();
    expect(picker(target).disabled).toBe(true);
    finish(done);
    await settle();
    expect(picker(target).disabled).toBe(false);
  });

  it("keeps non-ASCII characters of an example, and its CRLF when the file has them", async () => {
    const accented = item();
    accented.content.files[0].content = "-- h\u00e9llo\r\nprint('a')\r\n";
    const { target } = await open(accented);
    await pick(target, "utf8-text", true);
    const wanted = (await loadExample({ language: "lua", id: "utf8-text" })).replace(/\r\n/g, "\n");
    expect(/[^\x00-\x7f]/.test(wanted)).toBe(true);
    expect(textOf(target)).toBe(wanted);
    expect(editorOf(panel(target)).state.doc.toString()).toBe(wanted);
    expect(panel(target).querySelector(".statusbar")!.textContent).toContain("CRLF");
  });
});

describe("a file name still being typed", () => {
  const start = async (value: string) => {
    const opened = await open();
    key(tab(opened.target, "main.lua"), "F2");
    await settle();
    typeName(renameInput(opened.target)!, value);
    return opened;
  };
  const save = async (from: Element) => {
    const mac = navigator.platform.startsWith("Mac");
    key(from, "s", mac ? { metaKey: true } : { ctrlKey: true });
    await settle();
  };

  it("counts as unsaved, but not while it is unchanged", async () => {
    const { target } = await start("main.lua");
    expect(unsaved.dirty).toBe(false);
    typeName(renameInput(target)!, "ha");
    expect(unsaved.dirty).toBe(true);
  });

  it("is saved by the save keys", async () => {
    const { target, close } = await start("half.lua");
    await save(renameInput(target)!);
    expect(api.updateItem).toHaveBeenCalledWith(
      5,
      1,
      expect.objectContaining({ files: expect.arrayContaining([{ name: "half.lua", content: "print('a')" }]) }),
    );
    expect(close).toHaveBeenCalledWith(true);
  });

  it("holds the save when it is refused, and stays", async () => {
    const { target, close } = await start("a/");
    await save(renameInput(target)!);
    expect(api.updateItem).not.toHaveBeenCalled();
    expect(close).not.toHaveBeenCalled();
    expect(renameInput(target)!.value).toBe("a/");
    expect(unsaved.dirty).toBe(true);
  });

  it("is kept when the box loses the focus, and Save does not drop it", async () => {
    const { target } = await start("a/");
    renameInput(target)!.dispatchEvent(new FocusEvent("blur"));
    [...target.querySelectorAll<HTMLButtonElement>(".actions .btn-primary")].at(-1)!.click();
    await settle();
    expect(api.updateItem).not.toHaveBeenCalled();
    expect(renameInput(target)!.value).toBe("a/");
    expect(unsaved.dirty).toBe(true);
  });
});

describe("a save that finishes after the editor was left", () => {
  it("closes nothing and leaves the newer editor unsaved", async () => {
    let finish!: (revision: number) => void;
    api.updateItem.mockImplementationOnce(() => new Promise<number>((r) => (finish = r)));
    const { target, close } = await open();
    [...target.querySelectorAll<HTMLButtonElement>(".actions .btn-primary")].at(-1)!.click();
    await settle();
    unmount(mounted.pop()!);
    unsaved.dirty = true;
    finish(2);
    await settle();
    expect(close).not.toHaveBeenCalled();
    expect(unsaved.dirty).toBe(true);
  });
});
