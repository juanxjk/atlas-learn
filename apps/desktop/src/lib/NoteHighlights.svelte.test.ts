// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_COLOR_KEY, defaultColor, setDefaultColor } from "./defaultColor.svelte";
import NoteHighlights from "./NoteHighlights.svelte";

// The notes of the highlights are kept in the database under the id each one has in the text.
const api = {
  highlightNotes: vi.fn(async () => [] as { id: string; note: string }[]),
  setHighlightNotes: vi.fn(async (_itemId: number, _notes: { id: string; note: string }[]) => {}),
  highlightCardsMade: vi.fn(async (_itemId: number) => [] as number[]),
  createHighlightCards: vi.fn(async (_itemId: number, cards: { id: string }[]) => ({ added: cards.length, skipped: 0 })),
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
    expect([...toolbar(target)!.querySelectorAll("button")].map((b) => b.textContent!.trim())).toEqual(["Highlight", "Note", "To learn", "Known", "Each word"]);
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

  it("shows the shortcut help only before the first highlight, and each shortcut in its button's title", async () => {
    const empty = await open("A cup of tea.");
    expect(empty.textContent).toContain("Select a word or phrase");
    selectText(empty, "cup");
    expect(named(empty, "Highlight").title).toBe("Highlight this text (H)");
    expect(named(empty, "Known").title).toMatch(/\(K\)$/);
    const full = await open("A ==cup== of tea.");
    expect(full.textContent).not.toContain("Select a word or phrase");
  });

  it("shows Highlight as pressed when the selection is inside a highlight", async () => {
    const target = await open("A ==cup of tea== please.");
    selectText(target, "cup");
    expect(named(target, "Highlight").getAttribute("aria-pressed")).toBe("true");
    selectText(target, "please");
    expect(named(target, "Highlight").getAttribute("aria-pressed")).toBe("false");
  });

  it("refuses text it cannot place and says so", async () => {
    const target = await open("Use `code` here");
    selectText(target, "code");
    named(target, "Highlight").click();
    await settle();
    expect(change).not.toHaveBeenCalled();
    // A tooltip by the selection, never a line pushed into the page.
    expect(target.querySelector(".phrase-warn[role=status]")?.textContent).toContain("can't be highlighted here");
    expect(target.querySelector("p[role=status]")).toBeNull();
  });

  it("says so when only part of a selection could be highlighted", async () => {
    const target = await open("**Note.**, see (tea)**Link:** now\n\nand this line");
    selectText(target, ", see", "this line");
    named(target, "Highlight").click();
    await settle();
    expect(change).toHaveBeenCalledTimes(1);
    expect(target.querySelector(".phrase-warn[role=status]")?.textContent).toContain("Part of the selection");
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
    expect([...target.querySelectorAll("button")].some((b) => b.title.startsWith("Highlight and add a note"))).toBe(false);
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
    const held: { id: string; note?: string }[][] = [];
    const target = document.body.appendChild(document.createElement("div"));
    const props = $state({ source: "A ==cup==", itemId: 5, change: async (b: string) => void (props.source = b), draftNotes: new Map<string, { id: string; note?: string }>(), onNotes: (l: { id: string; note?: string }[]) => void held.push(l) });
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
    expect(api.setHighlightNotes).toHaveBeenLastCalledWith(5, [{ id: "abcd1234", note: "keep me", status: "" }]);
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
    expect(api.setHighlightNotes).toHaveBeenCalledWith(5, [{ id: "abcd1234", note: "keep me", status: "" }]);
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
    expect(stored[1]).toEqual([{ id: expect.stringMatching(/^[a-z0-9]{8}$/), note: "hot", status: "" }]);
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

  it("does not add highlights to a note that is already at the size limit", async () => {
    const target = await open("word " + "x".repeat(19_993));
    selectText(target, "word");
    named(target, "Highlight").click();
    await settle();
    expect(change).not.toHaveBeenCalled();
    expect(target.textContent).toContain("too long");
  });
});

describe("learning status", () => {
  type Row = { id: string; note: string; status?: string; card?: boolean };
  const rows = (list: Row[]) => api.highlightNotes.mockImplementation(async () => list as { id: string; note: string }[]);
  const written = () => api.setHighlightNotes.mock.calls.at(-1)?.[1] as { id: string; note?: string; status?: string }[];
  const idIn = (body: string | undefined, index = 0) => [...(body ?? "").matchAll(/id=([a-z0-9]+)/g)][index]?.[1];

  it("draws the stored status on the mark, never in the text, and counts words by status", async () => {
    rows([
      { id: "aaaa1111", note: "", status: "study" },
      { id: "bbbb2222", note: "x", status: "known" },
      { id: "cccc3333", note: "", status: "known" },
    ]);
    const target = await open("==tea=={id=aaaa1111} ==Tea=={id=cccc3333} ==cup=={id=bbbb2222} ==cake==");
    await settle();
    expect(mark(target, 0).getAttribute("data-status")).toBe("study");
    expect(mark(target, 2).getAttribute("data-status")).toBe("known");
    expect(mark(target, 3).hasAttribute("data-status")).toBe(false);
    // "tea" is one word, known because one of its highlights is.
    expect(target.textContent).toContain("Known: 2 · To learn: 0");
  });

  it("shows no counter when nothing has a status", async () => {
    const target = await open("A ==cup== of tea.");
    expect(target.textContent).not.toContain("known ·");
  });

  it("To learn highlights the selection with an id and stores the status before the text", async () => {
    const order: string[] = [];
    api.setHighlightNotes.mockImplementation(async () => void order.push("status"));
    change.mockImplementation(async () => void order.push("text"));
    const target = await open("A cup of tea, please.");
    selectText(target, "tea");
    named(target, "To learn").click();
    await settle();
    const id = idIn(lastBody());
    expect(lastBody()).toBe(`A cup of ==tea,=={id=${id}} please.`);
    expect(written()).toEqual([{ id, status: "study" }]);
    expect(order).toEqual(["status", "text"]);
  });

  it("pressing the status a highlight has takes it off, and the id goes when nothing else is kept", async () => {
    rows([{ id: "aaaa1111", note: "", status: "known" }]);
    const target = await open("A ==cup=={id=aaaa1111} of tea.");
    selectText(target, "cup");
    expect(named(target, "Known").getAttribute("aria-pressed")).toBe("true");
    named(target, "Known").click();
    await settle();
    expect(written()).toEqual([{ id: "aaaa1111", status: "" }]);
    expect(lastBody()).toBe("A ==cup== of tea.");
  });

  it("keeps the id when the status goes but a note or a card stays", async () => {
    rows([{ id: "aaaa1111", note: "hot", status: "known" }, { id: "bbbb2222", note: "", status: "study", card: true }]);
    const target = await open("A ==cup=={id=aaaa1111} of ==tea=={id=bbbb2222}.");
    selectText(target, "cup");
    named(target, "Known").click();
    await settle();
    expect(written()).toEqual([{ id: "aaaa1111", status: "" }]);
    expect(change).not.toHaveBeenCalled();
    selectText(target, "tea");
    named(target, "To learn").click();
    await settle();
    expect(written()).toEqual([{ id: "bbbb2222", status: "" }]);
    expect(change).not.toHaveBeenCalled();
  });

  it("clearing the note of a highlight with a status keeps its id", async () => {
    rows([{ id: "aaaa1111", note: "hot", status: "study" }]);
    const target = await open("A ==cup=={id=aaaa1111} please");
    mark(target).click();
    flushSync();
    const field = toolbar(target)!.querySelector<HTMLInputElement>("input")!;
    field.value = "";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    named(target, "Save").click();
    await settle();
    expect(written()).toEqual([{ id: "aaaa1111", note: "" }]);
    expect(change).not.toHaveBeenCalled();
  });

  it("chooses a status in the panel, which stays open", async () => {
    const target = await open("A ==cup== please");
    mark(target).click();
    flushSync();
    const group = toolbar(target)!.querySelector<HTMLElement>("[role=radiogroup][aria-labelledby=phrase-status-label]")!;
    expect([...group.querySelectorAll("[role=radio]")].map((b) => b.textContent!.trim())).toEqual(["None", "To learn", "Known"]);
    group.querySelector<HTMLElement>('[data-status-choice="known"]')!.click();
    await settle();
    flushSync();
    const id = idIn(lastBody());
    expect(lastBody()).toBe(`A ==cup=={id=${id}} please`);
    expect(written()).toEqual([{ id, status: "known" }]);
    expect(toolbar(target)).not.toBeNull();
  });

  it("Undo of a removal brings the status back", async () => {
    rows([{ id: "aaaa1111", note: "", status: "study" }]);
    const target = await open("A ==cup=={id=aaaa1111} please");
    mark(target).click();
    flushSync();
    named(target, "Remove highlight").click();
    await settle();
    expect(lastBody()).toBe("A cup please");
    api.setHighlightNotes.mockClear();
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo") as HTMLElement).click();
    await settle();
    expect(api.setHighlightNotes).toHaveBeenCalledWith(5, [{ id: "aaaa1111", note: "", status: "study" }]);
    expect(lastBody()).toBe("A ==cup=={id=aaaa1111} please");
  });

  it("sets the status of the ticked rows in one change and one write", async () => {
    const target = await open("==one== ==two== ==three==");
    openList(target);
    const boxes = [...document.querySelectorAll<HTMLInputElement>("dialog li input[type=checkbox]")];
    boxes[0].click();
    boxes[2].click();
    flushSync();
    const choose = document.querySelector<HTMLSelectElement>('dialog select[aria-label^="Set status"]')!;
    choose.value = "known";
    choose.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(change).toHaveBeenCalledTimes(1);
    const [a, b] = [idIn(lastBody(), 0), idIn(lastBody(), 1)];
    expect(lastBody()).toBe(`==one=={id=${a}} ==two== ==three=={id=${b}}`);
    expect(written()).toEqual([
      { id: a, status: "known" },
      { id: b, status: "known" },
    ]);
  });

  it("filters the list by status and switches it with two toggles", async () => {
    rows([{ id: "aaaa1111", note: "", status: "study" }]);
    const target = await open("==one=={id=aaaa1111} ==two==");
    openList(target);
    const filter = document.querySelector<HTMLSelectElement>('dialog select[aria-label="Show highlights by learning status"]')!;
    filter.value = "study";
    filter.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
    expect([...document.querySelectorAll("dialog li")].map((li) => li.textContent)).toEqual([expect.stringContaining("one")]);
    const study = document.querySelector<HTMLElement>('dialog [data-status-toggle="study"]')!;
    expect(study.getAttribute("aria-pressed")).toBe("true");
    document.querySelector<HTMLElement>('dialog [data-status-toggle="known"]')!.click();
    await settle();
    expect(written()).toEqual([{ id: "aaaa1111", status: "known" }]);
  });

  it("says so when the list's filter matches nothing", async () => {
    const target = await open("A ==cup== of ==tea== today.");
    openList(target);
    expect(document.querySelector("dialog")!.textContent).not.toContain("No highlights match.");
    const filter = document.querySelector<HTMLInputElement>("dialog input[type=search]")!;
    filter.value = "coffee";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(document.querySelector("dialog")!.textContent).toContain("No highlights match.");
  });

  it("puts a row's note on a line of its own, with the whole note in its title", async () => {
    api.highlightNotes.mockImplementation(async () => [{ id: "aaaa1111", note: "a small bowl for drinks" }]);
    const target = await open("A ==cup=={id=aaaa1111} of tea.");
    openList(target);
    const note = document.querySelector<HTMLElement>("dialog li .row-note")!;
    expect(note.textContent).toBe("a small bowl for drinks");
    expect(note.title).toBe("a small bowl for drinks");
    // The remove button is hidden until the row is hovered or focused, and stays in the tab order.
    const remove = document.querySelector<HTMLButtonElement>('dialog li button[aria-label^="Remove the highlight"]')!;
    expect(remove.className).toContain("opacity-0");
    expect(remove.className).toContain("group-focus-within:opacity-100");
    expect(remove.tabIndex).toBe(0);
  });

  it("lets go of the ticked rows when the filter changes, so a hidden row is never removed", async () => {
    const target = await open("A ==cup== of ==tea== today.");
    openList(target);
    document.querySelector<HTMLInputElement>('dialog li input[type=checkbox]')!.click();
    flushSync();
    expect(document.querySelector("dialog")!.textContent).toContain("Remove selected (1)");
    const filter = document.querySelector<HTMLInputElement>("dialog input[type=search]")!;
    filter.value = "tea";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(document.querySelector("dialog")!.textContent).not.toContain("Remove selected");
    filter.value = "";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect([...document.querySelectorAll<HTMLInputElement>("dialog li input[type=checkbox]")].map((c) => c.checked)).toEqual([false, false]);
    expect(change).not.toHaveBeenCalled();
  });

  it("holds the status toggles while a change is stored, so a second click is not lost", async () => {
    let release = () => {};
    api.setHighlightNotes.mockImplementationOnce(() => new Promise<void>((done) => (release = done)));
    const target = await open("A ==cup=={id=aaaa1111} of tea.");
    openList(target);
    const study = () => document.querySelector<HTMLButtonElement>('dialog [data-status-toggle="study"]')!;
    study().click();
    await settle();
    flushSync();
    expect(study().disabled).toBe(true);
    expect(document.querySelector<HTMLButtonElement>('dialog [data-status-toggle="known"]')!.disabled).toBe(true);
    release();
    await settle();
    flushSync();
    expect(study().disabled).toBe(false);
    expect(study().getAttribute("aria-pressed")).toBe("true");
  });

  it("takes back the rows written for a new id when the text then fails to save", async () => {
    const target = await open("A cup of tea.");
    change.mockImplementationOnce(async () => {
      throw new Error("the note changed elsewhere");
    });
    selectText(target, "cup");
    named(target, "To learn").click();
    await settle();
    flushSync();
    const calls = api.setHighlightNotes.mock.calls.map((c) => c[1]);
    expect(calls).toHaveLength(2);
    const id = (calls[0] as { id: string }[])[0].id;
    expect(calls[0]).toEqual([{ id, status: "study" }]);
    expect(calls[1]).toEqual([{ id, note: "", status: "" }]);
    expect(target.textContent).toContain("the note changed elsewhere");
  });

  it("Each word highlights each word of a selection on its own, to learn", async () => {
    const target = await open("Red green blue sky.");
    selectText(target, "green", "blue");
    named(target, "Each word").click();
    await settle();
    const ids = [0, 1].map((i) => idIn(lastBody(), i));
    expect(lastBody()).toBe(`Red ==green=={id=${ids[0]}} ==blue=={id=${ids[1]}} sky.`);
    expect(written()).toEqual(ids.map((id) => ({ id, status: "study" })));
    // Said in the Undo pill, never as a line in the page.
    const pill = target.querySelector(".phrase-undo")!;
    expect(pill.textContent).toContain("2 words marked to learn");
    expect(pill.textContent).toContain("Undo");
  });

  it("offers no Each word for a selection that touches a highlight or has one word", async () => {
    const target = await open("Red ==green== blue sky.");
    selectText(target, "green", "blue");
    expect(toolbar(target)!.textContent).not.toContain("Each word");
    selectText(target, "sky");
    expect(toolbar(target)!.textContent).not.toContain("Each word");
  });

  it("splitting keeps the status on every word", async () => {
    rows([{ id: "aaaa1111", note: "", status: "study" }]);
    const target = await open("==hot tea=={id=aaaa1111}");
    mark(target).click();
    flushSync();
    named(target, "Split into words").click();
    await settle();
    const second = idIn(lastBody(), 1);
    expect(lastBody()).toBe(`==hot=={id=aaaa1111} ==tea=={id=${second}}`);
    expect(written()).toEqual([{ id: second, status: "study" }]);
  });

  it("holds a status set in the editor's preview until the note is saved", async () => {
    const held: { id: string; status?: string }[][] = [];
    const target = document.body.appendChild(document.createElement("div"));
    const props = $state({ source: "A ==cup==", itemId: 5, change: async (b: string) => void (props.source = b), draftNotes: new Map<string, { id: string; status?: "" | "study" | "known" }>(), onNotes: (l: { id: string; status?: string }[]) => void held.push(l) });
    mounted.push(mount(NoteHighlights, { target, props }));
    await settle();
    flushSync();
    selectText(target, "cup");
    named(target, "To learn").click();
    await settle();
    expect(api.setHighlightNotes).not.toHaveBeenCalled();
    expect(held.at(-1)).toEqual([{ id: expect.stringMatching(/^[a-z0-9]{8}$/), status: "study" }]);
  });

  it("offers no status for a note that is not saved yet", async () => {
    const target = await open("A cup of tea.", null);
    selectText(target, "cup");
    expect(toolbar(target)!.textContent).not.toContain("To learn");
  });
});

describe("cards from the list", () => {
  it("gives the chosen highlights ids, stores the typed note, makes one card per word and says so", async () => {
    api.createHighlightCards.mockClear();
    const target = await open("I drink ==tea== and more ==Tea== today.");
    openList(target);
    ([...document.querySelectorAll("dialog button")].find((b) => b.textContent?.includes("Make cards")) as HTMLElement).click();
    await settle();
    flushSync();
    const dialog = [...document.querySelectorAll("dialog")].find((d) => d.textContent?.includes("Cards from highlighted words"))!;
    expect(dialog.querySelectorAll("li").length).toBe(1);
    const note = dialog.querySelector<HTMLInputElement>("li input[type=text]")!;
    note.value = "chá";
    note.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    // A single word starts ticked.
    expect(dialog.querySelector<HTMLInputElement>("li input[type=checkbox]")!.checked).toBe(true);
    ([...dialog.querySelectorAll("button")].find((b) => b.textContent?.includes("Create cards")) as HTMLElement).click();
    await settle();
    const id = /id=([a-z0-9]+)/.exec(lastBody() ?? "")![1];
    expect(lastBody()).toBe(`I drink ==tea=={id=${id}} and more ==Tea== today.`);
    expect(api.setHighlightNotes).toHaveBeenCalledWith(5, [{ id, note: "chá" }]);
    expect(api.createHighlightCards).toHaveBeenCalledWith(5, [{ id, front: "**tea**\n\n> I drink tea and more Tea today.", back: "chá" }]);
    flushSync();
    // Said in the pill, with no Undo (it would not take the cards back), and with nothing about cards already there.
    const pill = target.querySelector(".phrase-undo")!;
    expect(pill.textContent).toContain("Cards created: 1.");
    expect(pill.textContent).not.toContain("Already there");
    expect(pill.textContent).not.toContain("Undo");
  });

  it("closes the cards dialog when the highlights change under it, so it never acts on other words", async () => {
    const target = await open("I drink ==tea== and ==milk== today.");
    openList(target);
    ([...document.querySelectorAll("dialog button")].find((b) => b.textContent?.includes("Make cards")) as HTMLElement).click();
    await settle();
    flushSync();
    expect(document.body.textContent).toContain("Cards from highlighted words");
    host.source = "I drink ==coffee== and ==milk== today.";
    await settle();
    flushSync();
    expect(document.body.textContent).not.toContain("Cards from highlighted words");
  });

  it("offers no cards in the editor's draft", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    const props = $state({ source: "A ==cup==", itemId: 5, change: async (b: string) => void (props.source = b), draftNotes: new Map(), onNotes: () => {} });
    mounted.push(mount(NoteHighlights, { target, props }));
    await settle();
    flushSync();
    openList(target);
    expect(document.querySelector("dialog")!.textContent).not.toContain("Make cards");
  });
});

describe("many highlights at once", () => {
  it("Undo restores more than 500 statuses in parts of 500, before the text", async () => {
    const ids = Array.from({ length: 600 }, (_, i) => `id${String(i).padStart(4, "0")}`);
    api.highlightNotes.mockImplementation(async () => ids.map((id) => ({ id, note: "", status: "study" })) as { id: string; note: string }[]);
    const source = ids.map((id, i) => `==w${i}=={id=${id}}`).join(" ");
    const target = await open(source);
    openList(target);
    document.querySelector<HTMLInputElement>("dialog label input[type=checkbox]")!.click();
    flushSync();
    ([...document.querySelectorAll("dialog button")].find((b) => b.textContent?.includes("Remove selected")) as HTMLElement).click();
    await settle();
    expect(lastBody()).toBe(ids.map((_, i) => `w${i}`).join(" "));
    api.setHighlightNotes.mockClear();
    ([...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo") as HTMLElement).click();
    await settle();
    expect(api.setHighlightNotes.mock.calls.map((c) => c[1].length)).toEqual([500, 100]);
    expect(lastBody()).toBe(source);
  });

  it("refuses to set the status of more than 500 highlights in one go", async () => {
    const source = Array.from({ length: 501 }, (_, i) => `==w${i}==`).join(" ");
    const target = await open(source);
    openList(target);
    document.querySelector<HTMLInputElement>("dialog label input[type=checkbox]")!.click();
    flushSync();
    const choose = document.querySelector<HTMLSelectElement>('dialog select[aria-label^="Set status"]')!;
    choose.value = "known";
    choose.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    flushSync();
    expect(api.setHighlightNotes).not.toHaveBeenCalled();
    expect(change).not.toHaveBeenCalled();
    expect(target.textContent).toContain("Choose at most 500 highlights at a time.");
  });
});

describe("painting over highlights that keep something", () => {
  it("hands the note of the only one to the new highlight, without asking", async () => {
    api.highlightNotes.mockResolvedValueOnce([{ id: "aaaa", note: "mine" }]);
    const target = await open("==The area=={id=aaaa} $A$ ==is big==");
    selectText(target, "The", "big");
    named(target, "Highlight").click();
    await settle();
    expect(lastBody()).toBe("==The area $A$ is big=={id=aaaa}");
  });

  it("asks before the notes of several are lost, and Undo brings them back", async () => {
    api.highlightNotes.mockResolvedValueOnce([
      { id: "aaaa", note: "one" },
      { id: "bbbb", note: "two" },
    ]);
    const target = await open("==tea=={id=aaaa} and ==cake=={id=bbbb} now");
    change.mockClear();
    selectText(target, "tea", "now");
    named(target, "Highlight").click();
    await settle();
    flushSync();
    expect(change).not.toHaveBeenCalled();
    // Releasing the key that asked, or a scroll, leaves the question, with its button focused for the keyboard.
    document.dispatchEvent(new KeyboardEvent("keyup", { key: "h", bubbles: true }));
    window.dispatchEvent(new Event("scroll"));
    flushSync();
    expect(document.activeElement).toBe(named(target, "Confirm"));
    expect(toolbar(target)!.textContent).toContain("1");
    named(target, "Confirm").click();
    await settle();
    expect(lastBody()).toBe("==tea and cake now=={id=aaaa}");
    api.setHighlightNotes.mockClear();
    [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Undo")!.click();
    await settle();
    expect(lastBody()).toBe("==tea=={id=aaaa} and ==cake=={id=bbbb} now");
    expect(api.setHighlightNotes.mock.calls.flatMap((c) => c[1])).toContainEqual({ id: "bbbb", note: "two", status: "" });
  });

  it.each([
    ["==a b c==\nnext line", "c", "next", /^==a b== ==c=={id=(\w+)}\n==next=={id=(\w+)} line$/],
    ["==1. tea pot=={id=bbbb} and more", "tea", "more", /^==1\.=={id=bbbb} ==tea pot and more=={id=(\w+)}$/],
  ])("Known gives the status to the newly painted highlight: %j", async (text, from, to, expected) => {
    api.highlightNotes.mockResolvedValueOnce([{ id: "bbbb", note: "mine" }]);
    const target = await open(text);
    selectText(target, from, to);
    api.setHighlightNotes.mockClear();
    named(target, "Known").click();
    await settle();
    const written = api.setHighlightNotes.mock.calls.flatMap((c) => c[1]);
    const body = lastBody()!;
    const ids = expected.exec(body)?.slice(1);
    expect(ids, body).toBeTruthy();
    expect(written).toEqual(ids!.map((id) => ({ id, status: "known" })));
  });

  it("does nothing when the text changed while the question waited", async () => {
    api.highlightNotes.mockResolvedValueOnce([
      { id: "aaaa", note: "one" },
      { id: "bbbb", note: "two" },
    ]);
    const target = await open("==tea=={id=aaaa} and ==cake=={id=bbbb} now");
    change.mockClear();
    selectText(target, "tea", "now");
    named(target, "Highlight").click();
    await settle();
    flushSync();
    const button = named(target, "Confirm");
    host.source = "==tea=={id=aaaa} and ==cake=={id=bbbb} **now**";
    button.click();
    await settle();
    expect(change).not.toHaveBeenCalled();
  });
});

describe("a paragraph selected by a multi-click, as WebKit ends it", () => {
  const block = "```python\nprint(1)\n```";
  const source = `A list holds values.\n\n${block}`;
  /** From the start of the first paragraph to the start of what follows it, or past the note with `last`. */
  function multiClick(target: HTMLElement, last = false) {
    const region = target.querySelector("[role=region]")!;
    const paragraphs = region.querySelectorAll(".md p");
    const range = document.createRange();
    range.setStart((last ? paragraphs[paragraphs.length - 1] : paragraphs[0]).firstChild!, 0);
    if (last) range.setEnd(region, region.childNodes.length);
    else range.setEnd(region.querySelector(".md pre")!, 0);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    finish();
  }
  const press = async (target: HTMLElement, name: string) => {
    named(target, name).click();
    await settle();
    flushSync();
  };

  it("highlights it and leaves the code block as it is", async () => {
    const target = await open(source);
    multiClick(target);
    await press(target, "Highlight");
    expect(lastBody()).toBe(`==A list holds values.==\n\n${block}`);
  });

  it("highlights the last paragraph of the note", async () => {
    const target = await open(`${block}\n\nA list holds values.`);
    multiClick(target, true);
    await press(target, "Highlight");
    expect(lastBody()).toBe(`${block}\n\n==A list holds values.==`);
  });

  it("adds a note", async () => {
    const target = await open(source);
    multiClick(target);
    await press(target, "Note");
    expect(lastBody()).toBe(`==A list holds values.==\n\n${block}`);
    expect(toolbar(target)!.querySelector("input")).not.toBeNull();
  });

  for (const [button, status] of [["To learn", "study"], ["Known", "known"]]) {
    it(`marks it: ${status}`, async () => {
      const target = await open(source);
      multiClick(target);
      await press(target, button);
      expect(lastBody()).toMatch(/^==A list holds values\.==\{id=[a-z0-9]+\}\n\n```python\nprint\(1\)\n```$/);
      expect(api.setHighlightNotes.mock.calls.at(-1)?.[1]).toMatchObject([{ status }]);
    });
  }

  it("works with the pen and the eraser", async () => {
    const target = await open(source);
    defaultColor.marker = true;
    multiClick(target);
    await settle();
    expect(lastBody()).toBe(`==A list holds values.==\n\n${block}`);
    flushSync();
    defaultColor.marker = false;
    defaultColor.eraser = true;
    multiClick(target);
    await settle();
    expect(lastBody()).toBe(source);
  });

  it("opens the note of a paragraph that starts with inline code", async () => {
    const target = await open(`\`go\` calls it now.\n\n${block}`);
    const region = target.querySelector("[role=region]")!;
    const range = document.createRange();
    range.setStart(region.querySelector(".md p code")!.firstChild!, 0);
    range.setEnd(region.querySelector(".md pre")!, 0);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    finish();
    await press(target, "Note");
    expect(lastBody()).toBe(`\`go\` ==calls it now.==\n\n${block}`);
    expect(toolbar(target)!.querySelector("input")).not.toBeNull();
  });
});

describe("a selection that code or a link cuts into several highlights", () => {
  const press = async (target: HTMLElement, label: string) => {
    finish();
    named(target, label).click();
    await settle();
    flushSync();
  };
  const statuses = () => api.setHighlightNotes.mock.calls.flatMap((c) => c[1] as unknown as { id: string; status: string }[]);

  it("gives To learn to every piece, and takes it off all of them when pressed again", async () => {
    const target = await open("use `x` here.");
    selectText(target, "use", "here.");
    await press(target, "To learn");
    const ids = [...host.source.matchAll(/id=([a-z0-9]+)/g)].map((m) => m[1]);
    expect(host.source).toBe(`==use=={id=${ids[0]}} \`x\` ==here.=={id=${ids[1]}}`);
    expect(statuses()).toEqual(ids.map((id) => expect.objectContaining({ id, status: "study" })));
    expect(change).toHaveBeenCalledTimes(1);

    api.setHighlightNotes.mockClear();
    selectText(target, "use", "here.");
    await press(target, "To learn");
    expect(host.source).toBe("==use== `x` ==here.==");
    expect(statuses()).toEqual(ids.map((id) => expect.objectContaining({ id, status: "" })));
  });

  it("highlights a paragraph that ends in a link, and keeps punctuation alone out of the words", async () => {
    const target = await open("See [docs](http://x.com).\n\nnext");
    selectText(target, "See", ").");
    await press(target, "Known");
    expect(host.source).toMatch(/^==See \[docs==\{id=[a-z0-9]+\}\]\(http:\/\/x\.com\)==\.==\n\nnext$/);
    expect(statuses()).toEqual([expect.objectContaining({ status: "known" })]);
  });

  it.each([
    ["See [docs](http://x.com)", "==See [docs==](http://x.com)"],
    ["- See [docs](http://x.com)", "- ==See [docs==](http://x.com)"],
    ["## See [docs](http://x.com)", "## ==See [docs==](http://x.com)"],
    ["[docs](http://x.com)", "[==docs==](http://x.com)"],
    ["See http://x.com", "==See== http://x.com"],
    ["Read https://x.com/A_(b)", "==Read== https://x.com/A_(b)"],
    ["See http://x.com/(a) now", "==See== http://x.com/(a) ==now=="],
    ["go http://x.com/a_(b)_c now", "==go== http://x.com/a_(b)_c ==now=="],
    ["(see http://x.com)", "==(see== http://x.com)"],
  ])("highlights %s", async (body, written) => {
    const target = await open(body);
    const block = target.querySelector<HTMLElement>(".md > *")!;
    const range = document.createRange();
    range.selectNodeContents(block);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    await press(target, "Highlight");
    expect(host.source).toBe(written);
  });
});

describe("a paragraph that ends in an address with parentheses", () => {
  it("gets To learn on its words", async () => {
    const target = await open("Read https://x.com/A_(b)");
    selectText(target, "Read", "b))");
    named(target, "To learn").click();
    await settle();
    const id = /id=([a-z0-9]+)/.exec(host.source)![1];
    expect(host.source).toBe(`==Read=={id=${id}} https://x.com/A_(b)`);
    expect(api.setHighlightNotes.mock.calls.flatMap((c) => c[1])).toEqual([expect.objectContaining({ id, status: "study" })]);
  });
});

describe("edges of a status on several pieces", () => {
  const press = async (target: HTMLElement, label: string) => {
    finish();
    named(target, label).click();
    await settle();
    flushSync();
  };

  it("sets the status of a piece whose id is repeated", async () => {
    api.highlightNotes.mockResolvedValueOnce([{ id: "aaaa", note: "n", status: "study" } as { id: string; note: string }]);
    const target = await open("==use=={id=aaaa} `x` ==tea=={id=aaaa}");
    selectText(target, "use", "tea");
    await press(target, "Known");
    const rows = new Map<string, string>();
    for (const c of api.setHighlightNotes.mock.calls.flatMap((c) => c[1] as unknown as { id: string; status: string }[])) rows.set(c.id, c.status);
    expect([...rows.values()]).toEqual(["known", "known"]);
  });

  it("takes the status off highlights of another color instead of recoloring them", async () => {
    api.highlightNotes.mockResolvedValueOnce([
      { id: "aaaa", note: "", status: "study" },
      { id: "bbbb", note: "", status: "study" },
    ] as unknown as { id: string; note: string }[]);
    const target = await open("==one=={green id=aaaa} `x` ==two=={green id=bbbb}");
    setDefaultColor("yellow");
    selectText(target, "one", "two");
    await press(target, "To learn");
    expect(host.source).toBe("==one=={green} `x` ==two=={green}");
  });

  it("never leaves a link's bracket highlighted when the selection ends at the link", async () => {
    const target = await open("red more [a b](http://y.co) pot");
    selectText(target, "red", "more ");
    await press(target, "Highlight");
    expect(host.source).toBe("==red more== [a b](http://y.co) pot");
  });

  it("keeps a link address with brackets whole", async () => {
    const target = await open("See [docs](http://w.org/Foo_(bar)) now");
    selectText(target, "See", "now");
    await press(target, "Highlight");
    expect(host.source).toContain("](http://w.org/Foo_(bar))");
  });
});

describe("a slow write and another highlight", () => {
  it("opens no other panel until it ends, so a note is not stored on the wrong highlight", async () => {
    let finish!: () => void;
    api.setHighlightNotes.mockImplementationOnce(() => new Promise<void>((r) => (finish = r)));
    const target = await open("==cup== and ==tea==");
    const marks = () => target.querySelectorAll<HTMLElement>("mark.hl");
    window.getSelection()?.removeAllRanges();
    marks()[0].click();
    flushSync();
    document.querySelector<HTMLElement>('[data-status-choice="study"]')!.click();
    await settle();
    marks()[1].click();
    flushSync();
    expect(document.querySelectorAll('input[maxlength="500"]')).toHaveLength(1);
    const box = document.querySelector<HTMLInputElement>('input[maxlength="500"]')!;
    box.value = "kept";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    document.body.click();
    flushSync();
    expect(document.querySelector<HTMLInputElement>('input[maxlength="500"]')?.value).toBe("kept");
    finish();
    await settle();
  });
});

describe("a note typed in a highlight's panel is never dropped", () => {
  const field = (target: HTMLElement) => toolbar(target)?.querySelector<HTMLInputElement>("input") ?? null;
  const type = (target: HTMLElement, text: string) => {
    field(target)!.value = text;
    field(target)!.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  /** A press on a highlight, as the browser sends it, with nothing selected. */
  const press = async (target: HTMLElement, at: number, init: MouseEventInit = {}) => {
    window.getSelection()!.removeAllRanges();
    mark(target, at).dispatchEvent(new MouseEvent("mouseup", { bubbles: true, ...init }));
    mark(target, at).dispatchEvent(new MouseEvent("click", { bubbles: true, ...init }));
    await settle();
    flushSync();
  };
  /** A drag over some words ends with mouseup and then a click. */
  const drag = async (target: HTMLElement, words: string) => {
    selectText(target, words);
    document.body.click();
    await settle();
    flushSync();
  };
  const button = (target: HTMLElement, text: string) => [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === text)!;
  const click = async (element: HTMLElement) => {
    element.click();
    await settle();
    flushSync();
  };
  const written = () => api.setHighlightNotes.mock.calls.flatMap(([, list]) => list).filter((n) => n.note);
  const noteFor = (body: string, highlight: string) => written().find((n) => body.includes(`==${highlight}=={id=${n.id}}`))?.note;

  it.each(["==cup== and tea", "==cup=={id=aaaaaaaa} and tea"])("when other text is dragged over, in %j, which then gets the buttons", async (source) => {
    const target = await open(source);
    await press(target, 0);
    type(target, "hot");
    await drag(target, "tea");
    expect(noteFor(host.source, "cup")).toBe("hot");
    await click(named(target, "Highlight"));
    expect(host.source).toContain("==tea==");
  });

  it("when the pen is on, which then paints the words", async () => {
    const target = await open("==cup== and tea");
    await press(target, 0);
    type(target, "hot");
    defaultColor.marker = true;
    await drag(target, "tea");
    expect(noteFor(host.source, "cup")).toBe("hot");
    expect(host.source).toContain("==tea==");
  });

  it("when the eraser is on, which then erases", async () => {
    const target = await open("==cup== and ==tea==");
    await press(target, 0);
    type(target, "hot");
    defaultColor.eraser = true;
    await drag(target, "tea");
    expect(noteFor(host.source, "cup")).toBe("hot");
    expect(host.source).toMatch(/ and tea$/);
  });

  it("when another highlight is clicked", async () => {
    const target = await open("==cup== and ==tea==");
    await press(target, 0);
    type(target, "hot");
    await press(target, 1);
    expect(noteFor(host.source, "cup")).toBe("hot");
    expect(field(target)!.value).toBe("");
  });

  it("when the same highlight is clicked again", async () => {
    const target = await open("==cup== and tea");
    await press(target, 0);
    type(target, "hot");
    await press(target, 0);
    expect(field(target)!.value).toBe("hot");
  });

  it("when another highlight is removed with Alt+click", async () => {
    const target = await open("==cup== and ==tea==");
    await press(target, 0);
    type(target, "hot");
    await press(target, 1, { altKey: true });
    expect(noteFor(host.source, "cup")).toBe("hot");
    expect(host.source).toMatch(/ and tea$/);
  });

  it("when the highlight is split into words", async () => {
    const target = await open("==green tea==");
    await press(target, 0);
    type(target, "hot");
    await click(named(target, "Split into words"));
    expect(noteFor(host.source, "green")).toBe("hot");
    expect(host.source).toContain("==tea==");
  });

  it("when it cannot be stored", async () => {
    api.setHighlightNotes.mockImplementation(async () => {
      throw { code: "storage", message: "disk full" };
    });
    const target = await open("==cup== and tea");
    await press(target, 0);
    type(target, "hot");
    await drag(target, "tea");
    expect(field(target)!.value).toBe("hot");
    expect(target.textContent).toContain("disk full");
  });

  it("when Undo takes another highlight off, and the panel follows its own", async () => {
    const target = await open("tea and ==cup==");
    selectText(target, "tea");
    await click(named(target, "Highlight"));
    await press(target, 1);
    type(target, "hot");
    await click(button(target, "Undo"));
    expect(host.source).toMatch(/^tea and ==cup==/);
    expect(field(target)!.value).toBe("hot");
    await click(document.body);
    expect(noteFor(host.source, "cup")).toBe("hot");
  });

  it("when Undo would take its highlight off: the note is stored and nothing is undone", async () => {
    const target = await open("cup of tea");
    selectText(target, "tea");
    await click(named(target, "Highlight"));
    await press(target, 0);
    type(target, "hot");
    await click(button(target, "Undo"));
    expect(noteFor(host.source, "tea")).toBe("hot");
  });

  it("when Unmark is pressed while a write runs", async () => {
    const target = await open("==cup== and tea");
    await press(target, 0);
    type(target, "hot");
    let finish = () => {};
    change.mockImplementation(() => new Promise<void>((resolve) => (finish = resolve)));
    await click(toolbar(target)!.querySelector<HTMLElement>('[role=radio][aria-label="Blue"]')!);
    await click(named(target, "Remove highlight"));
    expect(field(target)!.value).toBe("hot");
    finish();
  });

  it("says so when the note changes elsewhere and its highlight is gone", async () => {
    const target = await open("==cup== and tea");
    await press(target, 0);
    type(target, "hot");
    host.source = "cup and tea";
    flushSync();
    expect(field(target)).toBeNull();
    expect(target.textContent).toContain("was not kept");
  });

  it("is stored before a button elsewhere acts, so what it saves or closes has the note", async () => {
    const target = await open("==cup== and tea");
    const outside = document.body.appendChild(document.createElement("button"));
    const seen: string[] = [];
    outside.addEventListener("click", () => seen.push(host.source));
    await press(target, 0);
    type(target, "hot");
    await click(outside);
    expect(seen).toEqual([host.source]);
    expect(noteFor(seen[0], "cup")).toBe("hot");
  });

  it("is not skipped past: the click stays unmade when storing fails", async () => {
    change.mockImplementation(async () => {
      throw { code: "storage", message: "disk full" };
    });
    const target = await open("==cup== and tea");
    const outside = document.body.appendChild(document.createElement("button"));
    const acted = vi.fn();
    outside.addEventListener("click", acted);
    await press(target, 0);
    type(target, "hot");
    await click(outside);
    expect(acted).not.toHaveBeenCalled();
    expect(field(target)!.value).toBe("hot");
  });

  it("comes back on its own highlight when storing fails after the note changed elsewhere", async () => {
    let fail = () => {};
    change.mockImplementation(() => new Promise<void>((_, reject) => (fail = () => reject({ code: "storage", message: "disk full" }))));
    const target = await open("x ==cup== ==tea==");
    await press(target, 0);
    type(target, "hot");
    await click(document.body);
    host.source = "==zero== x ==cup== ==tea==";
    flushSync();
    fail();
    await settle();
    flushSync();
    expect(field(target)).toBeNull();
    expect(target.textContent).toContain("was not kept");
  });

  it("comes back over the buttons of a selection made while storing failed", async () => {
    let fail = () => {};
    change.mockImplementation(() => new Promise<void>((_, reject) => (fail = () => reject({ code: "storage", message: "disk full" }))));
    const target = await open("==cup== and tea");
    await press(target, 0);
    type(target, "hot");
    await click(document.body);
    selectText(target, "tea");
    fail();
    await settle();
    flushSync();
    expect(field(target)!.value).toBe("hot");
  });

  it("can be typed back after Undo took it off", async () => {
    const stored = [{ id: "aaaaaaaa", note: "" }];
    api.highlightNotes.mockImplementation(async () => stored);
    const target = await open("==cup=={id=aaaaaaaa} and tea");
    await press(target, 0);
    type(target, "hot");
    await click(button(target, "Save"));
    await press(target, 0);
    type(target, "hotter");
    await click(button(target, "Undo"));
    type(target, "hot");
    api.setHighlightNotes.mockClear();
    await click(document.body);
    expect(written()).toEqual([{ id: "aaaaaaaa", note: "hot" }]);
  });

  it("keeps the selection where it was when a video above draws itself again", async () => {
    const target = await open("https://youtu.be/dQw4w9WgXcQ\n\n==cup== and tea words");
    await press(target, 0);
    type(target, "hot");
    // What a player shows once loaded is not there after the note is drawn again.
    target.querySelector(".md-video")!.append("a long transcript of the video");
    await drag(target, "tea");
    await click(named(target, "Highlight"));
    expect(host.source).toContain("==tea==");
  });

  it("is not asked for on a note that is not saved yet", async () => {
    const target = await open("==cup== and tea", null);
    await press(target, 0);
    expect(field(target)!.readOnly).toBe(true);
    expect(toolbar(target)!.textContent).toContain("Save the note before");
  });
});
