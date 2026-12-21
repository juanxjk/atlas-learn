// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VideoNote } from "./api";
import { setLocale } from "./i18n.svelte";
import VideoPanel from "./VideoPanel.svelte";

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
    stored = video;
    return { captions_error: null as string | null };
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

  it("shows, and sends and loads nothing until a choice is made", async () => {
    const target = await open();
    expect(target.textContent).toContain("This note links to a YouTube video.");
    expect(target.querySelector("iframe")).toBeNull();
    press(target, /Add the video/);
    await settle();
    expect(target.textContent).toContain("Only YouTube sees this request");
    expect(document.activeElement!.textContent).toContain("Fetch title and captions");
    expect(api.attachVideo).not.toHaveBeenCalled();
    press(target, /Cancel/);
    await settle();
    expect(document.activeElement!.textContent).toContain("Add the video");
    expect(api.attachVideo).not.toHaveBeenCalled();
  });

  it("fetches with its button, shows the video with no player loaded and says it was added", async () => {
    const target = await open();
    press(target, /Add the video/);
    press(target, /Fetch title and captions/);
    await settle();
    expect(api.attachVideo).toHaveBeenCalledWith(4, `https://youtube.com/watch?v=${ID}`, true, "en");
    expect(target.textContent).toContain("A talk");
    expect(target.textContent).toContain("Video added.");
    expect(target.textContent).not.toContain("links to a YouTube video");
    expect(target.querySelector("iframe")).toBeNull();
    expect(document.activeElement).toBe(target.querySelector("section"));
  });

  it("can add without fetching, and lets one of several links be chosen", async () => {
    api.findVideoLinks.mockResolvedValueOnce([ID, OTHER]);
    const target = await open();
    press(target, /Add the video/);
    const radios = target.querySelectorAll<HTMLInputElement>('input[type="radio"]');
    expect(radios.length).toBe(2);
    radios[1].click();
    flushSync();
    press(target, /Add without fetching/);
    await settle();
    expect(api.attachVideo).toHaveBeenCalledWith(4, `https://youtube.com/watch?v=${OTHER}`, false, "en");
  });

  it("says why when nothing was added, and why there is no transcript when only the captions failed", async () => {
    api.attachVideo.mockRejectedValueOnce({ message: "x", code: "video_offline", params: {} });
    const target = await open();
    press(target, /Add the video/);
    press(target, /Fetch title and captions/);
    await settle();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("Could not reach YouTube");
    expect(target.textContent).toContain("links to a YouTube video");

    api.attachVideo.mockImplementationOnce(async () => {
      stored = { ...video, transcript: [] };
      return { captions_error: "video_no_captions" };
    });
    press(target, /Fetch title and captions/);
    await settle();
    expect(target.textContent).toContain("This video has no captions to fetch");
    expect(target.textContent).toContain("without a transcript");
  });

  it("is in the three languages", async () => {
    for (const [locale, words] of [
      ["pt-BR", "Adicionar o vídeo"],
      ["es", "Añadir el video"],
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
