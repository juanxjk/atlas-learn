// @vitest-environment jsdom
// The Run button under the code blocks of notes in Browse: nothing runs unless it is pressed, one run at a time for the
// page, and the buttons never get in the way of highlights.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const api = {
  highlightNotes: vi.fn(async () => [] as { id: string; note: string }[]),
  setHighlightNotes: vi.fn(async () => {}),
  highlightCardsMade: vi.fn(async () => [] as number[]),
  createHighlightCards: vi.fn(async () => ({ added: 0, skipped: 0 })),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));
// The real tick, watched: how often the page reads it.
vi.mock("$lib/code/noteConsent.svelte", async (importOriginal) => {
  const real = await importOriginal<typeof import("$lib/code/noteConsent.svelte")>();
  return { ...real, hasRead: vi.fn(real.hasRead) };
});

import { defaultColor } from "$lib/highlights/defaultColor.svelte";
import { drafts } from "$lib/drafts.svelte";
import { setLocale, t } from "$lib/i18n.svelte";
import type { CodeBlock } from "$lib/markdown/markdown";
import { createNoteCode, fileNameFor, runBlocked, type NoteCode } from "$lib/code/noteCode.svelte";
import { hasRead } from "$lib/code/noteConsent.svelte";
import NoteHighlights from "$lib/highlights/NoteHighlights.svelte";
import { sentenceOfMark } from "$lib/highlights/sentences";

Range.prototype.getBoundingClientRect = () => new DOMRect(300, 200, 60, 18);
Element.prototype.scrollIntoView ??= () => {};
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
/** A right-to-left override, written so the compiler does not take it for a trick in this file. */
const RLO = String.fromCharCode(0x202e);
const ok = (output: string) => ({ output, error: null, truncated: false });
const runs = () => invoke.mock.calls.filter(([cmd]) => cmd === "run_script");
const stops = () => invoke.mock.calls.filter(([cmd]) => cmd === "stop_script").length;

/** Runs that the test finishes by hand, in the order they started. */
function hold() {
  const waiting: ((value: unknown) => void)[] = [];
  const failing: ((reason: unknown) => void)[] = [];
  invoke.mockImplementation((cmd: string) =>
    cmd === "run_script"
      ? new Promise((resolve, reject) => (waiting.push(resolve), failing.push(reject)))
      : Promise.resolve(),
  );
  return {
    finish: async (value: unknown) => {
      waiting.shift()!(value);
      failing.shift();
      await settle();
      flushSync();
    },
    fail: async (reason: unknown) => {
      waiting.shift();
      failing.shift()!(reason);
      await settle();
      flushSync();
    },
  };
}

let code: NoteCode;
let own: ReturnType<typeof vi.fn<(id: number, revision: number) => Promise<boolean>>>;
const opened = vi.fn((_block: CodeBlock) => {});
const mounted: ReturnType<typeof mount>[] = [];
const change = vi.fn(async (_body: string) => {});

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => (cmd === "run_script" ? ok("") : undefined));
  change.mockReset();
  change.mockImplementation(async () => {});
  own = vi.fn(async () => true);
  opened.mockReset();
  code = createNoteCode({
    noteOwn: (id, revision) => own(id, revision),
    profile: () => "p",
    open: (block) => opened(block),
  });
  for (const key of Object.keys(drafts.accepted)) delete drafts.accepted[key];
  defaultColor.marker = false;
  defaultColor.eraser = false;
  setLocale("en");
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  code.dispose();
  document.body.innerHTML = "";
  window.getSelection()?.removeAllRanges();
});

type Shown = { id: number; revision: number; source: string };
/** Mounts notes as Browse does: one page, one set of tools for all of them. Stored text comes back as the new source. */
async function open(...sources: string[]) {
  const target = document.body.appendChild(document.createElement("div"));
  const notes: Shown[] = [];
  for (const [i, source] of sources.entries()) {
    const note = $state({ id: i + 1, revision: 1, source });
    notes.push(note);
    const holder = target.appendChild(document.createElement("article"));
    holder.dataset.note = String(note.id);
    mounted.push(
      mount(NoteHighlights, {
        target: holder,
        props: {
          get itemId() {
            return note.id;
          },
          get revision() {
            return note.revision;
          },
          get source() {
            return note.source;
          },
          change: async (body: string) => {
            await change(body);
            note.source = body;
            note.revision++;
          },
          code,
        },
      }),
    );
  }
  await settle();
  flushSync();
  return { target, notes };
}
/** Waits until a run has lasted long enough to show as running. */
const slowRun = async () => {
  await new Promise((resolve) => setTimeout(resolve, 250));
  flushSync();
};
const tools = (root: ParentNode) => [...root.querySelectorAll<HTMLElement>("[data-note-ui]")];
const runOf = (root: ParentNode, at = 0) => tools(root)[at].querySelector<HTMLButtonElement>("[data-part=run]")!;
const openOf = (root: ParentNode, at = 0) => tools(root)[at].querySelector<HTMLButtonElement>("[data-part=open]")!;
const press = async (button: HTMLElement) => {
  button.click();
  await settle();
  flushSync();
};
/** Sets the source of a note as an edit elsewhere would, and lets it render. */
async function rewrite(note: Shown, source: string) {
  note.source = source;
  note.revision++;
  await settle();
  flushSync();
}
function selectText(root: HTMLElement, from: string, to = from, release = true) {
  const box = root.querySelector("[role=region]")!;
  const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) nodes.push(n as Text);
  const whole = nodes.map((n) => n.data).join("");
  const a = whole.indexOf(from);
  const b = whole.indexOf(to, a) + to.length;
  const point = (offset: number, end: boolean) => {
    let seen = 0;
    for (const n of nodes) {
      if (offset < seen + n.data.length || (end && offset === seen + n.data.length)) return [n, offset - seen] as const;
      seen += n.data.length;
    }
    return [nodes[nodes.length - 1], nodes[nodes.length - 1].data.length] as const;
  };
  const range = document.createRange();
  range.setStart(...point(a, false));
  range.setEnd(...point(b, true));
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(range);
  if (release) document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
  flushSync();
}
const toolbar = (root: HTMLElement) => root.querySelector<HTMLElement>("[role=toolbar]");
const key = (target: Element, name: string) =>
  target.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }));

describe("running a code block of a note", () => {
  it("runs a Lua block only when Run is pressed and shows its output as plain text", async () => {
    invoke.mockImplementation(async (cmd: string) =>
      cmd === "run_script" ? ok(`<b>bold</b> ${RLO}right`) : undefined,
    );
    const { target } = await open("Intro\n\n```lua\nprint(1)\n```\n\nAfter");
    expect(runs()).toEqual([]);
    expect(tools(target)).toHaveLength(1);
    // The tools sit right after the code, so they come after it in the tab order.
    expect(tools(target)[0].previousElementSibling?.tagName).toBe("PRE");
    await press(runOf(target));
    expect(runs()).toEqual([["run_script", { language: "lua", source: "print(1)" }]]);
    const output = tools(target)[0].querySelector("section")!;
    expect(output.getAttribute("aria-label")).toBe(t("noteCode.output", { language: "Lua" }));
    expect(output.textContent).toContain(`<b>bold</b> ${RLO}right`);
    expect(output.querySelector("b")).toBeNull();
    // A short status for a screen reader, not the whole output.
    expect(output.querySelector("[role=status]")?.textContent).toBe(t("run.finished"));
  });

  it("runs JavaScript in JavaScript, and gives no Run to other languages or to indented code", async () => {
    const { target } = await open(
      "```js\nconsole.log(1)\n```\n\n```python\nprint(1)\n```\n\n    indented\n\n```\nplain\n```",
    );
    // Every fenced block can be opened; only the JavaScript one runs, and the others say nothing about running.
    expect(tools(target)).toHaveLength(3);
    expect(tools(target).map((t) => !!t.querySelector("[data-part=run]"))).toEqual([true, false, false]);
    expect(tools(target)[1].textContent).not.toContain(t("run.notRunnable"));
    expect(tools(target)[1].querySelector("[role=group]")?.getAttribute("aria-label")).toBe(
      t("noteCode.tools", { language: "Python" }),
    );
    expect(tools(target)[2].querySelector("[role=group]")?.getAttribute("aria-label")).toBe(t("noteCode.toolsPlain"));
    expect(tools(target)[0].querySelector("[role=group]")?.getAttribute("aria-label")).toBe(
      t("noteCode.tools", { language: "JavaScript" }),
    );
    await press(runOf(target));
    expect(runs()).toEqual([["run_script", { language: "javascript", source: "console.log(1)" }]]);
  });

  it("runs nothing on render, on a new render, or on scroll", async () => {
    const { target, notes } = await open("```lua\nprint(1)\n```\n\nSome words");
    await rewrite(notes[0], "```lua\nprint(1)\n```\n\nSome ==words==");
    window.dispatchEvent(new Event("scroll"));
    window.dispatchEvent(new Event("resize"));
    await settle();
    expect(tools(target)).toHaveLength(1);
    expect(runs()).toEqual([]);
  });

  it("shows an empty run as printing nothing, without failing", async () => {
    const { target } = await open("```lua\n```");
    await press(runOf(target));
    expect(runs()).toEqual([["run_script", { language: "lua", source: "" }]]);
    expect(tools(target)[0].textContent).toContain(t("scratch.nothing"));
  });

  it("translates a timeout, says when the output was cut, and shows an error as text", async () => {
    invoke.mockImplementation(async (cmd: string) =>
      cmd === "run_script"
        ? { output: "x".repeat(10), error: "took too long and was stopped", truncated: true }
        : undefined,
    );
    const { target } = await open("```lua\nwhile true do end\n```\n\n```js\nthrow 1\n```");
    await press(runOf(target, 0));
    expect(tools(target)[0].textContent).toContain(t("run.timedOut"));
    expect(tools(target)[0].textContent).toContain(t("scratch.truncated"));
    invoke.mockImplementation(async (cmd: string) =>
      cmd === "run_script" ? { output: "", error: `<b>boom</b>${RLO}`, truncated: false } : undefined,
    );
    await press(runOf(target, 1));
    expect(tools(target)[1].textContent).toContain(`<b>boom</b>${RLO}`);
    expect(tools(target)[1].querySelector("b")).toBeNull();
    expect(tools(target)[1].querySelector("[role=status]")?.textContent).toBe(t("run.failed"));
  });
});

describe("one run at a time for the page", () => {
  it("disables every Run while one runs, and the running one is Stop on the same button", async () => {
    const held = hold();
    const { target } = await open("```lua\nA()\n```", "```js\nB()\n```");
    const [a, b] = [runOf(target, 0), runOf(target, 1)];
    a.focus();
    await press(a);
    await slowRun();
    expect(a.textContent?.trim()).toBe(t("scratch.stop"));
    expect(document.activeElement).toBe(a);
    expect(b.getAttribute("aria-disabled")).toBe("true");
    await press(b);
    expect(runs()).toHaveLength(1);
    // Stop is the same button: the focus never moves.
    await press(a);
    expect(stops()).toBe(1);
    await held.finish({ output: "", error: "stopped", truncated: false });
    expect(a.textContent?.trim()).toBe(t("scratch.run"));
    expect(document.activeElement).toBe(a);
    expect(tools(target)[0].textContent).toContain(t("run.stopped"));
    expect(b.hasAttribute("aria-disabled")).toBe(false);
  });

  it("does not flicker on a quick run: no Stop, no dimming, and the old output stays until the new one", async () => {
    const held = hold();
    const { target } = await open("```lua\nA()\n```", "```lua\nB()\n```");
    await press(runOf(target, 0));
    await held.finish(ok("first"));
    await press(runOf(target, 0));
    expect(runOf(target, 0).textContent?.trim()).toBe(t("scratch.run"));
    expect(runOf(target, 1).hasAttribute("aria-disabled")).toBe(false);
    expect(tools(target)[0].textContent).toContain("first");
    await slowRun();
    expect(runOf(target, 0).textContent?.trim()).toBe(t("scratch.stop"));
    expect(tools(target)[0].textContent).not.toContain("first");
    await held.finish(ok("second"));
    expect(tools(target)[0].textContent).toContain("second");
  });

  it("shows a refusal from the runner under the block it was for, in the interface language", async () => {
    const held = hold();
    const { target } = await open("```lua\nA()\n```", "```js\nB()\n```");
    await press(runOf(target, 1));
    await held.fail({ code: "script_busy", message: "a script is already running" });
    expect(tools(target)[1].textContent).toContain(t("error.script_busy"));
    expect(tools(target)[0].querySelector("section")).toBeNull();
    // A run is possible again.
    expect(runOf(target, 0).hasAttribute("aria-disabled")).toBe(false);
  });

  it("keeps a run and its output through a highlight and its Undo", async () => {
    const held = hold();
    const { target, notes } = await open("Some words\n\n```lua\nprint(1)\n```");
    await press(runOf(target));
    await rewrite(notes[0], "Some ==words==\n\n```lua\nprint(1)\n```");
    await slowRun();
    expect(stops()).toBe(0);
    expect(runOf(target).textContent?.trim()).toBe(t("scratch.stop"));
    await held.finish(ok("one"));
    expect(tools(target)[0].textContent).toContain("one");
    await rewrite(notes[0], "Some words\n\n```lua\nprint(1)\n```");
    expect(tools(target)[0].textContent).toContain("one");
  });

  it("drops the output, and a late result, of a block whose text was saved changed; the other blocks keep theirs", async () => {
    const held = hold();
    const { target, notes } = await open("```lua\nfirst()\n```\n\n```lua\nsecond()\n```");
    await press(runOf(target, 1));
    await held.finish(ok("second out"));
    await press(runOf(target, 0));
    await rewrite(notes[0], "```lua\nfirst(changed)\n```\n\n```lua\nsecond()\n```");
    // The block that ran is gone, so its run is stopped; its result is dropped when it comes.
    expect(stops()).toBe(1);
    await held.finish(ok("first out"));
    expect(target.textContent).not.toContain("first out");
    expect(tools(target)[0].querySelector("section")).toBeNull();
    expect(tools(target)[1].textContent).toContain("second out");
  });

  it("stops once and drops the late result when the list is left for an editor, or the page is left", async () => {
    const held = hold();
    const { target } = await open("```lua\nprint(1)\n```");
    await press(runOf(target));
    code.leave();
    expect(stops()).toBe(1);
    await held.finish(ok("late"));
    expect(target.textContent).not.toContain("late");
    // The page can run again afterwards.
    await press(runOf(target));
    expect(runs()).toHaveLength(2);
    code.dispose();
    expect(stops()).toBe(2);
    await held.finish(ok("later"));
    expect(target.textContent).not.toContain("later");
  });

  it("keeps the tools of a note that was read again unchanged", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    // As Browse reads its list again: a new object with the same note.
    let item = $state({ id: 1, revision: 1, body: "```lua\nprint(1)\n```" });
    mounted.push(
      mount(NoteHighlights, {
        target,
        props: {
          get itemId() {
            return item.id;
          },
          get revision() {
            return item.revision;
          },
          get source() {
            return item.body;
          },
          change: async () => {},
          code,
        },
      }),
    );
    await settle();
    flushSync();
    const before = tools(target)[0];
    runOf(target).focus();
    item = { ...item };
    await settle();
    flushSync();
    expect(tools(target)[0]).toBe(before);
    expect(document.activeElement).toBe(runOf(target));
  });

  it("gives the focus back to the same tool after a new render", async () => {
    const { target, notes } = await open("Some words\n\n```lua\nprint(1)\n```");
    runOf(target).focus();
    await rewrite(notes[0], "Some ==words==\n\n```lua\nprint(1)\n```");
    expect(document.activeElement).toBe(runOf(target));
  });

  it("never takes the focus back after the user moved it to nothing, as a click on the text does", async () => {
    const { target, notes } = await open("Some words\n\n```lua\nprint(1)\n```");
    runOf(target).focus();
    // The focus leaves for no element: the tool is still there, so this was the user, not a new render.
    runOf(target).blur();
    await settle();
    expect(document.activeElement).toBe(document.body);
    await rewrite(notes[0], "Some ==words==\n\n```lua\nprint(1)\n```");
    expect(document.activeElement).toBe(document.body);
    // A tool focused again is followed again.
    runOf(target).focus();
    await rewrite(notes[0], "Some words\n\n```lua\nprint(1)\n```");
    expect(document.activeElement).toBe(runOf(target));
  });

  it("follows the interface language", async () => {
    const { target } = await open("```lua\nprint(1)\n```");
    setLocale("pt-BR");
    flushSync();
    expect(runOf(target).textContent?.trim()).toBe("Executar");
    expect(tools(target)[0].querySelector("[role=group]")?.getAttribute("aria-label")).toBe("Código Lua");
  });

  it("draws the tools of 2,000 blocks in bounded time", async () => {
    const source = Array.from({ length: 2000 }, (_, i) => `\`\`\`lua\nprint(${i})\n\`\`\``).join("\n\n");
    const start = performance.now();
    const { target } = await open(source);
    expect(tools(target)).toHaveLength(2000);
    // About 2 s on a developer's machine and 6 s on a loaded one; work that grows with the square of the blocks
    // takes twice the limit and more.
    expect(performance.now() - start).toBeLessThan(20_000);
    await press(runOf(target, 1999));
    expect(runs()).toEqual([["run_script", { language: "lua", source: "print(1999)" }]]);
  }, 60_000);
});

describe("the size of a block", () => {
  it("runs up to the runner's 102,400 bytes and says why not past them", () => {
    const tooBig = t("status.tooBigToRun", { limit: "102,400" });
    expect(runBlocked({ run: "lua", text: "a".repeat(102_400) })).toBe("");
    expect(runBlocked({ run: "lua", text: "a".repeat(102_401) })).toBe(tooBig);
    // An emoji is four bytes.
    expect(runBlocked({ run: "javascript", text: "😀".repeat(25_600) })).toBe("");
    expect(runBlocked({ run: "javascript", text: `${"😀".repeat(25_600)}a` })).toBe(tooBig);
    expect(runBlocked({ run: null, text: "x" })).toBe(t("run.notRunnable"));
  });
});

describe("code that did not start in the app", () => {
  beforeEach(() => {
    own.mockImplementation(async () => false);
    vi.mocked(hasRead).mockClear();
  });

  it("never reads the tick for the blocks of an own note", async () => {
    own.mockImplementation(async () => true);
    const { target, notes } = await open("```lua\nprint(1)\n```\n\n```js\nx\n```\n\n```python\ny\n```");
    await press(runOf(target, 0));
    await rewrite(notes[0], "==a==\n\n```lua\nprint(1)\n```\n\n```js\nx\n```\n\n```python\ny\n```");
    expect(runs()).toHaveLength(1);
    expect(hasRead).not.toHaveBeenCalled();
  });

  it("asks for the tick first, with the focus on it, and runs only while it is ticked", async () => {
    const { target } = await open("```lua\nprint(1)\n```");
    await press(runOf(target));
    expect(runs()).toEqual([]);
    const tick = tools(target)[0].querySelector<HTMLInputElement>("input[type=checkbox]")!;
    expect(document.activeElement).toBe(tick);
    expect(tools(target)[0].textContent).toContain(t("noteCode.consentHeading"));
    tick.click();
    flushSync();
    // Ticking runs nothing by itself.
    expect(runs()).toEqual([]);
    await press(runOf(target));
    expect(runs()).toHaveLength(1);
    tick.click();
    flushSync();
    await press(runOf(target));
    expect(runs()).toHaveLength(1);
    expect(document.activeElement).toBe(tick);
  });

  it("keeps the tick through a highlight, and asks again for one changed letter or another note", async () => {
    const { target, notes } = await open("Some words\n\n```lua\nprint(1)\n```", "```lua\nprint(1)\n```");
    await press(runOf(target, 0));
    tools(target)[0].querySelector<HTMLInputElement>("input[type=checkbox]")!.click();
    flushSync();
    await rewrite(notes[0], "Some ==words==\n\n```lua\nprint(1)\n```");
    await press(runOf(target, 0));
    expect(runs()).toHaveLength(1);
    // The same text in another note is not covered.
    await press(runOf(target, 1));
    expect(runs()).toHaveLength(1);
    expect(tools(target)[1].querySelector("input[type=checkbox]")).not.toBeNull();
    await rewrite(notes[0], "Some ==words==\n\n```lua\nprint(2)\n```");
    await press(runOf(target, 0));
    expect(runs()).toHaveLength(1);
  });

  it("never takes the focus to the tick again when the note is drawn again", async () => {
    const outside = document.body.appendChild(document.createElement("button"));
    const { target, notes } = await open("Some words\n\n```lua\nprint(1)\n```");
    await press(runOf(target));
    tools(target)[0].querySelector<HTMLInputElement>("input[type=checkbox]")!.click();
    flushSync();
    runOf(target).focus();
    await rewrite(notes[0], "Some ==words==\n\n```lua\nprint(1)\n```");
    expect(document.activeElement).toBe(runOf(target));
    outside.focus();
    await rewrite(notes[0], "Some words\n\n```lua\nprint(1)\n```");
    expect(document.activeElement).toBe(outside);
  });

  it("covers two identical blocks of one note with one tick", async () => {
    const { target } = await open("```lua\nprint(1)\n```\n\n```lua\nprint(1)\n```");
    await press(runOf(target, 0));
    tools(target)[0].querySelector<HTMLInputElement>("input[type=checkbox]")!.click();
    flushSync();
    await press(runOf(target, 1));
    expect(runs()).toHaveLength(1);
  });

  it("is not own while the answer is pending or after it failed", async () => {
    own.mockImplementation(() => new Promise<boolean>(() => {}));
    const pending = await open("```lua\nprint(1)\n```");
    await press(runOf(pending.target));
    expect(runs()).toEqual([]);
    expect(tools(pending.target)[0].querySelector("input[type=checkbox]")).not.toBeNull();
    own.mockImplementation(async () => {
      throw new Error("gone");
    });
    code.dispose();
    code = createNoteCode({ noteOwn: (id, revision) => own(id, revision), profile: () => "p" });
    const failed = await open("```lua\nprint(2)\n```");
    await press(runOf(failed.target));
    expect(runs()).toEqual([]);
  });

  it("asks nothing for an own note, a shipped example included, and keeps no tick on the device", async () => {
    own.mockImplementation(async () => true);
    const { target } = await open("```lua\nprint(1)\n```");
    await press(runOf(target));
    expect(runs()).toHaveLength(1);
    expect(tools(target)[0].querySelector("input[type=checkbox]")).toBeNull();
    expect(own).toHaveBeenCalledWith(1, 1);
    expect(invoke.mock.calls.every(([cmd]) => cmd === "run_script")).toBe(true);
  });

  it("warns about invisible or text-direction characters in the gate", async () => {
    const { target } = await open(`\`\`\`lua\nprint('a')${RLO}-- b\n\`\`\``, "```lua\nprint('plain')\n```");
    await press(runOf(target, 0));
    await press(runOf(target, 1));
    expect(tools(target)[0].querySelector("[data-warning]")?.textContent).toBe(t("noteCode.hidden"));
    expect(tools(target)[1].querySelector("[data-warning]")).toBeNull();
  });
});

describe("the tools and highlights", () => {
  it("map a selection around and across a block exactly, never into the code", async () => {
    const { target, notes } = await open("Before text\n\n```lua\nprint(1)\n```\n\nAfter text");
    selectText(target.querySelector("article")!, "Before", "After");
    key(target.querySelector("[role=region]")!, "h");
    await settle();
    expect(change).toHaveBeenLastCalledWith("==Before text==\n\n```lua\nprint(1)\n```\n\n==After== text");
    expect(notes[0].source).toContain("```lua\nprint(1)\n```");
  });

  it("refuse a selection that ends on a tool", async () => {
    const { target } = await open("Before text\n\n```lua\nprint(1)\n```");
    const words = target.querySelector("p")!.firstChild as Text;
    const range = document.createRange();
    range.setStart(words, 0);
    range.setEnd(runOf(target).firstChild ?? runOf(target), 0);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    key(target.querySelector("[role=region]")!, "h");
    await settle();
    expect(change).not.toHaveBeenCalled();
  });

  it("keep the text of a list with a block highlightable, and stay out of card sentences", async () => {
    const { target } = await open("- Use this:\n\n  ```lua\n  print(1)\n  ```\n\n- Then ==that== one.");
    expect(tools(target)).toHaveLength(1);
    selectText(target.querySelector("article")!, "Use");
    key(target.querySelector("[role=region]")!, "h");
    await settle();
    expect(change).toHaveBeenLastCalledWith("- ==Use== this:\n\n  ```lua\n  print(1)\n  ```\n\n- Then ==that== one.");
    const li = document.createElement("li");
    li.innerHTML =
      'Say <mark class="hl" data-i="0">hi</mark> now.<pre><code>x</code></pre><div data-note-ui=""><button>Run</button></div>';
    expect(sentenceOfMark(li.querySelector("mark")!)).toBe("Say hi now.");
  });

  it("ignore H, N, L, K, W and Delete pressed on a tool", async () => {
    const { target } = await open("Some words\n\n```lua\nprint(1)\n```");
    selectText(target.querySelector("article")!, "words");
    for (const name of ["h", "n", "l", "k", "w", "Delete", "Backspace"]) key(runOf(target), name);
    await settle();
    expect(change).not.toHaveBeenCalled();
    expect(api.setHighlightNotes).not.toHaveBeenCalled();
  });

  it("paint nothing when the pen is let go on Run, and Run still works", async () => {
    const { target } = await open("Some words\n\n```lua\nprint(1)\n```");
    defaultColor.marker = true;
    // A selection is there when the mouse is let go over Run.
    selectText(target.querySelector("article")!, "words", "words", false);
    const run = runOf(target);
    run.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    await press(run);
    expect(change).not.toHaveBeenCalled();
    expect(runs()).toHaveLength(1);
  });

  it("leave an open highlight panel as it is when Run is pressed", async () => {
    const { target } = await open("A ==cup== of tea\n\n```lua\nprint(1)\n```");
    target.querySelector<HTMLElement>("mark.hl")!.click();
    flushSync();
    expect(toolbar(target)?.querySelector("input")).toBeInstanceOf(HTMLInputElement);
    await press(runOf(target));
    expect(toolbar(target)?.querySelector("input")).toBeInstanceOf(HTMLInputElement);
    expect(runs()).toHaveLength(1);
    expect(change).not.toHaveBeenCalled();
  });

  it("are not drawn without the page's tools, as in the editor's preview", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(NoteHighlights, { target, props: { source: "```lua\nprint(1)\n```", change: async () => {} } }));
    await settle();
    flushSync();
    expect(target.querySelector("pre")).not.toBeNull();
    expect(tools(target)).toEqual([]);
  });
});

describe("opening a block in an editor", () => {
  it("hands Lua and JavaScript to the Scratchpad and other code to a new draft, and runs nothing", async () => {
    const { target } = await open("```lua\nprint(1)\n```\n\n```js\nlog()\n```\n\n```python\nprint('p')\n```");
    await press(openOf(target, 0));
    await press(openOf(target, 1));
    await press(openOf(target, 2));
    expect(opened.mock.calls.map(([block]) => [block.run, block.lang, block.text])).toEqual([
      ["lua", "lua", "print(1)"],
      ["javascript", "js", "log()"],
      [null, "python", "print('p')"],
    ]);
    expect(runs()).toEqual([]);
  });

  it("asks for the tick first for code of a note that is not own, and opens nothing until then", async () => {
    own.mockImplementation(async () => false);
    const { target } = await open("```python\nprint(1)\n```");
    await press(openOf(target));
    expect(opened).not.toHaveBeenCalled();
    const tick = tools(target)[0].querySelector<HTMLInputElement>("input[type=checkbox]")!;
    expect(document.activeElement).toBe(tick);
    tick.click();
    flushSync();
    expect(opened).not.toHaveBeenCalled();
    await press(openOf(target));
    expect(opened).toHaveBeenCalledTimes(1);
    expect(runs()).toEqual([]);
  });

  it("stops a run going on when a block is opened, and drops its late output", async () => {
    const held = hold();
    const { target } = await open("```lua\nwhile true do end\n```\n\n```python\nx\n```");
    await press(runOf(target, 0));
    await press(openOf(target, 1));
    expect(stops()).toBe(1);
    expect(opened).toHaveBeenCalledTimes(1);
    await held.finish(ok("late"));
    expect(target.textContent).not.toContain("late");
  });

  it("names the new file by a fixed choice per language, never by the word after the fence", () => {
    const block = (lang: string) => ({ lang, run: null });
    for (const [lang, name] of [
      ["python", "example.py"],
      ["ts", "example.ts"],
      ["typescript", "example.ts"],
      ["rust", "example.rs"],
      ["c++", "example.cpp"],
      ["latex", "example.tex"],
      ["html", "example.html"],
      ["dockerfile", "snippet.txt"],
      ["text", "snippet.txt"],
      ["", "snippet.txt"],
      ['"><img', "snippet.txt"],
      ["a".repeat(5000), "snippet.txt"],
      [`py${RLO}`, "snippet.txt"],
      ["../../etc/passwd", "snippet.txt"],
    ]) {
      expect(fileNameFor(block(lang)), lang.slice(0, 20)).toBe(name);
    }
    expect(fileNameFor({ lang: "mjs", run: "javascript" })).toBe("example.js");
    expect(fileNameFor({ lang: "lua", run: "lua" })).toBe("example.lua");
    // Words language-data reads as JavaScript that Run refuses: Open makes no draft that would run either.
    for (const lang of ["node", "ecmascript"]) expect(fileNameFor(block(lang)), lang).toBe("snippet.txt");
  });
});
