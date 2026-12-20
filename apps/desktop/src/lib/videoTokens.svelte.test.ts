// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "./i18n.svelte";
import Markdown from "./Markdown.svelte";
import { render } from "./markdown";
import { activateTimes } from "./videoTokens";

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
    for (const source of ['<span class="md-time">[1:30]</span> and <button>x</button>', '<span class="md-time">not a time</span>']) {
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
    expect(seek.mock.calls).toEqual([[90], [3600]]);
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

  it("stays plain text where the page has no player, and becomes buttons where it has", () => {
    const target = document.body.appendChild(document.createElement("div"));
    const seek = vi.fn();
    const props = $state<{ source: string; seek?: (s: number) => void }>({ source: "See [0:05]." });
    const component = mount(Markdown, { target, props });
    flushSync();
    expect(target.querySelector("button")).toBeNull();
    expect(target.textContent).toContain("[0:05]");
    props.seek = seek;
    flushSync();
    target.querySelector("button")!.click();
    expect(seek).toHaveBeenCalledWith(5);
    props.seek = undefined;
    flushSync();
    expect(target.querySelector("button")).toBeNull();
    expect(target.textContent).toContain("[0:05]");
    unmount(component);
    target.remove();
  });

  it("is made again when the text changes", () => {
    const target = document.body.appendChild(document.createElement("div"));
    const seek = vi.fn();
    const props = $state<{ source: string; seek?: (s: number) => void }>({ source: "[0:05]", seek });
    const component = mount(Markdown, { target, props });
    flushSync();
    props.source = "[0:07] and [0:09]";
    flushSync();
    expect(target.querySelectorAll("button").length).toBe(2);
    unmount(component);
    target.remove();
  });
});
