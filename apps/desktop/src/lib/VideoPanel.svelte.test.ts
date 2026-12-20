// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VideoNote } from "./api";
import { setLocale } from "./i18n.svelte";
import VideoPanel from "./VideoPanel.svelte";

const api = { videoOf: vi.fn(async (_id: number): Promise<VideoNote | null> => null) };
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
  return { target, props, component: component as unknown as { seek(s: number): boolean; currentTime(): number | null } };
}

beforeEach(() => setLocale("en"));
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
    expect(component.seek(3)).toBe(false);
    expect(component.currentTime()).toBeNull();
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
