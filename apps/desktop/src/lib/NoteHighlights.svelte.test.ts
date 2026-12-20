// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_COLOR_KEY, defaultColor, setDefaultColor } from "./defaultColor.svelte";
import NoteHighlights from "./NoteHighlights.svelte";

// The notes of the highlights are kept in the database under the id each one has in the text.
const api = {
  highlightNotes: vi.fn(async () => [] as { id: string; note: string }[]),
  setHighlightNotes: vi.fn(async (_itemId: number, _notes: { id: string; note: string }[]) => {}),
};
vi.mock("./context", () => ({ useApi: () => api }));

// jsdom has no layout: a selection sits at the top left of the window.
Range.prototype.getBoundingClientRect = () => new DOMRect(300, 200, 60, 18);
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
Element.prototype.scrollIntoView ??= () => {};
// jsdom has no modal dialogs.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};
const mounted: ReturnType<typeof mount>[] = [];
/** Opens the window with the list of highlights. */
const openList = (target: HTMLElement) => {
  ([...target.querySelectorAll("button")].find((b) => /^\s*Highlights: \d+/.test(b.textContent ?? "")) as HTMLElement).click();
  flushSync();
};
let host: { source: string } = { source: "" };
const change = vi.fn(async (_body: string) => {});

beforeEach(() => {
  api.highlightNotes.mockReset();
  api.highlightNotes.mockImplementation(async () => []);
  api.setHighlightNotes.mockReset();
  api.setHighlightNotes.mockImplementation(async () => {});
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

async function open(source: string, itemId: number | null = 5) {
  const target = document.body.appendChild(document.createElement("div"));
  // Like a real parent: what is stored comes back as the new text.
  const props = $state({
    itemId: itemId ?? undefined,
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
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "hot" }]);
    const target = await open("A ==cup of tea=={blue id=abcd1234} and ==cake==.");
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
    // The comma that touches the words is drawn in.
    expect(lastBody()).toBe("A ==cup of tea,== please.");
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
    expect(lastBody()).toBe("A cup of ==tea,== please.");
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
  it("stores a note in the database under a new id, and the text only gets the id", async () => {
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
    const stored = api.setHighlightNotes.mock.calls.at(-1)!;
    expect(stored[0]).toBe(5);
    expect(stored[1]).toEqual([{ id: expect.stringMatching(/^[a-z0-9]{8}$/), note: 'hot "and" sweet' }]);
    // The note is stored before the text that names it, and never goes into the text.
    expect(lastBody()).toBe(`A ==cup of tea=={id=${stored[1][0].id}} please`);
    expect(lastBody()).not.toContain("hot");
  });

  it("changes a note under its own id, and clears it by taking the id off", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "old" }]);
    const target = await open("A ==cup of tea=={id=abcd1234} please");
    mark(target).click();
    flushSync();
    const field = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    expect(field.value).toBe("old");
    field.value = "new";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    expect(api.setHighlightNotes).toHaveBeenLastCalledWith(5, [{ id: "abcd1234", note: "new" }]);
    expect(change).not.toHaveBeenCalled();
    mark(target).click();
    flushSync();
    const again = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    again.value = "";
    again.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    expect(api.setHighlightNotes).toHaveBeenLastCalledWith(5, [{ id: "abcd1234", note: "" }]);
    expect(lastBody()).toBe("A ==cup of tea== please");
  });

  it("does not store a note for a note that is not saved yet", async () => {
    const target = await open("A ==cup== please", null);
    expect([...target.querySelectorAll("button")].some((b) => b.title === "Add a note to this phrase")).toBe(false);
    mark(target).click();
    flushSync();
    const field = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    field.value = "x";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    expect(api.setHighlightNotes).not.toHaveBeenCalled();
    expect(change.mock.calls).toEqual([]);
    expect(target.textContent).toContain("Save the note before adding notes");
  });

  it("changes the color and removes the highlight", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "n" }]);
    const target = await open("A ==cup of tea=={id=abcd1234} please");
    mark(target).click();
    flushSync();
    toolbar(target)!.querySelector<HTMLElement>('[aria-label="Green"]')!.click();
    await settle();
    expect(lastBody()).toBe("A ==cup of tea=={green id=abcd1234} please");
    mark(target).click();
    flushSync();
    // The highlight has a note, so removing it asks twice.
    named(target, "Remove highlight").click();
    await settle();
    expect(lastBody()).toBe("A ==cup of tea=={green id=abcd1234} please");
    named(target, "Confirm").click();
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
    openList(target);
    const boxes = target.querySelectorAll<HTMLInputElement>("dialog li input[type=checkbox]");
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

describe("what the review found", () => {
  it("shows the note badge only for a highlight whose note exists", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "hot" }]);
    const target = await open("==a=={id=abcd1234} ==b=={id=zzzz9999} ==c==");
    await settle();
    const marks = target.querySelectorAll("mark.hl");
    expect(marks[0].hasAttribute("data-note")).toBe(true);
    expect(marks[1].hasAttribute("data-note")).toBe(false);
    expect(marks[2].hasAttribute("data-note")).toBe(false);
  });

  it("holds the notes of a draft until the editor stores them", async () => {
    const held: { id: string; note: string }[][] = [];
    const target = document.body.appendChild(document.createElement("div"));
    const props = $state({ source: "A ==cup==", itemId: 5, change: async (b: string) => void (props.source = b), draftNotes: new Map<string, string>(), onNotes: (l: { id: string; note: string }[]) => void held.push(l) });
    mounted.push(mount(NoteHighlights, { target, props }));
    await settle();
    flushSync();
    mark(target).click();
    flushSync();
    const field = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    field.value = "draft note";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    // Nothing stored: the editor holds it.
    expect(api.setHighlightNotes).not.toHaveBeenCalled();
    expect(held.at(-1)).toEqual([{ id: expect.stringMatching(/^[a-z0-9]{8}$/), note: "draft note" }]);
  });

  it("Undo brings back a note that was cleared", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "keep me" }]);
    const target = await open("A ==cup=={id=abcd1234} please");
    mark(target).click();
    flushSync();
    const field = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    field.value = "";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    flushSync();
    expect(api.setHighlightNotes).toHaveBeenLastCalledWith(5, [{ id: "abcd1234", note: "" }]);
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo") as HTMLElement).click();
    await settle();
    expect(api.setHighlightNotes).toHaveBeenLastCalledWith(5, [{ id: "abcd1234", note: "keep me" }]);
    expect(lastBody()).toBe("A ==cup=={id=abcd1234} please");
  });

  it("Undo of a removal writes the note back too, since saving the text drops notes it no longer names", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "keep me" }]);
    const target = await open("A ==cup=={id=abcd1234} please");
    mark(target).click();
    flushSync();
    named(target, "Remove highlight").click();
    await settle();
    named(target, "Confirm").click();
    await settle();
    flushSync();
    expect(lastBody()).toBe("A cup please");
    api.setHighlightNotes.mockClear();
    change.mockClear();
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo") as HTMLElement).click();
    await settle();
    expect(api.setHighlightNotes).toHaveBeenCalledWith(5, [{ id: "abcd1234", note: "keep me" }]);
    expect(lastBody()).toBe("A ==cup=={id=abcd1234} please");
  });

  it("Select all ticks only the rows the filter shows", async () => {
    const target = await open("==cup== and ==cake== and ==lemon==");
    openList(target);
    const field = target.querySelector<HTMLInputElement>('input[type="search"]')!;
    field.value = "ca";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    (target.querySelector('dialog input[type="checkbox"]') as HTMLInputElement).click();
    flushSync();
    expect(target.textContent).toContain("Remove selected (1)");
  });
});

describe("the list window", () => {
  it("is a window opened from a button, and a row opens the panel of its highlight", async () => {
    const target = await open("==a== and ==b==");
    expect(target.querySelector("dialog")).toBeNull();
    openList(target);
    expect(target.querySelector("dialog")).not.toBeNull();
    expect(target.querySelector("dialog")!.getAttribute("aria-label")).toBe("Highlights: 2");
    target.querySelectorAll<HTMLElement>("dialog li button[data-panel-opener]")[1].click();
    await settle();
    flushSync();
    expect(target.querySelector("dialog")).toBeNull();
    expect(toolbar(target)).not.toBeNull();
  });

  it("closes with its X and has no button when there are no highlights", async () => {
    const target = await open("==a==");
    openList(target);
    (target.querySelector('dialog button[aria-label="Close the list"]') as HTMLElement).click();
    flushSync();
    expect(target.querySelector("dialog")).toBeNull();
    const none = await open("nothing here");
    expect([...none.querySelectorAll("button")].some((b) => /Highlights: \d/.test(b.textContent ?? ""))).toBe(false);
  });
});

describe("the restored features", () => {
  it("splits a highlight into words from its panel, keeping the color and the note on the first", async () => {
    const target = await open("A ==cup of tea=={blue id=abcd1234} please");
    mark(target).click();
    flushSync();
    named(target, "Split into words").click();
    await settle();
    expect(lastBody()).toBe("A ==cup=={blue id=abcd1234} ==of=={blue} ==tea=={blue} please");
    expect(target.textContent).toContain("Split into 3 words");
  });

  it("does not offer to split a single word", async () => {
    const target = await open("A ==cup== please");
    mark(target).click();
    flushSync();
    expect([...toolbar(target)!.querySelectorAll("button")].some((b) => b.textContent?.includes("Split into words"))).toBe(false);
  });

  it("narrows the list with the filter, by text or by note", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "a hot drink" }]);
    const target = await open("==cup=={id=abcd1234} and ==cake== and ==lemon==");
    openList(target);
    const rows = () => target.querySelectorAll("dialog li").length;
    expect(rows()).toBe(3);
    const field = target.querySelector<HTMLInputElement>('input[type="search"]')!;
    field.value = "lem";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(rows()).toBe(1);
    field.value = "HOT";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(rows()).toBe(1);
    expect(target.querySelector("dialog li")?.textContent).toContain("cup");
  });

  it("asks twice before removing highlights that carry notes, in the selection, the list and the ticked rows", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "n" }]);
    const target = await open("==cup=={id=abcd1234} and ==cake==");
    openList(target);
    // The list's X.
    const x = () => target.querySelector<HTMLElement>('dialog li button[aria-label^="Remove the highlight"]')!;
    x().click();
    await settle();
    flushSync();
    expect(change).not.toHaveBeenCalled();
    expect(x().title).toBe("Click again to remove the highlight and its note");
    x().click();
    await settle();
    expect(lastBody()).toBe("cup and ==cake==");
    // Ticked rows, one with a note.
    change.mockClear();
    const again = await open("==cup=={id=abcd1234} and ==cake==");
    openList(again);
    again.querySelector<HTMLInputElement>('dialog li input[type="checkbox"]')!.click();
    flushSync();
    const removeTicked = () => [...again.querySelectorAll("dialog button")].find((b) => /Remove selected|Confirm/.test(b.textContent ?? "")) as HTMLElement;
    removeTicked().click();
    await settle();
    expect(change).not.toHaveBeenCalled();
    expect(removeTicked().textContent).toContain("Confirm");
    removeTicked().click();
    await settle();
    expect(lastBody()).toBe("cup and ==cake==");
  });

  it("copies the note when a highlight with one is cut in two", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "abcd1234", note: "hot" }]);
    const target = await open("==one two three=={blue id=abcd1234}");
    defaultColor.eraser = true;
    selectText(target, "two");
    await settle();
    const stored = api.setHighlightNotes.mock.calls.at(-1)!;
    expect(stored[1]).toEqual([{ id: expect.stringMatching(/^[a-z0-9]{8}$/), note: "hot" }]);
    expect(stored[1][0].id).not.toBe("abcd1234");
    expect(lastBody()).toBe(`==one=={blue id=abcd1234} two ==three=={blue id=${stored[1][0].id}}`);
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
    expect(lastBody()).toBe("==Tea== is nice. I like ==tea.== Teas differ.");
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
    openList(target);
    const boxes = target.querySelectorAll<HTMLInputElement>("dialog li input[type=checkbox]");
    boxes[0].click();
    boxes[2].click();
    flushSync();
    ([...target.querySelectorAll("dialog button")].find((b) => b.textContent?.includes("Remove selected (2)")) as HTMLElement).click();
    await settle();
    expect(lastBody()).toBe("a and ==b== and c");
  });

  it("copies the Markdown without the notes", async () => {
    const writeText = vi.fn(async (_text: string) => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const target = await open("A ==cup=={blue id=abcd1234} and ==tea==");
    (target.querySelector('button[aria-label="Copy Markdown without notes"]') as HTMLElement).click();
    await settle();
    expect(writeText).toHaveBeenCalledWith("A ==cup=={blue} and ==tea==");
    // A small tooltip on the button, not a message in the page.
    expect(target.querySelector(".phrase-tip[role=status]")?.textContent).toBe("Copied");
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
