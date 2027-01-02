// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import TagInput from "$lib/ui/TagInput.svelte";

let app: ReturnType<typeof mount> | undefined;
let target: HTMLElement;

afterEach(() => {
  if (app) unmount(app);
  document.body.innerHTML = "";
});

function open(tags: string[], readonly = false) {
  target = document.body.appendChild(document.createElement("div"));
  app = mount(TagInput, { target, props: { tags, readonly } });
  flushSync();
}
const group = () => target.querySelector<HTMLElement>("[role=group]")!;
const input = () => group().querySelector("input")!;
const chips = () => [...group().querySelectorAll(":scope > span")].map((c) => c.textContent!.trim());
const mark = () => group().querySelector(":scope > svg");
function type(text: string) {
  input().value = text;
  input().dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
}

describe("tag field", () => {
  it("goes to the input from its label, and removes nothing", () => {
    open(["a", "b"]);
    const label = target.querySelector("label")!;
    expect(label.control).toBe(input());
    label.click();
    flushSync();
    expect(chips()).toEqual(["a", "b"]);
  });

  it("goes to the input from its bare part, without adding what is typed", () => {
    open(["a"]);
    group().dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
    expect(document.activeElement).toBe(input());
    type("half");
    const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    group().dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
    expect(chips()).toEqual(["a"]);
    expect(input().value).toBe("half");
  });

  it("leaves a press on the input or a tag alone", () => {
    open(["a"]);
    for (const part of [input(), group().querySelector("span")!]) {
      const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
      part.dispatchEvent(press);
      expect(press.defaultPrevented).toBe(false);
    }
  });

  it("shows the return mark only while Enter would add something", () => {
    open(["a"]);
    expect(mark()).toBeNull();
    type("b");
    expect(mark()).not.toBeNull();
    type(" a ");
    expect(mark()).toBeNull();
  });

  it("removes the last tag with a press of Backspace, not with a held one", () => {
    open(["a", "b"]);
    const press = (repeat: boolean) => {
      input().dispatchEvent(
        new KeyboardEvent("keydown", { key: "Backspace", repeat, bubbles: true, cancelable: true }),
      );
      flushSync();
    };
    press(true);
    expect(chips()).toEqual(["a", "b"]);
    press(false);
    expect(chips()).toEqual(["a"]);
  });

  it("gives the focus back to the input after a removal", () => {
    open(["a", "b"]);
    group().querySelector<HTMLButtonElement>('button[aria-label="Remove tag a"]')!.click();
    flushSync();
    expect(chips()).toEqual(["b"]);
    expect(document.activeElement).toBe(input());
  });

  it("keeps the remove buttons in place, disabled, while read only", () => {
    open(["a"], true);
    expect(group().querySelector("button")!.disabled).toBe(true);
    expect(input().readOnly).toBe(true);
  });
});
