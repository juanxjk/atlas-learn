// @vitest-environment jsdom
import { undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import CodeWorkbench from "$lib/code/CodeWorkbench.svelte";
import { examplesFor, loadExample } from "$lib/code/examples";
import { setLocale } from "$lib/i18n.svelte";
import { createRunSession } from "$lib/code/runSession.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = (ms = 60) => new Promise((resolve) => setTimeout(resolve, ms));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue({ output: "", error: null, truncated: false });
  setLocale("en");
  localStorage.clear();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

type Props = Record<string, unknown>;
async function open(props: Props = {}) {
  const target = document.body.appendChild(document.createElement("div"));
  const session = createRunSession();
  const change = vi.fn();
  const state = $state({
    initial: "",
    change,
    session,
    run: vi.fn(),
    examples: { starter: "start\n" },
    language: "lua",
    active: true,
    ...props,
  });
  mounted.push(mount(CodeWorkbench, { target, props: state }));
  await settle();
  return { target, session, change, state };
}
const view = (target: HTMLElement) => EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;
const trigger = (target: HTMLElement) => target.querySelector<HTMLButtonElement>("[aria-haspopup]")!;
const items = (target: HTMLElement) => [...target.querySelectorAll<HTMLButtonElement>("[data-example]")];
const item = (target: HTMLElement, id: string) => target.querySelector<HTMLButtonElement>(`[data-example="${id}"]`)!;
const key = (el: Element, k: string, init: KeyboardEventInit = {}) => {
  el.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...init }));
  flushSync();
};
async function menu(target: HTMLElement) {
  trigger(target).click();
  await settle(10);
}
async function choose(target: HTMLElement, id: string) {
  item(target, id).click();
  // The examples are modules loaded on demand, which takes as long as the machine takes: wait for the answer,
  // either the question or the closed menu, with the focus where each puts it.
  await vi.waitFor(
    () => {
      const cancel = target.querySelector("[data-cancel]");
      if (!cancel) expect(trigger(target).getAttribute("aria-expanded")).toBe("false");
      expect(document.activeElement).toBe(cancel ?? trigger(target));
    },
    { timeout: 20_000 },
  );
}
const text = (target: HTMLElement) => view(target).state.doc.toString();

describe("example picker", () => {
  it("lists the examples of the language in use and no others, with titles and descriptions", async () => {
    const lua = await open({ language: "lua" });
    await menu(lua.target);
    expect(items(lua.target).map((b) => b.dataset.example)).toEqual(examplesFor("lua").map((e) => e.id));
    expect(lua.target.textContent).toContain("Values and types");
    expect(lua.target.textContent).toContain("The eight basic types");
    const js = await open({ language: "javascript" });
    await menu(js.target);
    expect(items(js.target).map((b) => b.dataset.example)).toEqual(examplesFor("javascript").map((e) => e.id));
  });

  it("is absent when the screen gives no examples, as on the challenge page", async () => {
    const { target } = await open({ examples: undefined });
    expect(target.querySelector("[aria-haspopup]")).toBeNull();
  });

  it("replaces an empty editor at once, puts the cursor at the start, and Undo brings the empty text back", async () => {
    const { target, change } = await open();
    await menu(target);
    await choose(target, "tables");
    expect(text(target)).toBe((await loadExample({ language: "lua", id: "tables" })).replace(/\r\n/g, "\n"));
    expect(target.querySelector("[role=alert]")).toBeNull();
    expect(view(target).state.selection.main.head).toBe(0);
    expect(change).toHaveBeenLastCalledWith(await loadExample({ language: "lua", id: "tables" }));
    expect(target.querySelector("[aria-haspopup]")!.getAttribute("aria-expanded")).toBe("false");
    expect(document.activeElement).toBe(trigger(target));
    undo(view(target));
    flushSync();
    expect(text(target)).toBe("");
  });

  it("replaces the starting text, a blank text and another example without asking", async () => {
    const start = await open({ initial: "start\n" });
    await menu(start.target);
    await choose(start.target, "tables");
    expect(text(start.target)).not.toBe("start\n");
    // Another shipped example, then the same one again.
    await menu(start.target);
    await choose(start.target, "coroutines");
    expect(start.target.querySelector("[role=alert]")).toBeNull();
    expect(text(start.target)).toBe(await loadExample({ language: "lua", id: "coroutines" }));
    await menu(start.target);
    await choose(start.target, "coroutines");
    expect(start.target.querySelector("[role=alert]")).toBeNull();
    const blank = await open({ initial: " \n\t" });
    await menu(blank.target);
    await choose(blank.target, "tables");
    expect(blank.target.querySelector("[role=alert]")).toBeNull();
    expect(text(blank.target).length).toBeGreaterThan(20);
  });

  it("asks first when the user changed the text, and Replace puts the example in with one Undo step back", async () => {
    const { target } = await open({ initial: "print('mine')" });
    await menu(target);
    await choose(target, "tables");
    const ask = target.querySelector("[role=alert]")!;
    expect(ask.textContent).toContain('Replace your text with "Tables');
    expect(text(target)).toBe("print('mine')");
    expect(document.activeElement).toBe(target.querySelector("[data-cancel]"));
    (target.querySelector("[data-replace]") as HTMLButtonElement).click();
    await settle(10);
    expect(text(target)).not.toBe("print('mine')");
    undo(view(target));
    flushSync();
    expect(text(target)).toBe("print('mine')");
  });

  it("keeps Tab inside the confirm step", async () => {
    const { target } = await open({ initial: "x = 1" });
    await menu(target);
    await choose(target, "tables");
    const cancel = target.querySelector<HTMLElement>("[data-cancel]")!;
    const replace = target.querySelector<HTMLElement>("[data-replace]")!;
    key(cancel, "Tab");
    expect(document.activeElement).toBe(replace);
    key(replace, "Tab");
    expect(document.activeElement).toBe(cancel);
    key(cancel, "Tab", { shiftKey: true });
    expect(document.activeElement).toBe(replace);
  });

  it("cancels on Escape and on Cancel, returns focus to the button and leaves the text", async () => {
    const { target } = await open({ initial: "x = 1" });
    await menu(target);
    await choose(target, "tables");
    key(target.querySelector("[data-cancel]")!, "Escape");
    await settle(10);
    expect(text(target)).toBe("x = 1");
    expect(target.querySelector("[role=alert]")).toBeNull();
    expect(document.activeElement).toBe(trigger(target));
    await menu(target);
    await choose(target, "tables");
    (target.querySelector("[data-cancel]") as HTMLButtonElement).click();
    await settle(10);
    expect(text(target)).toBe("x = 1");
    expect(document.activeElement).toBe(trigger(target));
  });

  it("closes the menu with Escape and moves between examples with the arrow keys", async () => {
    const { target } = await open();
    await menu(target);
    const all = items(target);
    expect(document.activeElement).toBe(all[0]);
    key(all[0], "ArrowDown");
    expect(document.activeElement).toBe(all[1]);
    key(all[1], "ArrowUp");
    key(all[0], "ArrowUp");
    expect(document.activeElement).toBe(all[all.length - 1]);
    key(document.activeElement!, "Escape");
    await settle(10);
    expect(items(target)).toHaveLength(0);
    expect(document.activeElement).toBe(trigger(target));
  });

  it("never runs anything, and changes neither the file name nor the language", async () => {
    const { target } = await open({ filename: "main.lua", initial: "" });
    await menu(target);
    await choose(target, "tables");
    expect(invoke).not.toHaveBeenCalled();
    expect(target.querySelector(".statusbar")!.textContent).toContain("Lua");
  });

  it("is disabled while a script runs, and works again after", async () => {
    const { target, session } = await open();
    let finish!: () => void;
    const running = session.start(() => new Promise<void>((resolve) => (finish = resolve)));
    await new Promise((resolve) => setTimeout(resolve, 250)); // long enough to show as running
    flushSync();
    expect(trigger(target).disabled).toBe(true);
    expect(trigger(target).title).toContain("Wait for the script");
    finish();
    await running;
    await settle(10);
    expect(trigger(target).disabled).toBe(false);
  });

  it("closes an open menu when a script starts", async () => {
    const { target, session } = await open();
    await menu(target);
    const running = session.start(() => new Promise<void>(() => {}));
    void running;
    await new Promise((resolve) => setTimeout(resolve, 250)); // long enough to show as running
    await settle(10);
    expect(items(target)).toHaveLength(0);
  });

  it("is disabled for a locked file and for a file the runner cannot run, and says why", async () => {
    const locked = await open({ filename: "a.lua", initial: "a\r\nb\nc" });
    expect(trigger(locked.target).disabled).toBe(true);
    expect(trigger(locked.target).title).toContain("line breaks");
    expect(text(locked.target)).toBe("a\nb\nc");
    const plain = await open({ filename: "notes.md", language: "" });
    expect(trigger(plain.target).disabled).toBe(true);
    expect(trigger(plain.target).title).toBe("Examples are for Lua and JavaScript files.");
  });

  it("is disabled while the editor is out of sight", async () => {
    const { target, state } = await open();
    state.active = false;
    flushSync();
    expect(trigger(target).disabled).toBe(true);
    state.active = true;
    flushSync();
    expect(trigger(target).disabled).toBe(false);
  });

  it("writes the example with the file's CRLF, so the file stays one kind of line break", async () => {
    const { target, change } = await open({ filename: "main.lua", initial: "a\r\nb\r\n" });
    await menu(target);
    await choose(target, "tables");
    (target.querySelector("[data-replace]") as HTMLButtonElement).click();
    await settle(10);
    const last = change.mock.calls.at(-1)![0] as string;
    expect(last).toMatch(/\r\n/);
    expect(last.replace(/\r\n/g, "")).not.toMatch(/[\r\n]/);
    expect(target.querySelector(".statusbar")!.textContent).toContain("CRLF");
    const lf = (await loadExample({ language: "lua", id: "tables" })).replace(/\r\n/g, "\n");
    expect(last).toBe(lf.replace(/\n/g, "\r\n"));
  });

  it("follows a change of language without reopening", async () => {
    const { target, state } = await open();
    state.language = "javascript";
    flushSync();
    await menu(target);
    expect(items(target).map((b) => b.dataset.example)).toEqual(examplesFor("javascript").map((e) => e.id));
  });

  it("is translated, in pt-BR and es", async () => {
    setLocale("pt-BR");
    const pt = await open();
    expect(trigger(pt.target).textContent).toContain("Exemplos");
    await menu(pt.target);
    expect(pt.target.textContent).toContain("Valores e tipos");
    setLocale("es");
    const es = await open();
    expect(trigger(es.target).textContent).toContain("Ejemplos");
    await menu(es.target);
    expect(es.target.textContent).toContain("Valores y tipos");
  });
});
