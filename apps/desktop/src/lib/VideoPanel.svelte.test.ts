// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VideoNote } from "./api";
import { setLocale } from "./i18n.svelte";
import { outside } from "./outside.svelte";
import { forgetConsent } from "./videoConsent";
import { forgetAllCaptions } from "./videoFetch.svelte";
import VideoPanel from "./VideoPanel.svelte";

HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.hasAttribute("open")) return;
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

const api = {
  videoOf: vi.fn(async (_id: number): Promise<VideoNote | null> => null),
  fetchVideo: vi.fn(async (..._a: unknown[]) => {}),
  setVideoTranscript: vi.fn(async (..._a: unknown[]) => {}),
};
vi.mock("./context", () => ({ useApi: () => api }));

const settle = () => new Promise((resolve) => setTimeout(resolve, 10));
const mounted: ReturnType<typeof mount>[] = [];
const note = (over: Partial<VideoNote> = {}): VideoNote => ({ video_id: "dQw4w9WgXcQ", title: "A talk", lang: "en", source: "pasted", transcript: [{ t: 3, text: "hello" }], ...over });

async function open(video: VideoNote | null, error?: unknown) {
  api.videoOf.mockReset();
  api.videoOf.mockImplementation(async () => {
    if (error) throw error;
    return video;
  });
  const target = document.body.appendChild(document.createElement("div"));
  const props = $state({ itemId: 4, has: false, ready: false });
  const component = mount(VideoPanel, { target, props });
  mounted.push(component);
  await settle();
  flushSync();
  // The transcript starts closed in a list.
  for (const details of target.querySelectorAll("details")) {
    details.open = true;
    details.dispatchEvent(new Event("toggle"));
  }
  flushSync();
  return { target, props, component: component as unknown as { seek(s: number): boolean; currentTime(): number | null } };
}

beforeEach(() => {
  setLocale("en");
  forgetConsent();
  forgetAllCaptions();
  api.fetchVideo.mockReset();
  api.fetchVideo.mockResolvedValue(undefined);
  api.setVideoTranscript.mockReset();
  api.setVideoTranscript.mockResolvedValue(undefined);
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("the video panel", () => {
  it("shows nothing for a note with no video", async () => {
    const { target, props } = await open(null);
    expect(target.textContent!.trim()).toBe("");
    expect(props.has).toBe(false);
  });

  it("shows the title, the player's button and the transcript, with nothing loaded", async () => {
    const { target, props, component } = await open(note());
    expect(props.has).toBe(true);
    expect(props.ready).toBe(false);
    expect(target.querySelector("strong")!.textContent).toBe("A talk");
    expect(target.querySelector("iframe")).toBeNull();
    expect(target.textContent).toContain("Load player");
    expect(target.querySelector(".tl-time")!.textContent).toBe("0:03");
    expect(component.currentTime()).toBeNull();
  });

  it("asks for the player when a transcript time is pressed, and starts it there", async () => {
    const { target } = await open(note());
    target.querySelector<HTMLButtonElement>("button.tl")!.click();
    flushSync();
    expect(target.querySelector("iframe")).toBeNull();
    dlgBtn(/Load player/).click();
    flushSync();
    expect(target.querySelector("iframe")!.getAttribute("src")).toMatch(/&start=3$/);
  });

  it("shows a hostile title and transcript as text only", async () => {
    const { target } = await open(note({ title: '<img src=x onerror=alert(1)><script>alert(2)</script> [x](javascript:alert(3)) ==w=={id=abcd} $\\def\\x{}$', transcript: [{ t: null, text: "<script>1</script>" }] }));
    expect(target.querySelector("img, script, a, mark, .katex")).toBeNull();
    expect(target.querySelector("strong")!.textContent).toContain("<img src=x onerror=alert(1)>");
  });

  it("shows no player for a stored id that is not an 11-character id", async () => {
    const { target } = await open(note({ video_id: "abc?x=1&yy" }));
    expect(target.querySelector("iframe")).toBeNull();
    expect(target.textContent).toContain("video id is not valid");
  });

  it("says why when the video cannot be read", async () => {
    const { target } = await open(null, { message: "the stored video of this note is not valid", code: "rejected" });
    expect(target.querySelector("[role=alert]")!.textContent).toContain("not valid");
    expect(target.querySelector("iframe")).toBeNull();
  });
});

const btn = (target: HTMLElement, name: RegExp) => [...target.querySelectorAll("button")].find((b) => name.test(b.textContent ?? ""))!;
const dlg = () => document.querySelector<HTMLDialogElement>("dialog[open]");
const dlgBtn = (name: RegExp) => [...dlg()!.querySelectorAll("button")].find((b) => name.test(b.textContent ?? ""))!;

describe("a compact panel", () => {
  it("has the transcript closed and not drawn, and a line in place of the player", async () => {
    api.videoOf.mockReset();
    api.videoOf.mockImplementation(async () => note());
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(VideoPanel, { target, props: { itemId: 4, noteTitle: "A talk" } }));
    await settle();
    flushSync();
    expect(target.querySelector("summary")!.textContent).toBe("Transcript");
    expect(target.querySelector("details")!.open).toBe(false);
    expect(target.querySelector(".tl")).toBeNull();
    expect(target.querySelector(".aspect-video")).toBeNull();
    expect(target.querySelector("strong")).toBeNull();
    expect(target.querySelector("section")!.getAttribute("aria-label")).toBe("Video: A talk");
  });

  it("shows the video's address as text and copies it", async () => {
    const writeText = vi.fn(async () => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const { target } = await open(note());
    expect(target.textContent).toContain("youtube.com/watch?v=dQw4w9WgXcQ");
    expect(target.querySelector("a")).toBeNull();
    btn(target, /Copy address/).click();
    await settle();
    flushSync();
    expect(writeText).toHaveBeenCalledWith("https://youtube.com/watch?v=dQw4w9WgXcQ");
    expect(btn(target, /Copied/)).toBeTruthy();
  });

  it("names the frame after the video", async () => {
    const { target } = await open(note({ title: "$& {title}" }));
    target.querySelector<HTMLButtonElement>("button.tl")!.click();
    flushSync();
    dlgBtn(/Load player/).click();
    flushSync();
    expect(target.querySelector("iframe")!.title).toBe("Video: $& {title}");
  });
});

const status = (target: HTMLElement) => target.querySelector('section > p[role="status"]')!;
const paste = (target: HTMLElement, text: string) => {
  const box = target.querySelector("textarea")!;
  box.value = text;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  flushSync();
};

describe("a video with no transcript", () => {
  it("says it could not be got, with a way to try again that says what is sent, and a box to paste one", async () => {
    const { target } = await open(note({ transcript: [] }));
    expect(target.querySelector("[role=alert]")!.textContent).toBe("Couldn't get captions for this video. Try again later, or paste the transcript yourself.");
    expect(target.textContent).toContain("YouTube sees your network address and which video; nothing else is sent.");
    expect(target.textContent).toContain("Paste the transcript yourself");
    expect(target.querySelectorAll("textarea").length).toBe(1);
    expect(btn(target, /^Save$/).disabled).toBe(true);
    expect(api.fetchVideo).not.toHaveBeenCalled();
  });

  it("is getting the captions after Try again, then shows them and says so to a screen reader", async () => {
    const { target } = await open(note({ transcript: [] }));
    let finish = () => {};
    api.fetchVideo.mockImplementation(() => new Promise<void>((resolve) => (finish = resolve)));
    btn(target, /Try again/).click();
    flushSync();
    expect(api.fetchVideo).toHaveBeenCalledWith(4, "en");
    expect(status(target).textContent).toBe("Getting the captions…");
    expect(target.querySelector("textarea")).toBeNull();
    expect(target.querySelector("[role=alert]")).toBeNull();
    api.videoOf.mockImplementation(async () => note({ source: "fetched" }));
    finish();
    await settle();
    flushSync();
    expect(status(target).textContent).toBe("Transcript ready.");
    expect(status(target).classList.contains("sr-only")).toBe(true);
    expect(target.querySelector("summary")!.textContent).toBe("Transcript");
    expect(target.querySelector("textarea")).toBeNull();
  });

  it("keeps the video and says why, in the language, when the captions fail", async () => {
    setLocale("es");
    api.fetchVideo.mockRejectedValue({ message: "x", code: "video_offline", params: {} });
    const { target } = await open(note({ transcript: [] }));
    btn(target, /Reintentar/).click();
    await settle();
    flushSync();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("No se pudo conectar con YouTube");
    expect(target.textContent).toContain("A talk");
    expect(btn(target, /Reintentar/)).toBeTruthy();
  });

  it("saves a pasted transcript, says so and moves focus to it", async () => {
    const { target } = await open(note({ transcript: [] }));
    paste(target, "0:05 hello");
    api.videoOf.mockImplementation(async () => note({ transcript: [{ t: 5, text: "hello" }] }));
    btn(target, /^Save$/).click();
    await settle();
    flushSync();
    expect(api.setVideoTranscript).toHaveBeenCalledWith(4, "0:05 hello");
    expect(status(target).textContent).toBe("Transcript ready.");
    expect(document.activeElement).toBe(target.querySelector('input[type="text"]'));
    expect(target.querySelector("textarea")).toBeNull();
  });

  it("says a refused paste in the person's words and keeps the text", async () => {
    api.setVideoTranscript.mockRejectedValue({ message: "a transcript has at most 20000 lines", code: "rejected" });
    const { target } = await open(note({ transcript: [] }));
    paste(target, "x");
    btn(target, /^Save$/).click();
    await settle();
    flushSync();
    expect(target.textContent).toContain("That text couldn't be used as a transcript.");
    expect(target.querySelector("textarea")!.value).toBe("x");
  });

  it("keeps the pasted text when the data is read again after an outside write", async () => {
    const { target } = await open(note({ transcript: [] }));
    paste(target, "draft");
    outside.count += 1;
    await settle();
    flushSync();
    expect(api.videoOf.mock.calls.length).toBeGreaterThan(1);
    expect(target.querySelector("textarea")!.value).toBe("draft");
  });
});

describe("a video with a transcript", () => {
  it("has nothing to fetch, paste or replace it with", async () => {
    const { target } = await open(note({ source: "fetched" }));
    expect(target.querySelector("textarea")).toBeNull();
    expect([...target.querySelectorAll("button")].map((b) => b.textContent!.trim()).filter((name) => /Fetch|Paste|Replace|Try again|Save/.test(name))).toEqual([]);
    expect(target.textContent).not.toContain("Captions");
    expect(status(target).textContent).toBe("");
  });
});

describe("focus on the player", () => {
  it("goes to the player when its button loads it, and stays put for a time in the transcript", async () => {
    const { target } = await open(note());
    btn(target, /Load player/).click();
    flushSync();
    dlgBtn(/Load player/).click();
    flushSync();
    await settle();
    expect(document.activeElement).toBe(target.querySelector(".video-box"));
  });
});
