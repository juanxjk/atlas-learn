// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TranscriptLine } from "./api";
import { setLocale } from "./i18n.svelte";
import Transcript from "./Transcript.svelte";

const mounted: ReturnType<typeof mount>[] = [];
type Props = { lines: TranscriptLine[]; now?: number | null; seek: (s: number) => void };

function open(lines: TranscriptLine[], extra: Partial<Props> = {}) {
  const target = document.body.appendChild(document.createElement("div"));
  const seek = vi.fn();
  const props = $state<Props>({ lines, seek, ...extra });
  mounted.push(mount(Transcript, { target, props }));
  flushSync();
  return { target, seek, props };
}
const rows = (target: HTMLElement) => [...target.querySelectorAll<HTMLElement>("[data-pos]")];
const filter = (target: HTMLElement) => target.querySelector<HTMLInputElement>('input[type="text"]')!;
const type = (target: HTMLElement, value: string) => {
  const input = filter(target);
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
};
const key = (el: Element, k: string, init: KeyboardEventInit = {}) => {
  el.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...init }));
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const line = (t: number | null, text: string): TranscriptLine => ({ t, text });
const sample = [line(0, "Hello and welcome"), line(5, "Today: tea"), line(null, "(no time here)"), line(65, "A minute later"), line(3723, "Much later")];

beforeEach(() => setLocale("en"));
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("the transcript is plain text", () => {
  it("shows hostile lines as text and draws no element from them", () => {
    const hostile = [
      '<script>alert(1)</script>',
      '<img src=x onerror=alert(1)>',
      '[click](javascript:alert(1))',
      "**bold** _italic_ `code`",
      "$x^2$ and ==highlight== and ==w=={id=abcd}",
      "# heading",
      "&lt;b&gt; &amp;",
      '<iframe src="https://evil.test"></iframe>',
    ];
    const { target } = open(hostile.map((text, i) => line(i * 10, text)));
    expect(target.querySelector("script, img, iframe, a, b, strong, em, code, h1, mark, .katex")).toBeNull();
    expect(rows(target).map((r) => r.querySelector("span:not(.tl-time)")!.textContent)).toEqual(hostile);
    expect(target.querySelectorAll("button.tl").length).toBe(hostile.length);
  });

  it("gives each line dir=auto, the time its own left-to-right box, and keeps the time out of the text", () => {
    const { target } = open([line(3, "مرحبا بالعالم"), line(4, "שלום עולם"), line(5, "👩🏽‍💻 e\u0301"), line(null, "plain")]);
    for (const row of rows(target)) expect(row.getAttribute("dir")).toBe("auto");
    const first = rows(target)[0];
    expect(first.querySelector(".tl-time")!.getAttribute("dir")).toBe("ltr");
    expect(first.querySelector(".tl-time")!.textContent).toBe("0:03");
    expect(first.textContent!.trim()).toBe("0:03 مرحبا بالعالم");
  });

  it("has one live region, the count of lines, so a changing time never speaks", () => {
    const { target, props } = open(sample, { now: 6 });
    const live = () => [...target.querySelectorAll("[aria-live], [role=status], [role=alert], [role=log]")].map((el) => el.textContent);
    expect(live()).toEqual(["5 of 5 lines"]);
    props.now = 70;
    flushSync();
    expect(live()).toEqual(["5 of 5 lines"]);
  });
});

describe("lines", () => {
  it("makes a line with a time a button that seeks, and leaves a line with none plain", () => {
    const { target, seek } = open(sample);
    const buttons = [...target.querySelectorAll<HTMLButtonElement>("button.tl")];
    expect(buttons.map((b) => b.querySelector(".tl-time")!.textContent)).toEqual(["0:00", "0:05", "1:05", "1:02:03"]);
    buttons[1].click();
    buttons[3].click();
    expect(seek.mock.calls).toEqual([[5], [3723]]);
    const plain = rows(target)[2];
    expect(plain.tagName).toBe("DIV");
    expect(plain.textContent!.trim()).toBe("(no time here)");
    plain.click();
    expect(seek).toHaveBeenCalledTimes(2);
  });

  it("marks the line being said with aria-current, the last one that began", () => {
    const { target, props } = open(sample, { now: null });
    expect(target.querySelector("[aria-current]")).toBeNull();
    props.now = 6;
    flushSync();
    const current = [...target.querySelectorAll("[aria-current]")];
    expect(current.length).toBe(1);
    expect(current[0].textContent).toContain("Today: tea");
    props.now = 70;
    flushSync();
    expect(target.querySelector("[aria-current]")!.textContent).toContain("A minute later");
    props.now = 0;
    flushSync();
    expect(target.querySelector("[aria-current]")!.textContent).toContain("Hello");
  });

  it("says so when there is no transcript, and shows no filter", () => {
    const { target } = open([]);
    expect(target.querySelector("input")).toBeNull();
    expect(target.textContent).toContain("No transcript yet");
  });
});

describe("the filter", () => {
  it("has a label, and finds lines whatever the case, in Unicode normal form", () => {
    const { target } = open([line(1, "Café au lait"), line(2, "CAFÉ noir"), line(3, "tea"), line(4, "Straße")]);
    expect(target.querySelector("label")!.textContent).toContain("Find in the transcript");
    // "e" followed by a combining accent is the same as the single letter.
    type(target, "cafe\u0301");
    expect(rows(target).length).toBe(2);
    type(target, "CAFÉ");
    expect(rows(target).length).toBe(2);
    type(target, "  tea ");
    expect(rows(target).map((r) => r.textContent!.trim())).toEqual(["0:03 tea"]);
    type(target, "nothing like it");
    expect(rows(target).length).toBe(0);
    expect(target.textContent).toContain("No line matches");
    type(target, "");
    expect(rows(target).length).toBe(4);
  });

  it("does not read the filter as a pattern or as HTML", () => {
    const { target } = open([line(1, "a.b"), line(2, "axb"), line(3, "<b>")]);
    type(target, "a.b");
    expect(rows(target).length).toBe(1);
    type(target, "<b>");
    expect(rows(target).length).toBe(1);
    type(target, ".*");
    expect(rows(target).length).toBe(0);
  });
});

describe("the keyboard", () => {
  it("has one tab stop, and the arrows, Home and End move between lines", async () => {
    const { target } = open(sample);
    expect(rows(target).map((r) => r.tabIndex)).toEqual([0, -1, -1, -1, -1]);
    rows(target)[0].focus();
    key(rows(target)[0], "ArrowDown");
    await settle();
    expect(document.activeElement).toBe(rows(target)[1]);
    expect(rows(target).map((r) => r.tabIndex)).toEqual([-1, 0, -1, -1, -1]);
    key(document.activeElement!, "ArrowDown");
    await settle();
    // The line with no time can be stopped on too.
    expect(document.activeElement).toBe(rows(target)[2]);
    key(document.activeElement!, "End");
    await settle();
    expect(document.activeElement).toBe(rows(target)[4]);
    key(document.activeElement!, "ArrowDown");
    await settle();
    expect(document.activeElement).toBe(rows(target)[4]);
    key(document.activeElement!, "Home");
    await settle();
    expect(document.activeElement).toBe(rows(target)[0]);
    key(document.activeElement!, "ArrowUp");
    await settle();
    expect(document.activeElement).toBe(rows(target)[0]);
    expect(rows(target).filter((r) => r.tabIndex === 0).length).toBe(1);
  });

  it("leaves a key with a modifier alone, and a key that is not a movement", async () => {
    const { target } = open(sample);
    rows(target)[0].focus();
    const down = new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true, metaKey: true });
    rows(target)[0].dispatchEvent(down);
    expect(down.defaultPrevented).toBe(false);
    const letter = new KeyboardEvent("keydown", { key: "a", bubbles: true, cancelable: true });
    rows(target)[0].dispatchEvent(letter);
    expect(letter.defaultPrevented).toBe(false);
  });

  it("seeks with Enter and Space, which a button does by itself", () => {
    // A button runs its click on Enter and Space in a browser; the line must be a real button for that.
    const { target, seek } = open(sample);
    const first = rows(target)[1] as HTMLButtonElement;
    expect(first.tagName).toBe("BUTTON");
    expect(first.type).toBe("button");
    first.click();
    expect(seek).toHaveBeenCalledWith(5);
  });

  it("keeps the tab stop on a line that is still there after the filter narrows the list", () => {
    const { target } = open(sample);
    rows(target)[3].focus();
    flushSync();
    expect(rows(target)[3].tabIndex).toBe(0);
    type(target, "later");
    expect(rows(target).filter((r) => r.tabIndex === 0).length).toBe(1);
  });
});

describe("a very long transcript", () => {
  const big = Array.from({ length: 20_000 }, (_, i) => line(i % 360_000, `line ${i} ${"word ".repeat(10)}`.trim()));

  it("opens and filters without drawing every line", () => {
    const began = performance.now();
    const { target } = open(big);
    expect(performance.now() - began).toBeLessThan(3000);
    expect(rows(target).length).toBeLessThanOrEqual(300);
    expect(target.textContent).toContain("20,000 of 20,000 lines");
    const filtering = performance.now();
    type(target, "line 19999");
    expect(performance.now() - filtering).toBeLessThan(3000);
    expect(rows(target).length).toBe(1);
    type(target, "word");
    expect(rows(target).length).toBe(300);
    expect(target.textContent).toContain("20,000 of 20,000 lines");
  });

  it("draws more when asked, and when the end is reached by keyboard", async () => {
    const { target } = open(big);
    target.querySelector<HTMLButtonElement>("button.btn")!.click();
    flushSync();
    expect(rows(target).length).toBe(600);
    rows(target)[0].focus();
    key(rows(target)[0], "End");
    await settle();
    expect(document.activeElement).toBe(rows(target).at(-1));
    expect(rows(target).at(-1)!.textContent).toContain("line 19999");
  });
});

describe("the line being said", () => {
  const currentText = (target: HTMLElement) => target.querySelector('[aria-current="true"] span:not(.tl-time)')?.textContent;

  it("is the last line in time at or before the video, whatever the order, with the later of two at one time", () => {
    const { target, props } = open([line(20, "late"), line(null, "none"), line(5, "first"), line(10, "a"), line(10, "b")]);
    for (const [now, want] of [[null, undefined], [0, undefined], [5, "first"], [9.9, "first"], [10, "b"], [19, "b"], [20, "late"], [999, "late"], [NaN, undefined]] as const) {
      props.now = now;
      flushSync();
      expect(currentText(target), String(now)).toBe(want);
    }
  });

  it("is drawn even far past the first lines", () => {
    const many = Array.from({ length: 2000 }, (_, i) => line(i, `line ${i}`));
    const { target, props } = open(many);
    expect(rows(target).length).toBe(300);
    props.now = 1500;
    flushSync();
    expect(currentText(target)).toBe("line 1500");
    expect(rows(target).length).toBe(1510);
  });

  it("is followed by scrolling only the list, until the pointer or focus is in it or the box is cleared", () => {
    const scrollBy = vi.fn();
    const scrollIntoView = vi.fn();
    HTMLElement.prototype.scrollBy = scrollBy;
    HTMLElement.prototype.scrollIntoView = scrollIntoView;
    // The list is 100px high and each row sits 50px below the one before.
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const top = this.tagName === "UL" ? 0 : Number(this.dataset.pos ?? 0) * 50;
      return { top, bottom: top + (this.tagName === "UL" ? 100 : 50) } as DOMRect;
    });
    const { target, props } = open(Array.from({ length: 20 }, (_, i) => line(i, `line ${i}`)));
    const list = target.querySelector("ul")!;
    const box = target.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    const at = (now: number) => {
      scrollBy.mockClear();
      props.now = now;
      flushSync();
    };
    expect(box.checked).toBe(true);
    at(1);
    expect(scrollBy).not.toHaveBeenCalled();
    at(5);
    expect(scrollBy).toHaveBeenCalledWith({ top: 200, behavior: "smooth" });

    list.dispatchEvent(new Event("pointerenter"));
    flushSync();
    at(6);
    expect(scrollBy).not.toHaveBeenCalled();
    list.dispatchEvent(new Event("pointerleave"));
    flushSync();
    expect(scrollBy).toHaveBeenCalled();

    rows(target)[0].focus();
    flushSync();
    at(7);
    expect(scrollBy).not.toHaveBeenCalled();
    rows(target)[0].blur();
    flushSync();

    box.click();
    flushSync();
    at(8);
    expect(scrollBy).not.toHaveBeenCalled();

    window.matchMedia = () => ({ matches: true }) as MediaQueryList;
    box.click();
    flushSync();
    expect(scrollBy).toHaveBeenLastCalledWith({ top: 350, behavior: "instant" });
    expect(scrollIntoView).not.toHaveBeenCalled();
    delete (window as Partial<Window>).matchMedia;
    delete (HTMLElement.prototype as Partial<HTMLElement>).scrollBy;
    delete (HTMLElement.prototype as Partial<HTMLElement>).scrollIntoView;
    rect.mockRestore();
  });

  it("announces how many lines match, politely", () => {
    const { target } = open(sample);
    type(target, "tea");
    expect(target.querySelector('[role="status"]')!.textContent).toBe("1 of 5 lines");
  });
});
