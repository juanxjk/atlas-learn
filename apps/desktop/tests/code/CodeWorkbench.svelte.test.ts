// @vitest-environment jsdom
import { undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import CodeWorkbench from "$lib/code/CodeWorkbench.svelte";
import { editorPrefs, setWrap, WRAP_KEY } from "$lib/code/editorPrefs.svelte";
import { setLocale } from "$lib/i18n.svelte";
import { createRunSession } from "$lib/code/runSession.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 40));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue({ output: "", error: null, truncated: false });
  setLocale("en");
  setWrap(false);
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
  const run = vi.fn();
  const state = $state({ initial: "", change: () => {}, session, run, ...props });
  mounted.push(mount(CodeWorkbench, { target, props: state }));
  await settle();
  return { target, session, run, state };
}
const view = (target: HTMLElement) => EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;
const bar = (target: HTMLElement) => target.querySelector<HTMLElement>(".statusbar")!;
const button = (target: HTMLElement, label: string) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent?.trim().startsWith(label));

describe("code workbench status bar", () => {
  it("shows the language of a script and of a file, and plain text for the rest", async () => {
    expect(bar((await open({ language: "lua" })).target).textContent).toContain("Lua");
    expect(bar((await open({ language: "javascript" })).target).textContent).toContain("JavaScript");
    expect(bar((await open({ filename: "a.mjs" })).target).textContent).toContain("JavaScript");
    expect(bar((await open({ filename: "notes.md" })).target).textContent).toContain("Plain text");
  });

  it("names a file by its real extension when the name has a direction override", async () => {
    expect(bar((await open({ filename: "main\u202Eaul.js" })).target).textContent).toContain("JavaScript");
  });

  it("starts an empty file at line 1, column 1, 0 bytes, LF", async () => {
    const { target } = await open({ filename: "a.txt" });
    const text = bar(target).textContent ?? "";
    expect(text).toContain("Line 1, column 1");
    expect(text).toContain("0 bytes");
    expect(text).toContain("LF");
  });

  it("follows the cursor as it moves, not only when the text changes", async () => {
    const { target } = await open({ initial: "ab\ncdef" });
    view(target).dispatch({ selection: { anchor: 6 } });
    flushSync();
    expect(bar(target).textContent).toContain("Line 2, column 4");
    view(target).dispatch({ selection: { anchor: 0 } });
    flushSync();
    expect(bar(target).textContent).toContain("Line 1, column 1");
  });

  it("counts an emoji as one column", async () => {
    const { target } = await open({ initial: "😀x" });
    view(target).dispatch({ selection: { anchor: 3 } });
    flushSync();
    expect(bar(target).textContent).toContain("Line 1, column 3");
  });

  it("names CRLF, and says mixed for a file that is only shown", async () => {
    expect(bar((await open({ initial: "a\r\nb", filename: "a.txt" })).target).textContent).toContain("CRLF");
    expect(bar((await open({ initial: "a\r\nb\nc", filename: "a.txt" })).target).textContent).toContain(
      "Mixed line breaks",
    );
  });

  it("shows a size with thousands separators in the interface language, and is not a live region", async () => {
    setLocale("pt-BR");
    const { target } = await open({ initial: "a".repeat(1234) });
    expect(bar(target).textContent).toContain("1.234 bytes");
    expect(bar(target).closest("[aria-live]")).toBeNull();
    expect(bar(target).getAttribute("aria-live")).toBeNull();
  });
});

describe("code workbench limits", () => {
  const big = (n: number) => "a".repeat(n);

  it("allows Run up to the runner's limit and not one byte over", async () => {
    const at = await open({ initial: big(102_400) });
    expect(button(at.target, "Run")!.disabled).toBe(false);
    const over = await open({ initial: big(102_401) });
    expect(button(over.target, "Run")!.disabled).toBe(true);
    expect(over.target.textContent).toContain("Too long to run");
  });

  it("does not run on Mod-Enter over the limit", async () => {
    const { target, run } = await open({ initial: big(102_401) });
    view(target).contentDOM.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true, cancelable: true }),
    );
    expect(run).not.toHaveBeenCalled();
  });

  it("warns about the saved-file limit only for a file, from 100,001 bytes", async () => {
    const at = await open({ initial: big(100_000), saved: true });
    expect(at.target.textContent).not.toContain("Too long to save");
    const over = await open({ initial: big(100_001), saved: true });
    expect(over.target.textContent).toContain("Too long to save");
    expect(button(over.target, "Run")!.disabled).toBe(false);
    const script = await open({ initial: big(100_001) });
    expect(script.target.textContent).not.toContain("Too long to save");
  });

  it("counts bytes, not characters: 33,334 euro signs are over 100,000", async () => {
    const { target } = await open({ initial: "€".repeat(33_334), saved: true });
    expect(target.textContent).toContain("Too long to save");
  });

  it("holds Run for the reason it is given, and says why", async () => {
    const { target, run } = await open({ runBlocked: "Read the code first." });
    expect(button(target, "Run")!.disabled).toBe(true);
    expect(target.textContent).toContain("Read the code first.");
    view(target).contentDOM.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true, cancelable: true }),
    );
    expect(run).not.toHaveBeenCalled();
  });
});

describe("code workbench wrap", () => {
  it("wraps without remounting, keeps undo, reports no change and remembers the choice", async () => {
    const change = vi.fn();
    const { target } = await open({ initial: "x", change });
    const v = view(target);
    v.dispatch({ changes: { from: 1, insert: "y" }, userEvent: "input.type" });
    expect(change).toHaveBeenCalledTimes(1);
    const box = target.querySelector<HTMLInputElement>('.statusbar input[type="checkbox"]')!;
    box.click();
    flushSync();
    await settle();
    expect(editorPrefs.wrap).toBe(true);
    expect(localStorage.getItem(WRAP_KEY)).toBe("on");
    expect(view(target)).toBe(v);
    expect(target.querySelector(".cm-lineWrapping")).not.toBeNull();
    expect(change).toHaveBeenCalledTimes(1);
    undo(v);
    expect(v.state.doc.toString()).toBe("x");
  });
});

describe("code workbench buttons", () => {
  it("runs on the button and stops through the session", async () => {
    const { target, run, session } = await open();
    button(target, "Run")!.click();
    expect(run).toHaveBeenCalledTimes(1);
    expect(button(target, "Stop")!.disabled).toBe(true);
    let finish!: (v: unknown) => void;
    invoke.mockImplementation((cmd: string) =>
      cmd === "run_script" ? new Promise((r) => (finish = r)) : Promise.resolve(),
    );
    const pending = session.script("lua", "x");
    flushSync();
    // A quick run changes nothing on screen.
    expect(button(target, "Stop")!.disabled).toBe(true);
    await new Promise((resolve) => setTimeout(resolve, 250)); // long enough to show as running
    flushSync();
    expect(button(target, "Stop")!.disabled).toBe(false);
    expect(button(target, "Running")!.disabled).toBe(true);
    button(target, "Stop")!.click();
    expect(invoke).toHaveBeenCalledWith("stop_script");
    finish({ output: "", error: "stopped", truncated: false });
    await pending;
  });
});
