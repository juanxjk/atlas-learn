// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "./i18n.svelte";

const addVideoNote = vi.fn(async (..._a: unknown[]) => ({ id: 5, captions_error: null as string | null }));
vi.mock("./context", () => ({ useApi: () => ({ addVideoNote }) }));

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
});
