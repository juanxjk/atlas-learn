// @vitest-environment jsdom
// Pins what the scratchpad does today, so that moving it onto a shared editor changes none of it.
import { undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { t } from "$lib/i18n.svelte";
import Scratchpad from "$lib/code/Scratchpad.svelte";
import { scratch, STARTER } from "$lib/scratch.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 40));
const mounted: ReturnType<typeof mount>[] = [];
const defaults = { ...scratch.source };

beforeEach(() => {
  invoke.mockReset();
  scratch.language = "lua";
  scratch.source = { ...defaults };
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function open() {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(Scratchpad, { target, props: { saved: () => {} } }));
  await settle();
  return target;
}
const button = (target: HTMLElement, label: string) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent?.trim().startsWith(label));
const view = (target: HTMLElement) => EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;

describe("scratchpad", () => {
  it("runs the text in the editor in the chosen language and shows the output as text", async () => {
    invoke.mockResolvedValue({ output: "<img src=x onerror=alert(1)>", error: null, truncated: false });
    const target = await open();
    button(target, "Run")!.click();
    await settle();
    expect(invoke).toHaveBeenCalledWith("run_script", { language: "lua", source: scratch.source.lua });
    expect(target.querySelector("img")).toBeNull();
    expect(target.textContent).toContain("<img src=x onerror=alert(1)>");
  });

  it("shows an error, a cut note and an empty run", async () => {
    invoke.mockResolvedValue({ output: "x", error: "boom", truncated: true });
    const target = await open();
    button(target, "Run")!.click();
    await settle();
    expect(target.textContent).toContain("boom");
    expect(target.textContent).toContain("The output was cut at its limit.");
    invoke.mockResolvedValue({ output: "", error: null, truncated: false });
    button(target, "Run")!.click();
    await settle();
    expect(target.textContent).toContain("The script printed nothing.");
  });

  it("disables Run while running, enables Stop, and Stop calls the runner", async () => {
    let finish!: (v: unknown) => void;
    invoke.mockImplementation((cmd: string) =>
      cmd === "run_script" ? new Promise((r) => (finish = r)) : Promise.resolve(),
    );
    const target = await open();
    expect(button(target, "Stop")!.disabled).toBe(true);
    button(target, "Run")!.click();
    await new Promise((resolve) => setTimeout(resolve, 250)); // long enough to show as running
    flushSync();
    expect(button(target, "Running")!.disabled).toBe(true);
    expect(button(target, "Stop")!.disabled).toBe(false);
    button(target, "Stop")!.click();
    expect(invoke).toHaveBeenCalledWith("stop_script");
    finish({ output: "", error: "stopped", truncated: false });
    await settle();
    expect(button(target, "Run")!.disabled).toBe(false);
  });

  it("shows the failure of a refused run and lets the user run again", async () => {
    invoke.mockRejectedValueOnce({ message: "another script is running" });
    const target = await open();
    button(target, "Run")!.click();
    await settle();
    expect(target.textContent).toContain("another script is running");
    expect(button(target, "Run")!.disabled).toBe(false);
  });

  it("keeps the text of each language while the app is open, and switches the editor with the language", async () => {
    const target = await open();
    view(target).dispatch({ changes: { from: 0, insert: "-- mine\n" } });
    expect(scratch.source.lua.startsWith("-- mine\n")).toBe(true);
    const select = target.querySelector("select")!;
    select.value = "javascript";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(view(target).state.doc.toString()).toBe(defaults.javascript);
    select.value = "lua";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(view(target).state.doc.toString().startsWith("-- mine\n")).toBe(true);
  });

  it("stops a running script when the screen is left", async () => {
    invoke.mockImplementation((cmd: string) => (cmd === "run_script" ? new Promise(() => {}) : Promise.resolve()));
    const target = await open();
    button(target, "Run")!.click();
    flushSync();
    unmount(mounted.pop()!);
    expect(invoke).toHaveBeenCalledWith("stop_script");
    target.remove();
  });

  it("gives the language choice the focus back after the editor is rebuilt", async () => {
    const target = await open();
    const select = target.querySelector("select")!;
    select.focus();
    select.value = "javascript";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(document.activeElement).toBe(target.querySelector("select"));
  });
  it("offers the examples of the chosen language, fills the editor from one, and keeps the language and the text kept for it", async () => {
    const target = await open();
    const picker = () => target.querySelector<HTMLButtonElement>("[aria-haspopup]")!;
    picker().click();
    await settle();
    expect(target.querySelector('[data-example="coroutines"]')).not.toBeNull();
    expect(target.querySelector('[data-example="classes"]')).toBeNull();
    // The starting text is replaced without a question.
    (target.querySelector('[data-example="coroutines"]') as HTMLButtonElement).click();
    await settle();
    expect(target.querySelector("[role=alert]")).toBeNull();
    expect(scratch.source.lua).toContain("coroutine");
    expect(scratch.language).toBe("lua");
    expect(invoke).not.toHaveBeenCalled();
    const select = target.querySelector("select")!;
    select.value = "javascript";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    picker().click();
    await settle();
    expect(target.querySelector('[data-example="classes"]')).not.toBeNull();
    expect(target.querySelector('[data-example="coroutines"]')).toBeNull();
    expect(scratch.source.javascript).toBe(defaults.javascript);
  });
});

describe("code opened from a note", () => {
  async function openWith(language: "lua" | "javascript", text: string) {
    const target = document.body.appendChild(document.createElement("div"));
    const taken = vi.fn();
    mounted.push(mount(Scratchpad, { target, props: { saved: () => {}, incoming: { language, text }, taken } }));
    await settle();
    flushSync();
    return { target, taken };
  }
  const confirm = (target: HTMLElement) => target.querySelector<HTMLElement>("[role=alertdialog]");

  it("replaces the starting text once the editor is there, in one change Undo takes back, and runs nothing", async () => {
    const { target, taken } = await openWith("lua", "print('from the note')");
    expect(view(target).state.doc.toString()).toBe("print('from the note')");
    expect(scratch.source.lua).toBe("print('from the note')");
    expect(confirm(target)).toBeNull();
    expect(taken).toHaveBeenCalledTimes(1);
    undo(view(target));
    expect(view(target).state.doc.toString()).toBe(STARTER.lua);
    expect(invoke).not.toHaveBeenCalled();
  });

  it("takes the code at once, so leaving before the editor is there brings nothing back later", () => {
    const target = document.body.appendChild(document.createElement("div"));
    const taken = vi.fn();
    const page = mount(Scratchpad, {
      target,
      props: { saved: () => {}, incoming: { language: "lua", text: "print(6)" }, taken },
    });
    flushSync();
    expect(taken).toHaveBeenCalledTimes(1);
    unmount(page);
  });

  it("asks before replacing text the user changed, and Escape changes nothing", async () => {
    scratch.source.lua = "-- my own work\n";
    const { target } = await openWith("lua", "print(2)");
    expect(view(target).state.doc.toString()).toBe("-- my own work\n");
    const box = confirm(target)!;
    expect(box.textContent).toContain(t("noteCode.replaceAsk"));
    expect(document.activeElement).toBe(box.querySelector("[data-cancel]"));
    box.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    flushSync();
    expect(confirm(target)).toBeNull();
    expect(scratch.source.lua).toBe("-- my own work\n");
  });

  it("replaces changed text after Replace, and Undo brings it back", async () => {
    scratch.source.lua = "-- my own work\n";
    const { target } = await openWith("lua", "print(3)");
    confirm(target)!.querySelector<HTMLButtonElement>("[data-replace]")!.click();
    flushSync();
    expect(scratch.source.lua).toBe("print(3)");
    undo(view(target));
    expect(scratch.source.lua).toBe("-- my own work\n");
  });

  it("asks nothing when the editor already holds the same code", async () => {
    scratch.source.lua = "print(4)";
    const { target } = await openWith("lua", "print(4)");
    expect(confirm(target)).toBeNull();
    expect(view(target).state.doc.toString()).toBe("print(4)");
  });

  it("switches to JavaScript for JavaScript code and leaves the Lua text alone", async () => {
    scratch.source.lua = "-- keep me\n";
    const { target } = await openWith("javascript", "console.log(5)");
    expect(scratch.language).toBe("javascript");
    expect(target.querySelector("select")!.value).toBe("javascript");
    expect(scratch.source.javascript).toBe("console.log(5)");
    expect(scratch.source.lua).toBe("-- keep me\n");
  });
});
