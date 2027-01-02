// @vitest-environment jsdom
// Pins what the challenge page does today, so that moving it onto a shared editor changes none of it.
import { EditorView } from "@codemirror/view";
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Challenge, ChallengeRun } from "$lib/api";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

const base: Challenge = {
  id: 7,
  title: "Add",
  difficulty: "easy",
  tags: [],
  topic: "Code",
  solved: false,
  shipped: true,
  revision: 1,
  prompt: "Add two numbers",
  function: "add",
  starter: { lua: "function add(a, b)\nend\n", javascript: "function add(a, b) {}\n" },
  any_order: false,
  examples: [{ args: ["1", "2"], expected: "3" }],
  hidden: 2,
};
let challenge: Challenge = base;
const report = (over: Partial<ChallengeRun> = {}): ChallengeRun => ({
  tests: [
    { status: "passed", hidden: false, ms: 1, args: ["1", "2"], expected: "3", got: "3", output: "", error: null },
  ],
  passed: 1,
  total_ms: 3,
  error: null,
  truncated: false,
  unsaved: null,
  ...over,
});
const api = {
  challenge: vi.fn(async () => structuredClone(challenge)),
  runChallenge: vi.fn(async () => report()),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));

import ChallengeRunner from "$lib/challenges/ChallengeRunner.svelte";
import { draftKey, drafts } from "$lib/drafts.svelte";

Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect = () => new DOMRect();

const settle = () => new Promise((resolve) => setTimeout(resolve, 40));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => {
  vi.clearAllMocks();
  invoke.mockResolvedValue(undefined);
  challenge = base;
  drafts.language = "lua";
  drafts.source = {};
  drafts.accepted = {};
  drafts.starter = {};
  drafts.foreign = {};
  drafts.edited = {};
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function open(profile = "p1") {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(ChallengeRunner, { target, props: { profile, id: 7, back: () => {} } }));
  await settle();
  return target;
}
const button = (target: HTMLElement, label: string) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent?.trim().startsWith(label));
const view = (target: HTMLElement) => EditorView.findFromDOM(target.querySelector<HTMLElement>(".cm-editor")!)!;

describe("challenge page", () => {
  it("shows each example, how many tests are hidden and whether order matters", async () => {
    challenge = {
      ...base,
      any_order: true,
      examples: [
        { args: ["1", "2"], expected: "3" },
        { args: ["4", "5"], expected: "9" },
      ],
    };
    const target = await open();
    const section = target.querySelector('section[aria-label="Challenge"], section')!;
    expect([...section.querySelectorAll("h3")].map((h) => h.textContent)).toContain("Examples");
    expect([...section.querySelectorAll("dl.example-list code")].map((c) => c.textContent)).toEqual([
      "add(1, 2)",
      "3",
      "add(4, 5)",
      "9",
    ]);
    expect(section.textContent).toContain("Submit also tries 2 hidden tests.");
    expect(section.textContent).toContain("The order of the returned list does not matter.");
  });

  it("starts with the starter code and runs the examples with the text in the editor", async () => {
    const target = await open();
    expect(view(target).state.doc.toString()).toBe(base.starter.lua);
    button(target, "Run examples")!.click();
    await settle();
    expect(api.runChallenge).toHaveBeenCalledWith(7, 1, "lua", base.starter.lua, false);
  });

  it("submits all tests with submit set, and never sends expected values to the run call", async () => {
    const target = await open();
    button(target, "Submit all tests")!.click();
    await settle();
    expect(api.runChallenge).toHaveBeenCalledWith(7, 1, "lua", base.starter.lua, true);
    const sent = JSON.stringify(api.runChallenge.mock.calls[0]);
    expect(sent).not.toContain('"3"');
  });

  it("keeps the solution per profile, challenge revision and language", async () => {
    const target = await open();
    view(target).dispatch({ changes: { from: 0, insert: "-- mine\n" } });
    expect(drafts.source[draftKey("p1", 7, 1, "lua", base.starter.lua!)]?.startsWith("-- mine\n")).toBe(true);
    expect(drafts.source[draftKey("p2", 7, 1, "lua", base.starter.lua!)]).toBeUndefined();
    expect(drafts.source[draftKey("p1", 7, 2, "lua", base.starter.lua!)]).toBeUndefined();
    expect(drafts.source[draftKey("p1", 7, 1, "javascript", base.starter.javascript!)]).toBeUndefined();
  });

  it("asks twice before discarding the solution", async () => {
    const target = await open();
    view(target).dispatch({ changes: { from: 0, insert: "-- mine\n" } });
    flushSync();
    button(target, "Reset")!.click();
    flushSync();
    expect(view(target).state.doc.toString().startsWith("-- mine")).toBe(true);
    button(target, "Discard my code?")!.click();
    await settle();
    expect(view(target).state.doc.toString()).toBe(base.starter.lua);
  });

  it("holds a challenge that did not ship until the user ticks, for Run and for Submit", async () => {
    challenge = { ...base, shipped: false };
    const target = await open();
    expect(button(target, "Run examples")!.disabled).toBe(true);
    expect(button(target, "Submit all tests")!.disabled).toBe(true);
    const tick = target.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    tick.click();
    flushSync();
    expect(drafts.accepted[draftKey("p1", 7, 1, "lua", base.starter.lua!)]).toBe(true);
    expect(button(target, "Run examples")!.disabled).toBe(false);
    expect(button(target, "Submit all tests")!.disabled).toBe(false);
  });

  it("does not carry a tick to another profile or language", async () => {
    challenge = { ...base, shipped: false };
    drafts.accepted[draftKey("p1", 7, 1, "lua", base.starter.lua!)] = true;
    const other = await open("p2");
    expect(button(other, "Run examples")!.disabled).toBe(true);
  });

  // Undoing an agent's import frees a revision number, so the next import reuses it with other code.
  it("does not carry a tick or a solution to other code under the same revision", async () => {
    challenge = { ...base, shipped: false, revision: 2 };
    let target = await open();
    target.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
    view(target).dispatch({ changes: { from: 0, insert: "-- mine\n" } });
    flushSync();
    unmount(mounted.pop()!);
    target.remove();

    const other = "function add(a, b)\n  os_thing()\nend\n";
    challenge = { ...challenge, starter: { lua: other } };
    target = await open();
    expect(view(target).state.doc.toString()).toBe(other);
    expect(target.querySelector<HTMLInputElement>('input[type="checkbox"]')!.checked).toBe(false);
    expect(button(target, "Run examples")!.disabled).toBe(true);
    expect(button(target, "Submit all tests")!.disabled).toBe(true);
    expect(button(target, "Use my earlier code")).toBeDefined();
  });

  it("keeps a typed solution when the challenge is replaced, and gives it back on request with a new tick", async () => {
    let target = await open();
    view(target).dispatch({ changes: { from: 0, insert: "-- mine\n" } });
    flushSync();
    unmount(mounted.pop()!);
    target.remove();

    const other = "function add(x, y)\nend\n";
    challenge = { ...base, shipped: false, revision: 2, starter: { lua: other } };
    target = await open();
    expect(view(target).state.doc.toString()).toBe(other);
    target.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
    flushSync();
    view(target).dispatch({ changes: { from: 0, insert: "-- newer\n" } });
    flushSync();
    button(target, "Use my earlier code")!.click();
    await settle();
    expect(view(target).state.doc.toString()).toBe(`-- mine\n${base.starter.lua}`);
    expect(button(target, "Run examples")!.disabled).toBe(true);
    // Neither is lost: the newer one can be taken back the same way.
    button(target, "Use my earlier code")!.click();
    await settle();
    expect(view(target).state.doc.toString()).toBe(`-- newer\n${other}`);
  });

  it("asks before it discards the earlier code, and offers nothing for an untouched starter", async () => {
    drafts.source[draftKey("p1", 7, 1, "lua", "old")] = "mine";
    drafts.source[draftKey("p1", 7, 1, "javascript", "gone")] = "gone";
    drafts.starter[draftKey("p1", 7, 1, "javascript", "gone")] = "gone";
    challenge = { ...base, revision: 2 };
    const target = await open();
    button(target, "Discard it")!.click();
    flushSync();
    expect(Object.values(drafts.source)).toContain("mine");
    button(target, "Discard my code?")!.click();
    flushSync();
    expect(Object.values(drafts.source)).not.toContain("mine");
    expect(button(target, "Use my earlier code")).toBeUndefined();
  });

  it("asks for a tick before code begun from someone else's runs in a challenge that shipped", async () => {
    drafts.source[draftKey("p1", 7, 2, "lua", "theirs")] = "theirs()";
    drafts.starter[draftKey("p1", 7, 2, "lua", "theirs")] = "theirs";
    drafts.foreign[draftKey("p1", 7, 2, "lua", "theirs")] = true;
    const target = await open();
    button(target, "Use my earlier code")!.click();
    await settle();
    expect(button(target, "Run examples")!.disabled).toBe(true);
  });

  /** Opens the page again on another version of the challenge. */
  async function reopen(over: Partial<Challenge>) {
    for (const m of mounted.splice(0)) unmount(m);
    document.body.innerHTML = "";
    challenge = { ...base, shipped: false, ...over };
    return open();
  }
  const tick = (target: HTMLElement) => {
    target.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
    flushSync();
  };
  const type = (target: HTMLElement, text: string) => {
    view(target).dispatch({ changes: { from: 0, insert: text } });
    flushSync();
  };
  const press = async (target: HTMLElement, label: string) => {
    button(target, label)!.click();
    await settle();
  };
  const second = { revision: 2, starter: { lua: "theirs2()\n" } };
  const first = { revision: 1, starter: { lua: "theirs1()\n" } };

  it("never keeps a tick for code it was not given for: after Reset", async () => {
    type(await open(), "-- mine\n");
    const target = await reopen(second);
    await press(target, "Use my earlier code");
    tick(target);
    await press(target, "Reset");
    await press(target, "Discard my code?");
    expect(button(target, "Run examples")!.disabled).toBe(true);
  });

  it("never keeps a tick for code it was not given for: after a swap and an undo", async () => {
    let target = await reopen(first);
    tick(target);
    type(target, "-- one\n");
    target = await reopen(second);
    type(target, "-- two\n");
    await press(target, "Use my earlier code");
    target = await reopen(first);
    expect(button(target, "Run examples")!.disabled).toBe(true);
  });

  it("never keeps a tick for code it was not given for: after taking one and an undo", async () => {
    type(await open(), "-- mine\n");
    let target = await reopen(second);
    await press(target, "Use my earlier code");
    tick(target);
    target = await reopen({ revision: 3, starter: { lua: "theirs3()\n" } });
    await press(target, "Use my earlier code");
    target = await reopen(second);
    expect(button(target, "Run examples")!.disabled).toBe(true);
  });

  it("goes through every earlier solution", async () => {
    type(await open(), "-- v1\n");
    type(await reopen({ revision: 2 }), "-- v2\n");
    const target = await reopen({ revision: 3 });
    type(target, "-- v3\n");
    const seen = new Set<string>();
    for (let i = 0; i < 2; i++) {
      await press(target, "Use my earlier code");
      seen.add(view(target).state.doc.toString().split("\n")[0]);
    }
    expect([...seen]).toEqual(["-- v2", "-- v1"]);
  });

  it("warns about starter code with invisible characters", async () => {
    challenge = { ...base, shipped: false, starter: { lua: "function add(a, b)\n-- \u202e\nend\n" } };
    const target = await open();
    expect(target.querySelector("[data-warning]")?.textContent).toContain("invisible");
  });

  it("stops a running challenge when the screen is left", async () => {
    api.runChallenge.mockImplementationOnce(() => new Promise(() => {}));
    const target = await open();
    button(target, "Run examples")!.click();
    flushSync();
    unmount(mounted.pop()!);
    expect(invoke).toHaveBeenCalledWith("stop_script");
    target.remove();
  });

  it("shows a refused run as text", async () => {
    api.runChallenge.mockRejectedValueOnce({ message: "another script is running" });
    const target = await open();
    button(target, "Run examples")!.click();
    await settle();
    expect(target.textContent).toContain("another script is running");
  });
});
