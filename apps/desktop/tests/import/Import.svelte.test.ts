// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Import from "$lib/import/Import.svelte";
import { MAX_IMPORT_BYTES } from "$lib/import/importFile";
import { discard, leave, unsaved } from "$lib/unsaved.svelte";
import type { ImportCheck as Check } from "$lib/api";

const api = {
  importCheck: vi.fn(),
  importContent: vi.fn(),
};
vi.mock("$lib/context", () => ({ useApi: () => api }));

const CHECK: Check = {
  levels: [{ name: "Math", new: false }],
  topic_id: 1,
  similar: [],
  kinds: [{ kind: "card", count: 2 }],
  added: 2,
  replaced: 0,
  unchanged: 0,
  duplicates: 0,
  replacements: [],
  edited: 0,
  lost: { notes: 0, statuses: 0, cards: 0 },
  solved_lost: 0,
  own_code_notes: 0,
  clashes: [],
  clash_count: 0,
  code_items: 0,
  fix: null,
  seal: "s1",
};
const REPORT = { added: 2, updated: 0, unchanged: 0, duplicates: 0, topic_id: 9 };

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
beforeEach(() => {
  api.importCheck.mockReset().mockResolvedValue(CHECK);
  api.importContent.mockReset().mockResolvedValue(REPORT);
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

function show(props: Record<string, unknown> = {}) {
  const target = document.body.appendChild(document.createElement("div"));
  const done = vi.fn();
  const openTopic = vi.fn();
  mounted.push(mount(Import, { target, props: { done, openTopic, ...props } }));
  flushSync();
  const box = target.querySelectorAll<HTMLTextAreaElement>("article textarea")[1]!;
  const picker = target.querySelector<HTMLInputElement>("input[type=file]")!;
  const button = (name: string | RegExp) =>
    [...target.querySelectorAll("button")].find((b) =>
      typeof name === "string" ? b.textContent!.trim() === name : name.test(b.textContent!.trim()),
    )!;
  const type = (text: string) => {
    box.value = text;
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  const press = async (name: string | RegExp) => {
    button(name).click();
    await settle();
    flushSync();
  };
  const choose = async (file: File) => {
    Object.defineProperty(picker, "files", { value: [file], configurable: true });
    picker.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    flushSync();
  };
  const panel = () => target.querySelector<HTMLElement>("section");
  return { target, box, button, type, press, choose, done, openTopic, panel };
}
const checked = async (check: Partial<Check> = {}, props: Record<string, unknown> = {}) => {
  api.importCheck.mockResolvedValue({ ...CHECK, ...check });
  const screen = show(props);
  screen.type("{}");
  await screen.press("Check");
  return screen;
};

describe("importing", () => {
  it("saves nothing until the check is confirmed, then sends the checked text and seal", async () => {
    const { box, press, done, panel, button } = await checked();
    expect(api.importContent).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(panel()!.querySelector("h4"));
    expect(button("Import 2 items").disabled).toBe(false);
    await press("Import 2 items");
    expect(api.importContent).toHaveBeenCalledWith("{}", false, false, "s1");
    expect(box.value).toBe("");
    expect(done).toHaveBeenCalledTimes(1);
    expect(panel()!.textContent).toContain("Added 2");
    expect(document.activeElement).toBe(panel()!.querySelector("h4"));
  });

  it("goes back to an empty box for another import", async () => {
    const { box, press, panel } = await checked();
    await press("Import 2 items");
    await press("Import something else");
    expect(panel()).toBeNull();
    expect(box.value).toBe("");
    expect(document.activeElement).toBe(box);
  });

  it("ignores a late refusal of a check after an edit", async () => {
    let refuse = (_: unknown) => {};
    api.importCheck.mockImplementation(() => new Promise((_, reject) => (refuse = reject)));
    const { type, button, target } = show();
    type("a");
    button("Check").click();
    type("b");
    refuse({ message: "old", details: [] });
    await settle();
    flushSync();
    expect(target.querySelector("[role=alert]")).toBeNull();
  });

  it("opens the topic that was imported into", async () => {
    const { press, openTopic } = await checked();
    await press("Import 2 items");
    await press("Open topic");
    expect(openTopic).toHaveBeenCalledWith(9);
  });

  it("asks to create topics only when the check said one is new", async () => {
    const { target, press } = await checked({
      levels: [
        { name: "Math", new: false },
        { name: "Limits", new: true },
      ],
      topic_id: null,
      similar: [["Math", "Limit"]],
    });
    expect(target.textContent).toContain("new");
    expect(target.textContent).toContain("Math › Limit");
    await press("Import 2 items");
    expect(api.importContent).toHaveBeenCalledWith("{}", true, false, "s1");
  });

  it("imports once for two presses", async () => {
    let answer = (_: unknown) => {};
    api.importContent.mockImplementation(() => new Promise((resolve) => (answer = resolve)));
    const { button } = await checked();
    button("Import 2 items").click();
    button("Import 2 items").click();
    flushSync();
    expect(api.importContent).toHaveBeenCalledTimes(1);
    expect(button("Import 2 items").disabled).toBe(true);
    answer(REPORT);
    await settle();
  });

  it("keeps Import off until replacing is ticked, and says what is lost", async () => {
    const { target, button, press } = await checked({
      added: 0,
      replaced: 25,
      replacements: [{ kind: "note", old: "Old", new: "New", edited: true }],
      edited: 1,
      lost: { notes: 2, statuses: 1, cards: 0 },
      solved_lost: 1,
      own_code_notes: 1,
    });
    expect(button("Import 25 items").getAttribute("aria-disabled")).toBe("true");
    await press("Import 25 items");
    expect(api.importContent).not.toHaveBeenCalled();
    const why = target.querySelector(`#${button("Import 25 items").getAttribute("aria-describedby")}`)!;
    expect(why.textContent).toContain("Tick the box");
    for (const text of [
      "Old",
      "New",
      "edited by you",
      "and 24 more",
      "2 highlight notes will be deleted",
      "learning status of 1 highlight",
      "1 challenge loses",
      "cannot be undone",
    ]) {
      expect(target.textContent).toContain(text);
    }
    target.querySelector<HTMLInputElement>("input[type=checkbox]")!.click();
    flushSync();
    await press("Import 25 items");
    expect(api.importContent).toHaveBeenCalledWith("{}", false, true, "s1");
  });

  it("blocks Import on a key of another type", async () => {
    const { target, button } = await checked({ clashes: [{ key: "k", from: "card", to: "note" }] });
    expect(button("Import 2 items").getAttribute("aria-disabled")).toBe("true");
    expect(target.textContent).toContain("\u2068k\u2069: now a card, sent as a note");
  });

  it("offers no Import when nothing would change, and states repeats and code", async () => {
    const nothing = await checked({ added: 0, unchanged: 2 });
    expect(nothing.target.textContent).toContain("Nothing new to import.");
    expect(nothing.button(/^Import \d/)).toBeUndefined();
    const loud = await checked({ duplicates: 2, code_items: 1 });
    expect(loud.target.textContent).toContain("2 added items repeat existing content.");
    expect(loud.target.textContent).toContain("code that comes from outside");
  });

  it("says when the reply goes elsewhere than the topic chosen in step 1", async () => {
    const topics = [
      {
        id: 7,
        name: "Art",
        notes: 0,
        cards: 0,
        questions: 0,
        challenges: 0,
        drawings: 0,
        code: 0,
        due: 0,
        children: [],
      },
    ];
    const { target } = await checked({}, { topic: 7, topics });
    expect(target.textContent).toContain("You chose \u2068Art\u2069 in step 1.");
  });

  it("writes out invisible and turning characters in names", async () => {
    const { target } = await checked({ levels: [{ name: "Math\u200B<img src=x>\u202E", new: true }] });
    expect(target.textContent).toContain("Math⟨U+200B⟩<img src=x>⟨U+202E⟩");
    expect(target.querySelector("img")).toBeNull();
  });

  it("drops the panel on an edit and ignores a late answer", async () => {
    const { type, panel } = await checked();
    type("{ }");
    expect(panel()).toBeNull();
    let answer = (_: unknown) => {};
    api.importCheck.mockImplementation(() => new Promise((resolve) => (answer = resolve)));
    const screen = show();
    screen.type("a");
    screen.button("Check").click();
    screen.type("b");
    answer(CHECK);
    await settle();
    flushSync();
    expect(screen.panel()).toBeNull();
  });

  it("goes back to the text with Back", async () => {
    const { box, press, panel } = await checked();
    await press("Back");
    expect(panel()).toBeNull();
    expect(box.value).toBe("{}");
    expect(document.activeElement).toBe(box);
  });

  it("checks again, unticked, when the data changed", async () => {
    const { target, press, box } = await checked({ added: 0, replaced: 1 });
    target.querySelector<HTMLInputElement>("input[type=checkbox]")!.click();
    flushSync();
    api.importContent.mockRejectedValue({ message: "raw", code: "changed_since_check", details: [] });
    await press("Import 1 item");
    expect(api.importCheck).toHaveBeenCalledTimes(2);
    expect(target.querySelector("[role=alert]")!.textContent).toContain("changed since the check");
    expect(target.querySelector<HTMLInputElement>("input[type=checkbox]")!.checked).toBe(false);
    expect(box.value).toBe("{}");
  });

  it("says how many keys of another type are not listed, and offers no empty import", async () => {
    const { target, button } = await checked({
      added: 0,
      clashes: [{ key: "k", from: "card", to: "note" }],
      clash_count: 30,
    });
    expect(target.textContent).toContain("and 29 more");
    expect(button(/^Import \d/)).toBeUndefined();
  });

  it("writes out invisible characters in the lines of a refusal", async () => {
    api.importCheck.mockRejectedValue({ message: "no", details: ["unknown field `a\u202Eb`"] });
    const { type, press, target } = show();
    type("{}");
    await press("Check");
    expect(target.textContent).toContain("unknown field `a⟨U+202E⟩b`");
  });

  it("still says nothing was imported when the text was edited before the refusal", async () => {
    for (const code of ["changed_since_check", "other"]) {
      const screen = await checked();
      let refuse = (_: unknown) => {};
      api.importContent.mockImplementation(() => new Promise((_, reject) => (refuse = reject)));
      screen.button("Import 2 items").click();
      screen.type("new");
      refuse({ message: "raw", code, details: [] });
      await settle();
      flushSync();
      expect(screen.target.querySelector("[role=alert]")!.textContent).toContain("Nothing was imported.");
      expect(screen.box.value).toBe("new");
    }
  });

  it("leaves another screen's question alone when it was left mid-import", async () => {
    const screen = await checked();
    let answer = (_: unknown) => {};
    api.importContent.mockImplementation(() => new Promise((resolve) => (answer = resolve)));
    screen.button("Import 2 items").click();
    unmount(mounted.pop()!);
    const other = () => {};
    unsaved.pending = other;
    answer(REPORT);
    await settle();
    expect(unsaved.pending).not.toBeNull();
    expect(screen.done).toHaveBeenCalled();
    unsaved.pending = null;
  });

  it("shows a refusal with its lines and keeps the text", async () => {
    api.importCheck.mockRejectedValue({ message: "no", details: ["items[0]: bad"] });
    const { box, type, press, panel, target } = show();
    type("{}");
    await press("Check");
    expect(panel()).toBeNull();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("items[0]: bad");
    await press("Edit the text");
    expect(document.activeElement).toBe(box);
    expect(box.value).toBe("{}");
  });

  it("copies the fix request that came with a refusal, or shows it", async () => {
    const writeText = vi.fn(async (_: string) => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    api.importCheck.mockRejectedValue({ message: "no", details: [], fix: "please fix" });
    const { type, press, target } = show();
    type("{}");
    await press("Check");
    await press("Copy a fix request for your AI");
    expect(writeText).toHaveBeenCalledWith("please fix");
    writeText.mockRejectedValue(new Error("refused"));
    await press("Copied");
    expect(target.querySelector("pre")!.textContent).toBe("please fix");
  });

  it("keeps the fix request of a refusal that has a translated code", async () => {
    api.importCheck.mockRejectedValue({
      message: "raw",
      code: "not_json",
      params: { line: "1", column: "2" },
      details: [],
      fix: "please fix",
    });
    const { type, press, button } = show();
    type("{");
    await press("Check");
    expect(button("Copy a fix request for your AI")).toBeDefined();
  });

  it("offers no fix request without one, and the panel offers it for a type clash", async () => {
    api.importCheck.mockRejectedValue({ message: "no", details: [], fix: null });
    const refused = show();
    refused.type("{}");
    await refused.press("Check");
    expect(refused.button(/fix request/)).toBeUndefined();
    const clash = await checked({ clashes: [{ key: "k", from: "card", to: "note" }], fix: "other keys" });
    expect(clash.button("Copy a fix request for your AI")).toBeDefined();
  });

  it("checks on Cmd or Ctrl+Enter, never imports, and ignores held or composing keys", async () => {
    const { box, type, panel } = show();
    const enter = (init: KeyboardEventInit) => {
      box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true, ...init }));
      flushSync();
    };
    enter({ metaKey: true });
    type("{}");
    enter({});
    enter({ metaKey: true, repeat: true });
    enter({ ctrlKey: true, isComposing: true });
    expect(api.importCheck).not.toHaveBeenCalled();
    enter({ ctrlKey: true });
    await settle();
    flushSync();
    expect(panel()).not.toBeNull();
    enter({ metaKey: true });
    expect(api.importCheck).toHaveBeenCalledTimes(1);
    expect(api.importContent).not.toHaveBeenCalled();
  });
});

describe("choosing a file", () => {
  it("reads a file at the size limit and accepts a byte order mark", async () => {
    const { box, choose } = show();
    await choose(new File(["\uFEFF{}"], "a.json"));
    expect(box.value).toBe("{}");
    await choose(new File(["a".repeat(MAX_IMPORT_BYTES)], "b.json"));
    expect(box.value.length).toBe(MAX_IMPORT_BYTES);
  });

  it.each([
    ["one byte over the limit", new File(["a".repeat(MAX_IMPORT_BYTES + 1)], "a.json"), "too large"],
    ["invalid UTF-8", new File([new Uint8Array([0x7b, 0xff, 0x7d])], "a.json"), "not plain UTF-8"],
    ["UTF-16", new File([new Uint8Array([0xff, 0xfe, 0x7b, 0x00])], "a.json"), "not plain UTF-8"],
  ])("refuses %s and keeps the text", async (_, file, message) => {
    const { target, box, type, choose } = show();
    type("kept");
    await choose(file);
    expect(box.value).toBe("kept");
    expect(target.querySelector("[role=alert]")!.textContent).toContain(message);
  });

  it("says so when the file cannot be read", async () => {
    const { target, choose } = show();
    const file = new File(["{}"], "a.json");
    file.arrayBuffer = () => Promise.reject(new Error("gone"));
    await choose(file);
    expect(target.querySelector("[role=alert]")!.textContent).toContain("could not be read");
  });

  it("takes the later of two chosen files, whichever is read first", async () => {
    const { box, choose } = show();
    let finish = (_: ArrayBuffer) => {};
    const slow = new File(["{}"], "a.json");
    slow.arrayBuffer = () => new Promise((resolve) => (finish = resolve));
    await choose(slow);
    await choose(new File(["second"], "b.json"));
    finish(new TextEncoder().encode("first").buffer);
    await settle();
    flushSync();
    expect(box.value).toBe("second");
  });

  it("does not let a slow file replace what was typed meanwhile", async () => {
    const { box, type, choose } = show();
    let finish = (_: ArrayBuffer) => {};
    const slow = new File(["{}"], "a.json");
    slow.arrayBuffer = () => new Promise((resolve) => (finish = resolve));
    await choose(slow);
    type("newer");
    finish(new TextEncoder().encode("older").buffer);
    await settle();
    flushSync();
    expect(box.value).toBe("newer");
  });
});

describe("asking your AI", () => {
  it("comes first, with the options collapsed and no select but the topic", () => {
    const { target } = show();
    const headings = [...target.querySelectorAll("h3")].map((h) => h.textContent);
    expect(headings).toEqual(["1. Ask your AI", "2. Bring back the reply"]);
    const details = target.querySelector("details")!;
    expect(details.open).toBe(false);
    expect(details.querySelector("summary")!.textContent).toContain("Same as my material");
    expect(target.querySelectorAll("select")).toHaveLength(0);
    const names = [...target.querySelectorAll("[role=group]")].map((g) => g.getAttribute("aria-label"));
    expect(names).toEqual(["Category", "The material is", "Language of the content", "Difficulty"]);
  });

  it("presses one chip at a time and says so in the summary", () => {
    const { target } = show();
    const chip = (name: string) =>
      [...target.querySelectorAll<HTMLButtonElement>(".chip")].find((b) => b.textContent === name)!;
    chip("Hard").click();
    flushSync();
    expect(chip("Hard").getAttribute("aria-pressed")).toBe("true");
    expect(chip("Any").getAttribute("aria-pressed")).toBe("false");
    expect(target.querySelector("summary")!.textContent).toContain("Hard");
  });
});

describe("opened for one category", () => {
  const KEY = "atlas-learn.import-prompt";

  it("chooses it without changing the remembered category, until the user picks one", () => {
    localStorage.setItem(KEY, JSON.stringify({ scope: "cards" }));
    const { target, button } = show({ scope: "challenges" });
    expect([...target.querySelectorAll('button[aria-pressed="true"]')].map((b) => b.textContent!.trim())).toContain(
      "Coding challenges",
    );
    expect(JSON.parse(localStorage.getItem(KEY)!).scope).toBe("cards");
    button("Notes").click();
    flushSync();
    expect(JSON.parse(localStorage.getItem(KEY)!).scope).toBe("notes");
    localStorage.removeItem(KEY);
  });
});

describe("while an import runs", () => {
  const running = async () => {
    let answer = (_: unknown) => {};
    let refuse = (_: unknown) => {};
    api.importContent.mockImplementation(
      () =>
        new Promise((resolve, reject) => {
          answer = resolve;
          refuse = reject;
        }),
    );
    const screen = await checked();
    screen.button("Import 2 items").click();
    flushSync();
    const finish = async (done: () => void) => {
      done();
      await settle();
      flushSync();
    };
    return {
      ...screen,
      succeed: () => finish(() => answer(REPORT)),
      fail: (code = "other") => finish(() => refuse({ message: "raw", code, details: [] })),
    };
  };

  it("says so, until it succeeds or is refused", async () => {
    for (const end of ["succeed", "fail"] as const) {
      const screen = await running();
      expect(unsaved.importing).toBe(true);
      await screen[end]();
      expect(unsaved.importing).toBe(false);
    }
  });

  it("does not say so while only checking", async () => {
    api.importCheck.mockImplementation(() => new Promise(() => {}));
    const { type, button } = show();
    type("{}");
    button("Check").click();
    flushSync();
    expect(unsaved.importing).toBe(false);
  });

  it("stops saying so when the screen is left, and a late answer leaves the next screen's flag", async () => {
    const screen = await running();
    unmount(mounted.pop()!);
    expect(unsaved.importing).toBe(false);
    unsaved.importing = true;
    await screen.succeed();
    expect(unsaved.importing).toBe(true);
    unsaved.importing = false;
  });

  it("leaves the next screen's flag alone when a late refusal arrives", async () => {
    const screen = await running();
    unmount(mounted.pop()!);
    unsaved.importing = true;
    await screen.fail();
    expect(unsaved.importing).toBe(true);
    unsaved.importing = false;
  });

  it("asks about leaving with an emptied box, until the import ends", async () => {
    for (const end of ["succeed", "fail"] as const) {
      const screen = await running();
      screen.type("");
      const away = vi.fn();
      leave(away);
      expect(away).not.toHaveBeenCalled();
      expect(unsaved.pending).not.toBeNull();
      await screen[end]();
      expect(unsaved.pending).toBeNull();
    }
  });

  it("keeps text typed meanwhile when it succeeds", async () => {
    const screen = await running();
    screen.type("newer");
    await screen.succeed();
    expect(screen.box.value).toBe("newer");
  });

  it("drops a question about leaving once nothing is left to lose", async () => {
    const screen = await running();
    const away = vi.fn();
    leave(away);
    await screen.succeed();
    expect(unsaved.pending).toBeNull();
    expect(away).not.toHaveBeenCalled();
  });

  it("shows a refusal and keeps the text", async () => {
    const screen = await running();
    await screen.fail();
    expect(screen.target.querySelector("[role=alert]")!.textContent).toContain("raw");
    expect(screen.box.value).toBe("{}");
  });

  it("says nothing was imported when the check after a change fails too", async () => {
    const screen = await running();
    api.importCheck.mockRejectedValue({ message: "broken", details: [] });
    await screen.fail("changed_since_check");
    expect(screen.target.textContent).toContain("Nothing was imported.");
    expect(screen.target.textContent).toContain("broken");
  });
});

describe("leaving with pasted text", () => {
  it("asks, except for an action that stays, and stops asking once imported", async () => {
    const { type, press } = await checked();
    const away = vi.fn();
    const stay = vi.fn();
    expect(unsaved.pasted).toBe(true);
    leave(stay, true);
    expect(stay).toHaveBeenCalled();
    leave(away);
    expect(away).not.toHaveBeenCalled();
    discard();
    expect(away).toHaveBeenCalled();
    // The screen is still there with its text, so it asks again.
    flushSync();
    expect(unsaved.pasted).toBe(true);
    await press("Import 2 items");
    expect(unsaved.pasted).toBe(false);
    type("x");
    expect(unsaved.pasted).toBe(true);
    unmount(mounted.pop()!);
    expect(unsaved.pasted).toBe(false);
  });
});
