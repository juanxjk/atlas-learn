// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VideoNote } from "./api";
import { setLocale } from "./i18n.svelte";
import { forgetAllCaptions } from "./videoFetch.svelte";
import VideoPanel from "./VideoPanel.svelte";
import { forgetDismissed } from "./VideoOffer.svelte";

HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.hasAttribute("open")) return;
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

const ID = "dQw4w9WgXcQ";
const OTHER = "abcDEF_12-x";
let stored: VideoNote | null = null;
const video: VideoNote = { video_id: ID, title: "A talk", lang: "en", source: "fetched", transcript: [{ t: 3, text: "hi" }] };
const api = {
  videoOf: vi.fn(async (_id: number) => stored),
  findVideoLinks: vi.fn(async (_text: string) => [ID]),
  attachVideo: vi.fn(async (..._a: unknown[]) => {
    stored = { ...video, title: "", source: "pasted", transcript: [] };
  }),
  fetchVideo: vi.fn(async (..._a: unknown[]) => {
    stored = video;
  }),
  removeVideo: vi.fn(async (_id: number) => {
    stored = null;
  }),
};
vi.mock("./context", () => ({ useApi: () => api }));

const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve, 10));
  flushSync();
};
const mounted: ReturnType<typeof mount>[] = [];
async function open(text = `see youtu.be/${ID}`) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(VideoPanel, { target, props: { itemId: 4, text } }));
  await settle();
  await settle();
  return target;
}
const press = (root: ParentNode, name: RegExp) => {
  [...root.querySelectorAll("button")].find((b) => name.test(b.textContent ?? ""))!.click();
  flushSync();
};

beforeEach(() => {
  setLocale("en");
  stored = null;
  forgetAllCaptions();
  forgetDismissed();
  for (const call of Object.values(api)) call.mockClear();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("the offer to add a video", () => {
  it("does not look through a text that cannot hold a link, or a note that has a video", async () => {
    expect((await open("no link here")).textContent!.trim()).toBe("");
    stored = video;
    const target = await open();
    expect(target.textContent).not.toContain("links to a YouTube video");
    expect(api.findVideoLinks).not.toHaveBeenCalled();
  });

  it("shows what adding sends, and sends and loads nothing until the button is pressed", async () => {
    const target = await open();
    expect(target.textContent).toContain("This note links to a YouTube video.");
    expect(target.textContent).toContain("Adding the video asks YouTube for its captions. YouTube sees your network address and which video; nothing else is sent.");
    expect(target.querySelector("iframe")).toBeNull();
    expect(api.attachVideo).not.toHaveBeenCalled();
    expect(api.fetchVideo).not.toHaveBeenCalled();
  });

  it("can be dismissed, and stays dismissed for the note", async () => {
    const target = await open();
    target.querySelector<HTMLButtonElement>('button[aria-label="Dismiss"]')!.click();
    flushSync();
    expect(target.textContent!.trim()).toBe("");
    expect((await open()).textContent!.trim()).toBe("");
    expect(api.attachVideo).not.toHaveBeenCalled();
  });

  it("adds with one click: the video and its player at once, then the captions", async () => {
    let finish = () => {};
    api.fetchVideo.mockImplementationOnce(() => new Promise<void>((resolve) => (finish = () => ((stored = video), resolve()))));
    const target = await open();
    press(target, /Add video/);
    await settle();
    expect(api.attachVideo).toHaveBeenCalledWith(4, `https://youtube.com/watch?v=${ID}`);
    expect(api.fetchVideo).toHaveBeenCalledWith(4, "en");
    expect(target.textContent).toContain("Load player");
    expect(target.textContent).toContain("Getting the captions…");
    expect(target.querySelector("[role=alert]")).toBeNull();
    expect(target.querySelector("iframe")).toBeNull();
    expect(document.activeElement).toBe(target.querySelector("section"));
    finish();
    await settle();
    expect(target.textContent).toContain("A talk");
    expect(target.textContent).toContain("Transcript ready.");
    expect(target.textContent).not.toContain("Getting the captions");
  });

  it("lets one of several links be chosen", async () => {
    api.findVideoLinks.mockResolvedValueOnce([ID, OTHER]);
    const target = await open();
    const radios = target.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    expect(radios.length).toBe(2);
    radios[1].click();
    flushSync();
    press(target, /Add video/);
    await settle();
    expect(api.attachVideo).toHaveBeenCalledWith(4, `https://youtube.com/watch?v=${OTHER}`);
  });

  it("keeps the video, with Try again, when the captions fail", async () => {
    api.fetchVideo.mockRejectedValueOnce({ message: "x", code: "video_no_captions", params: {} });
    const target = await open();
    press(target, /Add video/);
    await settle();
    await settle();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("Couldn't get captions");
    expect(target.textContent).toContain("Load player");
    press(target, /Try again/);
    await settle();
    expect(target.textContent).toContain("Transcript ready.");
  });

  it("says why when the video could not be added", async () => {
    api.attachVideo.mockRejectedValueOnce({ message: "this note already has a video", code: "rejected" });
    const target = await open();
    press(target, /Add video/);
    await settle();
    expect(target.querySelector("[role=alert]")!.textContent).toBe("This note already has a video.");
    expect(api.fetchVideo).not.toHaveBeenCalled();
  });

  it("is in the three languages", async () => {
    for (const [locale, words] of [
      ["pt-BR", "Adicionar vídeo"],
      ["es", "Añadir video"],
    ] as const) {
      setLocale(locale);
      expect((await open()).textContent).toContain(words);
    }
  });
});

describe("removing a video", () => {
  it("asks first, keeps it on cancel, and offers the link again after removing", async () => {
    stored = video;
    const target = await open();
    press(target, /Remove video/);
    const dialog = () => document.querySelector("dialog[open]")!;
    expect(dialog().textContent).toContain("The note's text is not changed");
    press(dialog(), /Cancel/);
    expect(api.removeVideo).not.toHaveBeenCalled();
    press(target, /Remove video/);
    press(dialog(), /Remove video/);
    await settle();
    await settle();
    expect(api.removeVideo).toHaveBeenCalledWith(4);
    expect(target.textContent).not.toContain("A talk");
    expect(target.textContent).toContain("links to a YouTube video");
  });
});
