// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "./i18n.svelte";

const addVideoNote = vi.fn(async (..._a: unknown[]) => ({ id: 5, captions_error: null as string | null }));
const cancelVideoAdd = vi.fn(async () => {});
vi.mock("./context", () => ({ useApi: () => ({ addVideoNote, cancelVideoAdd }) }));

import AddVideoDialog from "./AddVideoDialog.svelte";

HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.hasAttribute("open")) return;
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 10));
const mounted: ReturnType<typeof mount>[] = [];
function open() {
  const close = vi.fn();
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(AddVideoDialog, { target, props: { topic: 3, close } }));
  flushSync();
  return { target, close };
}
const type = (target: HTMLElement, value: string) => {
  const input = target.querySelector("input")!;
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
};
const button = (target: HTMLElement, name: RegExp) => [...target.querySelectorAll("button")].find((b) => name.test(b.textContent ?? ""))!;

beforeEach(() => {
  setLocale("en");
  addVideoNote.mockClear();
  cancelVideoAdd.mockClear();
  addVideoNote.mockResolvedValue({ id: 5, captions_error: null });
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("add a video note", () => {
  it("states what is sent before anything is, and sends nothing on open or cancel", () => {
    const { target, close } = open();
    expect(target.textContent).toContain("Only YouTube sees this request: your network address and which video you asked for");
    expect(target.textContent).toContain("No account, cookie or notes are sent");
    expect(target.textContent).toContain("Enter in the link field");
    expect(target.textContent).not.toContain("personal data");
    expect(addVideoNote).not.toHaveBeenCalled();
    button(target, /Cancel/).click();
    expect(addVideoNote).not.toHaveBeenCalled();
    expect(close).toHaveBeenCalledWith(null);
  });

  it("fetches only when its button is pressed, with the interface's own words for the title", async () => {
    const { target, close } = open();
    expect(button(target, /Fetch title/).disabled).toBe(true);
    type(target, "youtube.com/watch?v=dQw4w9WgXcQ");
    expect(addVideoNote).not.toHaveBeenCalled();
    button(target, /Fetch title/).click();
    await settle();
    expect(addVideoNote).toHaveBeenCalledWith(3, "youtube.com/watch?v=dQw4w9WgXcQ", true, "en", "Video note");
    expect(close).toHaveBeenCalledWith({ id: 5, captions_error: null });
  });

  it("fetches when Enter submits the link field, as its text says, in three languages", async () => {
    for (const [locale, words] of [
      ["en", ["Enter", "network address"]],
      ["pt-BR", ["Enter", "endereço de rede"]],
      ["es", ["Enter", "dirección de red"]],
    ] as const) {
      setLocale(locale);
      const { target } = open();
      for (const word of words) expect(target.textContent, locale).toContain(word);
    }
    setLocale("en");
    addVideoNote.mockClear();
    const { target } = open();
    type(target, "youtu.be/dQw4w9WgXcQ");
    target.querySelector("form")!.requestSubmit();
    await settle();
    expect(addVideoNote.mock.calls[0][2]).toBe(true);
  });

  it("adds without fetching, saying so to the backend", async () => {
    const { target, close } = open();
    type(target, "https://youtu.be/dQw4w9WgXcQ");
    button(target, /Add without/).click();
    await settle();
    expect(addVideoNote.mock.calls[0][2]).toBe(false);
    expect(close).toHaveBeenCalledWith({ id: 5, captions_error: null });
  });

  it("keeps the dialog on a failed fetch, shows the error in the language and offers the other way", async () => {
    setLocale("pt-BR");
    addVideoNote.mockRejectedValue({ message: "x", code: "video_offline", params: {} });
    const { target, close } = open();
    type(target, "youtu.be/dQw4w9WgXcQ");
    button(target, /Baixar título/).click();
    await settle();
    expect(close).not.toHaveBeenCalled();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("YouTube");
    expect(target.querySelector("[role=alert]")!.textContent).not.toBe("x");
    expect(target.textContent).toContain("Nada foi adicionado");
    expect(button(target, /Adicionar sem baixar/).disabled).toBe(false);
  });

  const LINK = "youtu.be/dQw4w9WgXcQ";

  it("does not say nothing was added, or move the main button, for a link that is wrong", async () => {
    addVideoNote.mockRejectedValue({ message: "x", code: "video_link_not_a_video", params: {} });
    const { target } = open();
    type(target, "youtube.com/about");
    button(target, /Fetch title/).click();
    await settle();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("Copy the address from the video's page");
    expect(target.textContent).not.toContain("Nothing was added");
    expect(button(target, /Add without/).classList.contains("btn-primary")).toBe(false);
  });

  it("goes back to the link after a failed fetch and makes the other way the main button", async () => {
    addVideoNote.mockRejectedValue({ message: "x", code: "video_offline", params: {} });
    const { target } = open();
    type(target, LINK);
    button(target, /Fetch title/).focus();
    button(target, /Fetch title/).click();
    await settle();
    const input = target.querySelector("input")!;
    expect(document.activeElement).toBe(input);
    expect(input.selectionEnd! - input.selectionStart!).toBe(LINK.length);
    expect(button(target, /Add without/).classList.contains("btn-primary")).toBe(true);
    expect(button(target, /Fetch title/).classList.contains("btn-primary")).toBe(false);
  });

  it("can be closed while fetching, which cancels it and ignores the late answer", async () => {
    let finish = (_: unknown) => {};
    addVideoNote.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve as (v: unknown) => void)) as never);
    const { target, close } = open();
    type(target, LINK);
    button(target, /Fetch title/).click();
    flushSync();
    const escape = new Event("cancel", { cancelable: true });
    target.querySelector("dialog")!.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(false);
    expect(button(target, /Cancel/).disabled).toBe(false);
    button(target, /Cancel/).click();
    expect(cancelVideoAdd).toHaveBeenCalledOnce();
    expect(close.mock.calls).toEqual([[null]]);
    finish(null);
    await settle();
    expect(close).toHaveBeenCalledOnce();
  });

  it("still shows a note that was written before the cancel arrived", async () => {
    let finish = (_: unknown) => {};
    addVideoNote.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve as (v: unknown) => void)) as never);
    const { target, close } = open();
    type(target, LINK);
    button(target, /Fetch title/).click();
    flushSync();
    button(target, /Cancel/).click();
    finish({ id: 8, captions_error: null });
    await settle();
    expect(close).toHaveBeenLastCalledWith({ id: 8, captions_error: null });
  });
});
