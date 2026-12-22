// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "./i18n.svelte";
import VideoBlock from "./VideoBlock.svelte";
import { forgetPreviews, setPreviews } from "./videoPreviews.svelte";

const ID = "dQw4w9WgXcQ";
const transcript = { video_id: ID, title: "A talk", lang: "en", source: "fetched", transcript: [{ t: 3, text: "hello there" }] };
const mounted: ReturnType<typeof mount>[] = [];

function open(props: { itemId?: number; api?: object } = {}) {
  const target = document.body.appendChild(document.createElement("div"));
  mounted.push(mount(VideoBlock, { target, props: { videoId: ID, ...props } as never }));
  flushSync();
  return target;
}
const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve, 5));
  flushSync();
};
const button = (target: HTMLElement, name: string) => [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === name);

beforeEach(() => {
  setLocale("en");
  forgetPreviews();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("a video block in a note", () => {
  it("is the player and nothing else where the note is not saved", () => {
    const target = open();
    expect(button(target, "Load player")).toBeDefined();
    expect(button(target, "Transcript")).toBeUndefined();
  });

  it("asks for no transcript until the Transcript button is pressed, then keeps it", async () => {
    const videoTranscript = vi.fn(async () => transcript);
    const target = open({ itemId: 9, api: { videoTranscript } });
    expect(videoTranscript).not.toHaveBeenCalled();
    expect(target.querySelector(".video-drawer.open")).toBeNull();
    button(target, "Transcript")!.click();
    await settle();
    expect(videoTranscript).toHaveBeenCalledTimes(1);
    expect(videoTranscript).toHaveBeenCalledWith(9, ID, "en");
    expect(target.textContent).toContain("hello there");
    // Closed and opened again: nothing is asked again.
    button(target, "Transcript")!.click();
    flushSync();
    expect(target.querySelector(".video-drawer.open")).toBeNull();
    button(target, "Transcript")!.click();
    await settle();
    expect(videoTranscript).toHaveBeenCalledTimes(1);
    expect(target.textContent).toContain("hello there");
  });

  it("says there is no transcript and turns the button off for good", async () => {
    const videoTranscript = vi.fn().mockRejectedValue({ message: "x", code: "video_no_captions", params: {} });
    const target = open({ itemId: 9, api: { videoTranscript } });
    button(target, "Transcript")!.click();
    await settle();
    expect(target.querySelector(".video-notice")?.textContent).toContain("This video has no transcript.");
    expect(button(target, "Transcript")!.disabled).toBe(true);
    expect(target.querySelector("textarea, [role=alert]")).toBeNull();
    expect(target.querySelector(".video-drawer.open")).toBeNull();
    expect(videoTranscript).toHaveBeenCalledTimes(1);
  });

  it("keeps the button on when it may work later, and tries again on the next press", async () => {
    const videoTranscript = vi.fn().mockRejectedValueOnce({ message: "x", code: "video_offline", params: {} }).mockResolvedValueOnce(transcript);
    const target = open({ itemId: 9, api: { videoTranscript } });
    button(target, "Transcript")!.click();
    await settle();
    expect(target.querySelector(".video-notice")?.textContent).toContain("Couldn't reach YouTube");
    expect(button(target, "Transcript")!.disabled).toBe(false);
    button(target, "Transcript")!.click();
    await settle();
    expect(target.querySelector(".video-notice")).toBeNull();
    expect(target.textContent).toContain("hello there");
  });
});

describe("the picture and title of a video", () => {
  const picture = { title: "Great talk", thumbnail: "data:image/jpeg;base64,/9j/4P/Z" };

  beforeEach(() => {
    forgetPreviews();
    setPreviews(true);
  });

  it("are shown on the video before it plays, asked for once however many blocks show it", async () => {
    const videoPreview = vi.fn(async () => picture);
    const first = open({ itemId: 1, api: { videoPreview } });
    const second = open({ itemId: 2, api: { videoPreview } });
    await settle();
    expect(videoPreview).toHaveBeenCalledTimes(1);
    for (const target of [first, second]) {
      expect(target.querySelector(".video-poster img")?.getAttribute("src")).toBe(picture.thumbnail);
      expect(target.querySelector(".video-poster-title")?.textContent).toContain("Great talk");
    }
    // The poster is still the way to ask for the player.
    expect(first.querySelector<HTMLButtonElement>(".video-poster")!.textContent).toContain("Load player");
  });

  it("are not asked for when Settings turn previews off, and the plain player shows", async () => {
    setPreviews(false);
    const videoPreview = vi.fn(async () => picture);
    const target = open({ itemId: 1, api: { videoPreview } });
    await settle();
    expect(videoPreview).not.toHaveBeenCalled();
    expect(target.querySelector(".video-poster")).toBeNull();
    expect(button(target, "Load player")).toBeDefined();
  });

  it("leave the plain player, silently, when YouTube cannot be reached", async () => {
    const videoPreview = vi.fn().mockRejectedValue({ message: "x", code: "video_offline" });
    const target = open({ itemId: 1, api: { videoPreview } });
    await settle();
    expect(target.querySelector(".video-poster")).toBeNull();
    expect(target.querySelector("[role=alert], .video-notice")).toBeNull();
    expect(button(target, "Load player")).toBeDefined();
  });

  it("wait until the block is near the screen before asking", async () => {
    const watchers: ((entries: { isIntersecting: boolean }[]) => void)[] = [];
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(callback: (entries: { isIntersecting: boolean }[]) => void) {
          watchers.push(callback);
        }
        observe() {}
        disconnect() {}
      },
    );
    try {
      const videoPreview = vi.fn(async () => picture);
      const target = open({ itemId: 1, api: { videoPreview } });
      await settle();
      expect(videoPreview).not.toHaveBeenCalled();
      watchers.forEach((w) => w([{ isIntersecting: true }]));
      await settle();
      expect(videoPreview).toHaveBeenCalledTimes(1);
      expect(target.querySelector(".video-poster")).not.toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
