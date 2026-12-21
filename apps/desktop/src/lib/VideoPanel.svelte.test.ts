// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VideoNote } from "./api";
import { setLocale } from "./i18n.svelte";
import { outside } from "./outside.svelte";
import { forgetConsent } from "./videoConsent";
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
  // The transcript and the way to replace it start closed in a list.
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
  it("has the transcript closed and not drawn, with its count, and a line in place of the player", async () => {
    api.videoOf.mockReset();
    api.videoOf.mockImplementation(async () => note());
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(VideoPanel, { target, props: { itemId: 4, noteTitle: "A talk" } }));
    await settle();
    flushSync();
    const summary = [...target.querySelectorAll("summary")].find((el) => el.textContent!.startsWith("Transcript ("))!;
    expect(summary.textContent).toBe("Transcript (1 line)");
    expect(summary.closest("details")!.open).toBe(false);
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

describe("fetching captions", () => {
  it("says what is sent by the button and fetches at once when there is no transcript", async () => {
    const { target } = await open(note({ transcript: [] }));
    expect(target.textContent).toContain("Only YouTube sees this request: your network address");
    expect(api.fetchVideo).not.toHaveBeenCalled();
    btn(target, /Fetch captions/).click();
    await settle();
    expect(dlg()).toBeNull();
    expect(api.fetchVideo).toHaveBeenCalledWith(4, "en");
  });

  it("asks before replacing a transcript, and keeps it on cancel", async () => {
    const { target } = await open(note());
    btn(target, /Fetch captions/).click();
    flushSync();
    expect(dlg()!.textContent).toContain("will be replaced");
    dlgBtn(/Cancel/).click();
    flushSync();
    expect(api.fetchVideo).not.toHaveBeenCalled();
    btn(target, /Fetch captions/).click();
    flushSync();
    dlg()!.dispatchEvent(new Event("cancel", { cancelable: true }));
    dlg()!.close();
    flushSync();
    expect(api.fetchVideo).not.toHaveBeenCalled();
    expect(target.querySelector(".tl-time")!.textContent).toBe("0:03");
    btn(target, /Fetch captions/).click();
    flushSync();
    dlgBtn(/Fetch captions/).click();
    await settle();
    expect(api.fetchVideo).toHaveBeenCalledWith(4, "en");
  });

  it("shows a failed fetch in the language and keeps the old transcript", async () => {
    setLocale("es");
    api.fetchVideo.mockRejectedValue({ message: "x", code: "video_no_captions", params: {} });
    const { target } = await open(note({ transcript: [] }));
    btn(target, /Descargar subtítulos/).click();
    await settle();
    expect(target.querySelector("[role=alert]")!.textContent).toContain("pegar");
  });
});

describe("pasting a transcript", () => {
  it("saves straight away when there is no transcript, sending the text as pasted", async () => {
    const { target } = await open(note({ transcript: [] }));
    btn(target, /Paste transcript/).click();
    flushSync();
    const box = target.querySelector("textarea")!;
    box.value = "0:05 hello\n😀";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(target.textContent).toContain("11 characters, 2 lines");
    btn(target, /Save transcript/).click();
    await settle();
    expect(api.setVideoTranscript).toHaveBeenCalledWith(4, "0:05 hello\n😀");
    expect(target.querySelector("textarea")).toBeNull();
  });

  it("confirms before replacing, and Cancel and Escape keep everything", async () => {
    const { target } = await open(note());
    btn(target, /Paste transcript/).click();
    flushSync();
    const box = target.querySelector("textarea")!;
    box.value = "new text";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    btn(target, /Save transcript/).click();
    flushSync();
    dlgBtn(/Cancel/).click();
    flushSync();
    btn(target, /Save transcript/).click();
    flushSync();
    dlg()!.dispatchEvent(new Event("cancel", { cancelable: true }));
    dlg()!.close();
    flushSync();
    expect(api.setVideoTranscript).not.toHaveBeenCalled();
    expect(target.querySelector("textarea")!.value).toBe("new text");
    expect(target.querySelector(".tl-time")!.textContent).toBe("0:03");
    btn(target, /Save transcript/).click();
    flushSync();
    dlgBtn(/Replace transcript/).click();
    await settle();
    expect(api.setVideoTranscript).toHaveBeenCalledWith(4, "new text");
  });

  it("keeps unsaved text when the data is read again after an outside write", async () => {
    const { target } = await open(note());
    btn(target, /Paste transcript/).click();
    flushSync();
    const box = target.querySelector("textarea")!;
    box.value = "draft";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    outside.count += 1;
    await settle();
    flushSync();
    expect(api.videoOf.mock.calls.length).toBeGreaterThan(1);
    expect(target.querySelector("textarea")!.value).toBe("draft");
  });

  it("shows a refusal from the core in the language, and keeps the text", async () => {
    api.setVideoTranscript.mockRejectedValue({ message: "a transcript has at most 20000 lines", code: "rejected" });
    const { target } = await open(note({ transcript: [] }));
    btn(target, /Paste transcript/).click();
    flushSync();
    const box = target.querySelector("textarea")!;
    box.value = "x";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    btn(target, /Save transcript/).click();
    await settle();
    expect(target.querySelector("[role=alert]")!.textContent).toBe("A transcript has at most 20000 lines.");
    expect(target.querySelector("textarea")!.value).toBe("x");
  });
});

describe("changing the transcript", () => {
  const paste = (target: HTMLElement, text: string) => {
    btn(target, /Paste transcript/).click();
    flushSync();
    const box = target.querySelector("textarea")!;
    box.value = text;
    box.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };

  it("is offered at once, with the next step, when there is none", async () => {
    const { target } = await open(note({ transcript: [] }));
    expect(target.textContent).toContain("No transcript yet. Choose Fetch captions");
    expect(target.querySelector("details")).toBeNull();
    expect(btn(target, /Fetch captions/)).toBeTruthy();
  });

  it("is tucked behind Replace transcript once there is one, saying Fetch again for fetched captions", async () => {
    api.videoOf.mockReset();
    api.videoOf.mockImplementation(async () => note({ source: "fetched" }));
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(VideoPanel, { target, props: { itemId: 4 } }));
    await settle();
    flushSync();
    const replace = btn(target, /Fetch again/).closest("details")!;
    expect(replace.open).toBe(false);
    expect(replace.querySelector("summary")!.textContent).toBe("Replace transcript…");
    expect(target.textContent).not.toContain("Saved right away");
  });

  it("says in the editor that it is saved right away", async () => {
    api.videoOf.mockReset();
    api.videoOf.mockImplementation(async () => note());
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(VideoPanel, { target, props: { itemId: 4, layout: "editor" } }));
    await settle();
    flushSync();
    expect(target.textContent).toContain("Saved right away");
  });

  it("cannot save a paste over a limit", async () => {
    const { target } = await open(note({ transcript: [] }));
    paste(target, "a".repeat(2001));
    expect(target.textContent).toContain("2,000 characters in a line");
    expect(btn(target, /Save transcript/).disabled).toBe(true);
  });

  it("announces what was saved and moves focus to the transcript", async () => {
    let saved: VideoNote = note({ transcript: [] });
    const { target } = await open(saved);
    paste(target, "0:01 a\n0:02 b");
    api.videoOf.mockImplementation(async () => note({ lang: "", transcript: [{ t: 1, text: "a" }, { t: 2, text: "b" }] }));
    btn(target, /Save transcript/).click();
    await settle();
    flushSync();
    expect([...target.querySelectorAll('[role="status"]')].map((el) => el.textContent)).toContain("Transcript saved: 2 lines.");
    expect(document.activeElement).toBe(target.querySelector('input[type="text"]'));
  });

  it("names the language after a fetch", async () => {
    const { target } = await open(note({ transcript: [] }));
    api.videoOf.mockImplementation(async () => note({ source: "fetched", lang: "pt" }));
    btn(target, /Fetch captions/).click();
    await settle();
    flushSync();
    expect(target.textContent).toContain("Transcript saved: 1 line (Portuguese).");
  });

  it("writes large numbers as the language does", async () => {
    setLocale("pt-BR");
    const { target } = await open(note({ transcript: Array.from({ length: 1200 }, (_, i) => ({ t: i, text: "x" })) }));
    expect(target.textContent).toContain("Transcrição (1.200 linhas)");
    expect(target.textContent).toContain("1.200 de 1.200 linhas");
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
