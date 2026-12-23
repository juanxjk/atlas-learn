// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Import from "./Import.svelte";
import { MAX_IMPORT_BYTES } from "./importFile";

const api = {
  importContent: vi.fn(),
};
vi.mock("./context", () => ({ useApi: () => api }));

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
beforeEach(() => {
  api.importContent.mockReset();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

function show() {
  const target = document.body.appendChild(document.createElement("div"));
  const done = vi.fn();
  mounted.push(mount(Import, { target, props: { done } }));
  flushSync();
  const box = target.querySelectorAll<HTMLTextAreaElement>("article textarea")[1]!;
  const picker = target.querySelector<HTMLInputElement>("input[type=file]")!;
  const submit = [...target.querySelectorAll("button")].find((b) => b.textContent === "Import")!;
  const type = (text: string) => {
    box.value = text;
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  const choose = async (file: File) => {
    Object.defineProperty(picker, "files", { value: [file], configurable: true });
    picker.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    flushSync();
  };
  return { target, box, submit, type, choose, done };
}

describe("importing", () => {
  it("imports once for two presses, then clears the box", async () => {
    let answer = (_: unknown) => {};
    api.importContent.mockImplementation(() => new Promise((resolve) => (answer = resolve)));
    const { box, submit, type, done } = show();
    type("{}");
    submit.click();
    submit.click();
    flushSync();
    expect(api.importContent).toHaveBeenCalledTimes(1);
    expect(submit.disabled).toBe(true);
    answer({ added: 1, updated: 0, unchanged: 0, duplicates: 0 });
    await settle();
    flushSync();
    expect(box.value).toBe("");
    expect(done).toHaveBeenCalledTimes(1);
  });

  it("keeps the text when the import is refused", async () => {
    api.importContent.mockRejectedValue({ message: "no", details: [] });
    const { box, submit, type } = show();
    type("{}");
    submit.click();
    await settle();
    flushSync();
    expect(box.value).toBe("{}");
    expect(submit.disabled).toBe(false);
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
    expect(target.querySelectorAll("select")).toHaveLength(1);
    const names = [...target.querySelectorAll("[role=group]")].map((g) => g.getAttribute("aria-label"));
    expect(names).toEqual(["Category", "The material is", "Language of the content", "Difficulty"]);
  });

  it("presses one chip at a time and says so in the summary", () => {
    const { target } = show();
    const chip = (name: string) => [...target.querySelectorAll<HTMLButtonElement>(".chip")].find((b) => b.textContent === name)!;
    chip("Hard").click();
    flushSync();
    expect(chip("Hard").getAttribute("aria-pressed")).toBe("true");
    expect(chip("Any").getAttribute("aria-pressed")).toBe("false");
    expect(target.querySelector("summary")!.textContent).toContain("Hard");
  });
});
