// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const cards = [1, 2, 3].map((id) => ({
  kind: "card" as const,
  id,
  front: `front ${id}`,
  back: `back ${id}`,
  learned: false,
}));
const api = {
  drillPool: vi.fn(async () => ({ available: 3, learned_excluded: 0 })),
  drill: vi.fn(async () => structuredClone(cards)),
  answerCard: vi.fn(async () => {}),
  answerChoice: vi.fn(),
  setLearned: vi.fn(),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));

import Drill from "$lib/study/Drill.svelte";

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];

beforeEach(() => vi.clearAllMocks());
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

async function start() {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(Drill, { target, props: { topic: 1, done: () => {} } }));
  await settle();
  return target;
}

const text = (target: HTMLElement) => target.textContent ?? "";
const skipButton = (target: HTMLElement) =>
  [...target.querySelectorAll("button")].find((b) => b.textContent === "Skip");

describe("drill skip", () => {
  it("moves the item to the end, records nothing and keeps the count", async () => {
    const target = await start();
    expect(text(target)).toContain("front 1");
    skipButton(target)!.click();
    flushSync();
    expect(text(target)).toContain("front 2");
    expect(text(target)).toContain("1 of 3");
    expect(api.answerCard).not.toHaveBeenCalled();
    skipButton(target)!.click();
    flushSync();
    expect(text(target)).toContain("front 3");
  });

  it("brings a skipped item back after the others", async () => {
    const target = await start();
    skipButton(target)!.click();
    flushSync();
    for (const id of [2, 3]) {
      expect(text(target)).toContain(`front ${id}`);
      [...target.querySelectorAll("button")].find((b) => b.textContent === "Show answer")!.click();
      flushSync();
      [...target.querySelectorAll("button")].find((b) => b.textContent === "Good")!.click();
      await settle();
    }
    expect(text(target)).toContain("front 1");
    expect(skipButton(target)).toBeUndefined();
  });

  it("skips with the S key, and not while typing", async () => {
    const target = await start();
    const field = target.appendChild(document.createElement("input"));
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "s", bubbles: true }));
    flushSync();
    expect(text(target)).toContain("front 1");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "s", bubbles: true }));
    flushSync();
    expect(text(target)).toContain("front 2");
    expect(api.answerCard).not.toHaveBeenCalled();
  });

  it("hides the answer of the next card after skipping a revealed one", async () => {
    const target = await start();
    [...target.querySelectorAll("button")].find((b) => b.textContent === "Show answer")!.click();
    flushSync();
    expect(text(target)).toContain("back 1");
    skipButton(target)!.click();
    flushSync();
    expect(text(target)).toContain("front 2");
    expect(text(target)).not.toContain("back");
    expect(api.answerCard).not.toHaveBeenCalled();
  });

  it("does not leave focus on the Skip button, so Space and Enter do not skip again", async () => {
    const target = await start();
    const button = skipButton(target)!;
    button.focus();
    button.click();
    flushSync();
    expect(document.activeElement).not.toBeInstanceOf(HTMLButtonElement);
  });
});

describe("drill skip on a question", () => {
  it("clears the picked option and records no answer", async () => {
    api.drill.mockResolvedValueOnce([
      {
        kind: "multiple_choice",
        id: 1,
        prompt: "q1",
        options: [
          { index: 0, text: "a" },
          { index: 1, text: "b" },
        ],
        learned: false,
      },
      {
        kind: "multiple_choice",
        id: 2,
        prompt: "q2",
        options: [
          { index: 0, text: "c" },
          { index: 1, text: "d" },
        ],
        learned: false,
      },
    ] as never);
    const target = await start();
    target.querySelector<HTMLButtonElement>("button.option")!.click();
    flushSync();
    expect(target.querySelector(".picked")).not.toBeNull();
    skipButton(target)!.click();
    flushSync();
    expect(text(target)).toContain("q2");
    expect(target.querySelector(".picked")).toBeNull();
    expect(api.answerChoice).not.toHaveBeenCalled();
  });
});
