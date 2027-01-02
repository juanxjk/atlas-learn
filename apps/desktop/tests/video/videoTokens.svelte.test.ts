// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "$lib/i18n.svelte";
import { render } from "$lib/markdown/markdown";
import { activateTimes } from "$lib/video/videoTokens";

const dom = (source: string) => {
  const box = document.createElement("div");
  box.innerHTML = render(source);
  return box;
};

afterEach(() => setLocale("en"));

describe("a time written in a note", () => {
  it("is marked in plain text, and marked as text only", () => {
    const box = dom("At [01:30] and [1:02:03] it begins.");
    expect([...box.querySelectorAll("span.md-time")].map((s) => s.textContent)).toEqual(["[01:30]", "[1:02:03]"]);
    expect(box.textContent).toBe("At [01:30] and [1:02:03] it begins.\n");
    expect(box.querySelector("button, a")).toBeNull();
  });

  it("is not a time inside code, a code block, a link, an escaped bracket or when it is not a time", () => {
    const sources = [
      "`[01:30]`",
      "```\n[01:30]\n```",
      "    [01:30]",
      "\\[01:30]",
      "[01:30](https://evil.test)",
      "[99:99]",
      "[1:60]",
      "[100:00:00]",
      "[1:5]",
      "[-1:00]",
      "[١:٣٠]",
      "[ 1:30 ]",
    ];
    for (const source of sources) {
      const box = dom(source);
      expect(box.querySelector("span.md-time"), source).toBeNull();
      const seek = vi.fn();
      activateTimes(box, seek);
      expect(box.querySelector("button"), source).toBeNull();
    }
  });

  it("cannot be forged with HTML in the note", () => {
    for (const source of [
      '<span class="md-time">[1:30]</span> and <button>x</button>',
      '<span class="md-time">not a time</span>',
    ]) {
      const box = dom(source);
      const marked = [...box.querySelectorAll("span.md-time")].map((s) => s.textContent);
      // Only a real time in the text is marked; the tags themselves are shown as text.
      expect(marked.every((m) => /^\[1:30\]$/.test(m ?? ""))).toBe(true);
      expect(box.querySelector("button")).toBeNull();
      expect(box.textContent).toContain("<span");
    }
  });

  it("becomes a button, made after sanitizing, that seeks, with no link", () => {
    const box = dom("Go to [01:30] now, then [1:00:00].");
    const seek = vi.fn();
    activateTimes(box, seek);
    const buttons = [...box.querySelectorAll("button")];
    expect(buttons.map((b) => b.textContent)).toEqual(["[01:30]", "[1:00:00]"]);
    expect(buttons.map((b) => b.type)).toEqual(["button", "button"]);
    expect(buttons[0].getAttribute("aria-label")).toBe("Go to 1:30 in the video");
    expect(box.querySelector("a, [href], span.md-time")).toBeNull();
    buttons[0].click();
    buttons[1].click();
    expect(seek.mock.calls).toEqual([
      [90, buttons[0]],
      [3600, buttons[1]],
    ]);
    expect(box.textContent).toBe("Go to [01:30] now, then [1:00:00].\n");
  });

  it("is a button in the active language", () => {
    setLocale("pt-BR");
    const box = dom("[2:00]");
    activateTimes(box, () => {});
    expect(box.querySelector("button")!.getAttribute("aria-label")).toBe("Ir para 2:00 no vídeo");
  });

  it("is read from the text, never from an attribute of the marker", () => {
    const box = document.createElement("div");
    box.innerHTML = '<span class="md-time" data-seconds="5">[9:99]</span><span class="md-time">not a time</span>';
    activateTimes(box, () => {});
    expect(box.querySelector("button")).toBeNull();
  });
});
