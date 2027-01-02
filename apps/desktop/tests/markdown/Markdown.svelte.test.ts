// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import Markdown from "$lib/markdown/Markdown.svelte";

vi.mock("$lib/context", () => ({ useApi: () => ({ videoTranscript: vi.fn() }) }));

const A = "dQw4w9WgXcQ";
const B = "abcDEF_12-x";
const mounted: ReturnType<typeof mount>[] = [];

function open(props: { source: string; videos?: boolean; itemId?: number }) {
  const target = document.body.appendChild(document.createElement("div"));
  const state = $state(props);
  mounted.push(mount(Markdown, { target, props: state }));
  flushSync();
  return { target, state };
}
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("videos in a note", () => {
  const source = `Intro\n\nhttps://youtu.be/${A}\n\nMiddle [0:05]\n\nhttps://www.youtube.com/watch?v=${B}\n\nEnd`;

  it("makes a player of each link alone on a line, with the text between", () => {
    const { target } = open({ source, videos: true, itemId: 4 });
    expect(target.querySelectorAll(".video-box")).toHaveLength(2);
    expect(target.textContent).toContain("Intro");
    expect(target.textContent).toContain("Middle");
    expect(target.textContent).toContain("End");
    expect([...target.querySelectorAll("button")].filter((b) => b.textContent?.trim() === "Transcript")).toHaveLength(
      2,
    );
    expect(target.querySelector("iframe")).toBeNull();
  });

  it("makes a player of a Vimeo or Rumble link, and a card for Dailymotion, too, with a Transcript button for YouTube only", () => {
    const mixed = `https://youtu.be/${A}\n\nhttps://vimeo.com/76979871\n\nhttps://www.dailymotion.com/video/x8abc12\n\nhttps://rumble.com/embed/v5abc12/`;
    const { target } = open({ source: mixed, videos: true, itemId: 4 });
    // Dailymotion is a card that opens the browser, not a player.
    expect(target.querySelectorAll(".video-box")).toHaveLength(3);
    expect(target.querySelectorAll(".video-poster")).toHaveLength(1);
    expect([...target.querySelectorAll("button")].some((b) => b.textContent?.includes("Open on Dailymotion"))).toBe(
      true,
    );
    expect([...target.querySelectorAll("button")].filter((b) => b.textContent?.trim() === "Transcript")).toHaveLength(
      1,
    );
  });

  it("shows the link as text where videos are not asked for", () => {
    const { target } = open({ source });
    expect(target.querySelector(".video-box")).toBeNull();
    expect(target.textContent).toContain(`https://youtu.be/${A}`);
  });

  it("has no Transcript button for a note that is not saved yet", () => {
    const { target } = open({ source, videos: true });
    expect(target.querySelectorAll(".video-box")).toHaveLength(2);
    expect([...target.querySelectorAll("button")].some((b) => b.textContent?.trim() === "Transcript")).toBe(false);
  });

  it("makes a time written in the note a button, and a plain text where there is no video", () => {
    expect(open({ source, videos: true }).target.querySelector("button.md-time-btn")?.textContent).toBe("[0:05]");
    document.body.innerHTML = "";
    const plain = open({ source: "See [0:05]", videos: true });
    expect(plain.target.querySelector("button")).toBeNull();
    expect(plain.target.textContent).toContain("[0:05]");
  });

  it("is made again, with its players, when the text changes", () => {
    const { target, state } = open({ source: `https://youtu.be/${A}`, videos: true });
    expect(target.querySelectorAll(".video-box")).toHaveLength(1);
    state.source = `${source}\n\nhttps://youtu.be/${A}`;
    flushSync();
    expect(target.querySelectorAll(".video-box")).toHaveLength(3);
    state.source = "no video now";
    flushSync();
    expect(target.querySelector(".video-box")).toBeNull();
  });
});
