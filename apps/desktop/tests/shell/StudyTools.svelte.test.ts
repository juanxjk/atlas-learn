// @vitest-environment jsdom
import { mount, unmount } from "svelte";
import { describe, expect, it, vi } from "vitest";
import StudyTools from "$lib/shell/StudyTools.svelte";

function show() {
  const open = { challenges: vi.fn(), scratchpad: vi.fn(), words: vi.fn() };
  const target = document.body.appendChild(document.createElement("div"));
  const m = mount(StudyTools, { target, props: open });
  return { open, target, done: () => unmount(m) };
}

describe("study tools page", () => {
  it("groups the tools by area", () => {
    const { target, done } = show();
    const groups = [...target.querySelectorAll("section")].map((s) =>
      [...s.querySelectorAll("button")].map((b) => b.getAttribute("data-tool")),
    );
    expect(groups).toEqual([["challenges", "scratchpad"], ["words"]]);
    void done();
  });

  it("opens the tool of the card pressed, and only that one", () => {
    const { open, target, done } = show();
    (target.querySelector('[data-tool="words"]') as HTMLButtonElement).click();
    expect(open.words).toHaveBeenCalledTimes(1);
    expect(open.challenges).not.toHaveBeenCalled();
    expect(open.scratchpad).not.toHaveBeenCalled();
    (target.querySelector('[data-tool="scratchpad"]') as HTMLButtonElement).click();
    expect(open.scratchpad).toHaveBeenCalledTimes(1);
    void done();
  });

  it("names each group for assistive technology", () => {
    const { target, done } = show();
    for (const s of target.querySelectorAll("section")) {
      const label = document.getElementById(s.getAttribute("aria-labelledby") ?? "");
      expect(label?.textContent?.trim()).toBeTruthy();
    }
    void done();
  });
});
