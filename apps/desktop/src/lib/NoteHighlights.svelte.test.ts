// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_COLOR_KEY, defaultColor, setDefaultColor } from "./defaultColor.svelte";
import NoteHighlights from "./NoteHighlights.svelte";

// jsdom has no layout: a selection sits at the top left of the window.
Range.prototype.getBoundingClientRect = () => new DOMRect(300, 200, 60, 18);
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
let host: { source: string } = { source: "" };
const change = vi.fn(async (_body: string) => {});

beforeEach(() => {
  change.mockReset();
  change.mockImplementation(async () => {});
  setDefaultColor("");
  defaultColor.marker = false;
  defaultColor.eraser = false;
  localStorage.removeItem(DEFAULT_COLOR_KEY);
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
  window.getSelection()?.removeAllRanges();
});

async function open(source: string) {
  const target = document.body.appendChild(document.createElement("div"));
  // Like a real parent: what is stored comes back as the new text.
  const props = $state({
    source,
    change: async (body: string) => {
      await change(body);
      props.source = body;
    },
  });
  host = props;
  mounted.push(mount(NoteHighlights, { target, props }));
  await settle();
  flushSync();
  return target;
}
const toolbar = (target: HTMLElement) => target.querySelector<HTMLElement>("[role=toolbar]");
const named = (target: HTMLElement, text: string) => [...toolbar(target)!.querySelectorAll("button")].find((b) => b.textContent?.includes(text) || b.title.includes(text))!;
const finish = () => {
  document.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
  flushSync();
};
/** Selects the text of the page from the first occurrence of `from` to the end of the first `to` after it. */
function selectText(target: HTMLElement, from: string, to = from) {
  const box = target.querySelector("[role=region]")!;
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
  const chosen = window.getSelection()!;
  chosen.removeAllRanges();
  chosen.addRange(range);
  finish();
}
const mark = (target: HTMLElement, at = 0) => target.querySelectorAll<HTMLElement>("mark.hl")[at];
const lastBody = () => change.mock.calls.at(-1)?.[0];

describe("highlighting in the preview", () => {
  it("shows the highlights written in the text, with colors and a note badge", async () => {
    const target = await open('A ==cup of tea=={blue note="hot"} and ==cake==.');
    expect([...target.querySelectorAll("mark.hl")].map((m) => m.textContent)).toEqual(["cup of tea", "cake"]);
    expect(mark(target).getAttribute("data-color")).toBe("blue");
    expect(mark(target).hasAttribute("data-note")).toBe(true);
    expect(target.textContent).toContain("Highlights: 2");
  });

  it("writes == around the selected words when Highlight is pressed", async () => {
    const target = await open("A cup of tea, please.");
    selectText(target, "cup of tea");
    expect([...toolbar(target)!.querySelectorAll("button")].map((b) => b.textContent!.trim())).toEqual(["Highlight", "Note"]);
    named(target, "Highlight").click();
    await settle();
    expect(lastBody()).toBe("A ==cup of tea==, please.");
  });

  it("uses the default color, snaps to whole words and keeps one bar across bold text", async () => {
    setDefaultColor("pink");
    const target = await open("**Anna:** A cup of tea, please.");
    selectText(target, "nna:", "cu");
    named(target, "Highlight").click();
    await settle();
    expect(lastBody()).toBe("==**Anna:** A cup=={pink} of tea, please.");
  });

  it("highlights each line of a selection across paragraphs and list items", async () => {
    const target = await open("- one\n- two\n\npara three");
    selectText(target, "one", "three");
    named(target, "Highlight").click();
    await settle();
    expect(lastBody()).toBe("- ==one==\n- ==two==\n\n==para three==");
  });

  it("takes the right copy of a repeated word", async () => {
    const target = await open("tea and tea and tea");
    const box = target.querySelector("[role=region] p")!.firstChild as Text;
    const range = document.createRange();
    range.setStart(box, 8);
    range.setEnd(box, 11);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    finish();
    named(target, "Highlight").click();
    await settle();
    expect(lastBody()).toBe("tea and ==tea== and tea");
  });

  it("turns off the highlight when Highlight is pressed inside one", async () => {
    const target = await open("A ==cup of tea== please");
    selectText(target, "cup of tea");
    named(target, "Highlight").click();
    await settle();
    expect(lastBody()).toBe("A cup of tea please");
  });

  it("Note highlights the selection and opens its panel", async () => {
    const target = await open("A cup of tea, please.");
    selectText(target, "tea");
    const mounted2 = target;
    change.mockImplementation(async () => {});
    named(mounted2, "Note").click();
    await settle();
    expect(lastBody()).toBe("A cup of ==tea==, please.");
  });

  it("refuses text it cannot place and says so", async () => {
    const target = await open("Use `code` here");
    selectText(target, "code");
    named(target, "Highlight").click();
    await settle();
    expect(change).not.toHaveBeenCalled();
    expect(target.querySelector("[role=status]")?.textContent).toContain("can't be highlighted here");
  });

  it("shows a failure to store and does not claim it worked", async () => {
    change.mockImplementation(async () => {
      throw { message: "The note changed meanwhile.", code: "conflict" };
    });
    const target = await open("A cup of tea.");
    selectText(target, "tea");
    named(target, "Highlight").click();
    await settle();
    expect(target.querySelector("[role=alert]")?.textContent).toContain("changed meanwhile");
    expect(target.querySelector(".phrase-undo")).toBeNull();
  });
});

describe("the panel of a highlight", () => {
  it("saves a note and changes the color, in the text", async () => {
    const target = await open("A ==cup of tea== please");
    mark(target).click();
    flushSync();
    const field = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    expect(field.value).toBe("");
    expect(named(target, "Save").disabled).toBe(true);
    field.value = 'hot "and" sweet';
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    expect(lastBody()).toBe('A ==cup of tea=={note="hot \\"and\\" sweet"} please');
  });

  it("changes the color and removes the highlight", async () => {
    const target = await open('A ==cup of tea=={note="n"} please');
    mark(target).click();
    flushSync();
    toolbar(target)!.querySelector<HTMLElement>('[aria-label="Green"]')!.click();
    await settle();
    expect(lastBody()).toBe('A ==cup of tea=={green note="n"} please');
    mark(target).click();
    flushSync();
    named(target, "Remove highlight").click();
    await settle();
    expect(lastBody()).toBe("A cup of tea please");
  });

  it("Undo puts the previous text back", async () => {
    const target = await open("A ==cup== please");
    mark(target).click();
    flushSync();
    named(target, "Remove highlight").click();
    await settle();
    flushSync();
    const undo = [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!;
    expect(target.querySelector(".phrase-undo")?.textContent).toContain("Removed 1 highlight");
    undo.click();
    await settle();
    expect(lastBody()).toBe("A ==cup== please");
  });

  it("does not offer Undo once the note has changed some other way", async () => {
    const target = await open("A ==cup== please");
    mark(target).click();
    flushSync();
    named(target, "Remove highlight").click();
    await settle();
    flushSync();
    expect(target.querySelector(".phrase-undo")).not.toBeNull();
    // The note is changed elsewhere (the editor, an agent): the old text must not come back over it.
    host.source = "A cup please, edited";
    flushSync();
    expect(target.querySelector(".phrase-undo")).toBeNull();
  });

  it("Alt+click removes one highlight at once", async () => {
    const target = await open("A ==cup== and ==tea==");
    mark(target, 1).dispatchEvent(new MouseEvent("click", { bubbles: true, altKey: true }));
    await settle();
    expect(lastBody()).toBe("A ==cup== and tea");
  });
});

describe("what is open when the text changes under it", () => {
  it("lets go of ticked rows and the panel when the highlights change, but not for a color", async () => {
    const target = await open("==a== and ==b== and ==c==");
    const boxes = target.querySelectorAll<HTMLInputElement>("details li input[type=checkbox]");
    boxes[2].click();
    flushSync();
    expect(target.textContent).toContain("Remove selected (1)");
    // Another highlight is removed meanwhile (by number, the ticked row would now be another one).
    host.source = "==a== and b and ==c==";
    flushSync();
    expect(target.textContent).not.toContain("Remove selected");
    // A color only changes attributes: the panel stays.
    mark(target).click();
    flushSync();
    host.source = "==a=={blue} and b and ==c==";
    flushSync();
    expect(toolbar(target)).not.toBeNull();
  });

  it("opens the panel of the highlight made with Note", async () => {
    const target = await open("A cup of tea, please.");
    selectText(target, "tea");
    named(target, "Note").click();
    await settle();
    flushSync();
    expect(toolbar(target)!.querySelector("input")).not.toBeNull();
    expect(toolbar(target)!.querySelector("input")!.maxLength).toBe(500);
  });
});

describe("every occurrence", () => {
  it("offers to highlight every place the selected words appear", async () => {
    const target = await open("Tea is nice. I like tea. Teas differ.");
    const box = target.querySelector("[role=region] p")!.firstChild as Text;
    const range = document.createRange();
    range.setStart(box, 20);
    range.setEnd(box, 23);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    finish();
    named(target, "Highlight all (2)").click();
    await settle();
    expect(lastBody()).toBe("==Tea== is nice. I like ==tea==. Teas differ.");
  });

  it("is not offered for words that appear once", async () => {
    const target = await open("one two three");
    selectText(target, "two");
    expect([...toolbar(target)!.querySelectorAll("button")].some((b) => b.textContent?.includes("Highlight all"))).toBe(false);
  });
});

describe("the pen, the eraser and the list", () => {
  it("highlights at once with the pen on, in its color", async () => {
    const target = await open("alpha beta gamma");
    setDefaultColor("green");
    defaultColor.marker = true;
    selectText(target, "beta");
    await settle();
    expect(lastBody()).toBe("alpha ==beta=={green} gamma");
    expect(toolbar(target)).toBeNull();
  });

  it("trims part of a highlight with the eraser", async () => {
    const target = await open("==one two three=={blue}");
    defaultColor.eraser = true;
    selectText(target, "two");
    await settle();
    expect(lastBody()).toBe("==one=={blue} two ==three=={blue}");
  });

  it("removes ticked rows of the list in one change", async () => {
    const target = await open("==a== and ==b== and ==c==");
    const boxes = target.querySelectorAll<HTMLInputElement>("details li input[type=checkbox]");
    boxes[0].click();
    boxes[2].click();
    flushSync();
    ([...target.querySelectorAll("details button")].find((b) => b.textContent?.includes("Remove selected (2)")) as HTMLElement).click();
    await settle();
    expect(lastBody()).toBe("a and ==b== and c");
  });

  it("copies the Markdown without the notes", async () => {
    const writeText = vi.fn(async (_text: string) => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const target = await open('A ==cup=={blue note="secret"} and ==tea==');
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.includes("Copy Markdown without notes")) as HTMLElement).click();
    await settle();
    expect(writeText).toHaveBeenCalledWith("A ==cup=={blue} and ==tea==");
    expect(target.textContent).toContain("Markdown copied");
  });

  it("does not add highlights to a note that is already at the size limit", async () => {
    const target = await open("word " + "x".repeat(19_993));
    selectText(target, "word");
    named(target, "Highlight").click();
    await settle();
    expect(change).not.toHaveBeenCalled();
    expect(target.textContent).toContain("too long");
  });
});
