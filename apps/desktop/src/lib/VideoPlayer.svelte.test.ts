// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "./i18n.svelte";
import { forgetConsent } from "./videoConsent";
import VideoPlayer from "./VideoPlayer.svelte";
import { PLAYER_ORIGIN } from "./videoPlayer";

// jsdom has no modal dialogs.
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.hasAttribute("open")) return;
  this.removeAttribute("open");
  this.dispatchEvent(new Event("close"));
};

const ID = "dQw4w9WgXcQ";
const mounted: ReturnType<typeof mount>[] = [];
type Props = { itemId: number; videoId: string; ontime?: (s: number) => void; ready?: boolean };

function open(props: Partial<Props> = {}) {
  const target = document.body.appendChild(document.createElement("div"));
  const state = $state<Props>({ itemId: 1, videoId: ID, ...props });
  const component = mount(VideoPlayer, { target, props: state });
  mounted.push(component);
  return { target, state, component };
}
const iframe = (target: HTMLElement) => target.querySelector("iframe");
const dialog = () => document.querySelector<HTMLDialogElement>("dialog[open]");
const load = (target: HTMLElement) => {
  target.querySelector<HTMLButtonElement>("button")!.click();
  flushSync();
};
const agree = () => {
  [...dialog()!.querySelectorAll("button")].at(-1)!.click();
  flushSync();
};
const message = (data: unknown, init: { origin?: string; source?: unknown } = {}) => {
  window.dispatchEvent(new MessageEvent("message", { data, origin: init.origin ?? PLAYER_ORIGIN, source: (init.source ?? null) as MessageEventSource | null }));
  flushSync();
};
const info = (currentTime: unknown) => JSON.stringify({ event: "infoDelivery", info: { currentTime } });

beforeEach(() => {
  setLocale("en");
  forgetConsent();
});
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

describe("the player before the user agrees", () => {
  it("has no iframe, and sends nothing, until the button is pressed and confirmed", () => {
    const post = vi.spyOn(window, "postMessage");
    const { target } = open();
    expect(iframe(target)).toBeNull();
    expect(dialog()).toBeNull();
    expect(post).not.toHaveBeenCalled();
    load(target);
    expect(dialog()).not.toBeNull();
    expect(iframe(target)).toBeNull();
    expect(dialog()!.textContent).toMatch(/YouTube and Google/);
    expect(dialog()!.textContent).toMatch(/nothing is sent/);
  });

  it("loads nothing when the dialog is cancelled, with the button, Escape or a click outside", () => {
    const { target } = open();
    load(target);
    [...dialog()!.querySelectorAll("button")][0].click();
    flushSync();
    expect(dialog()).toBeNull();
    expect(iframe(target)).toBeNull();

    load(target);
    const escape = new Event("cancel", { cancelable: true });
    dialog()!.dispatchEvent(escape);
    dialog()!.close();
    flushSync();
    expect(dialog()).toBeNull();
    expect(iframe(target)).toBeNull();

    load(target);
    dialog()!.click();
    flushSync();
    expect(dialog()).toBeNull();
    expect(iframe(target)).toBeNull();

    // A click on the text inside is not a click outside.
    load(target);
    dialog()!.querySelector("p")!.click();
    flushSync();
    expect(dialog()).not.toBeNull();
    expect(iframe(target)).toBeNull();
  });

  it("puts focus on Cancel and gives it back to the button when it closes", () => {
    const { target } = open();
    const button = target.querySelector("button")!;
    button.focus();
    button.click();
    flushSync();
    expect(document.activeElement).toBe([...dialog()!.querySelectorAll("button")][0]);
    [...dialog()!.querySelectorAll("button")][0].click();
    flushSync();
    expect(document.activeElement).toBe(button);
  });

  it("asks again after a cancel, since nothing was agreed to", () => {
    const { target } = open();
    load(target);
    [...dialog()!.querySelectorAll("button")][0].click();
    flushSync();
    load(target);
    expect(dialog()).not.toBeNull();
  });
});

describe("the iframe", () => {
  it("has exactly the address, sandbox, permissions and referrer policy that were designed", () => {
    const { target } = open();
    load(target);
    agree();
    const frame = iframe(target)!;
    expect(frame.getAttribute("src")).toBe(`https://www.youtube-nocookie.com/embed/${ID}?enablejsapi=1&origin=${window.location.origin}`);
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts allow-same-origin allow-presentation");
    expect(frame.getAttribute("allow")).toBe("fullscreen");
    expect(frame.getAttribute("referrerpolicy")).toBe("strict-origin-when-cross-origin");
    expect(frame.getAttribute("title")).toBe("Video player");
    expect(frame.getAttributeNames().sort()).toEqual(["allow", "class", "referrerpolicy", "sandbox", "src", "title"]);
    expect(document.querySelectorAll("script").length).toBe(0);
  });

  it("is remembered for the note in this session, and asked again for another note", () => {
    const first = open({ itemId: 1 });
    load(first.target);
    agree();
    unmount(first.component);
    mounted.pop();
    const again = open({ itemId: 1 });
    expect(iframe(again.target)).toBeNull();
    load(again.target);
    expect(dialog()).toBeNull();
    expect(iframe(again.target)).not.toBeNull();
    const other = open({ itemId: 2 });
    load(other.target);
    expect(dialog()).not.toBeNull();
  });

  it("is never built from an id that is not 11 safe characters", () => {
    for (const videoId of ["abc?x=1&yy", '"><script>', "../../x", "short", "abcDEF_12-xy", "", null as unknown as string]) {
      const { target } = open({ videoId });
      expect(target.querySelector("button"), String(videoId)).toBeNull();
      expect(iframe(target)).toBeNull();
      expect(target.textContent).toContain("video id is not valid");
    }
  });

  it("goes away, with its listener, when the note changes", () => {
    const times: number[] = [];
    const { target, state } = open({ ontime: (s) => times.push(s) });
    load(target);
    agree();
    const frame = iframe(target)!;
    const win = frame.contentWindow!;
    message(info(3), { source: win });
    expect(times).toEqual([3]);
    state.itemId = 2;
    flushSync();
    expect(iframe(target)).toBeNull();
    expect(dialog()).toBeNull();
    message(info(4), { source: win });
    expect(times).toEqual([3]);
    // The same video in another note is not loaded by itself either.
    expect(target.querySelector("button")).not.toBeNull();
  });

  it("goes away, with its listener, when the component unmounts", () => {
    const times: number[] = [];
    const { target, component } = open({ ontime: (s) => times.push(s) });
    load(target);
    agree();
    const win = iframe(target)!.contentWindow!;
    unmount(component);
    mounted.pop();
    expect(document.querySelector("iframe")).toBeNull();
    message(info(9), { source: win });
    expect(times).toEqual([]);
  });
});

describe("messages", () => {
  function loaded() {
    const times: number[] = [];
    const opened = open({ ontime: (s) => times.push(s) });
    load(opened.target);
    agree();
    const frame = iframe(opened.target)!;
    return { ...opened, times, win: frame.contentWindow!, frame };
  }

  it("reports the time only from the right origin, window and a finite number of at least 0", () => {
    const { times, win } = loaded();
    message(info(7.5), { source: win });
    message(info(7.5), { origin: "https://www.youtube.com", source: win });
    message(info(7.5), { origin: "null", source: win });
    message(info(8), { source: window });
    message(info(9), { source: null });
    for (const bad of [NaN, -1, Infinity, "10", { a: 1 }, null]) message(info(bad), { source: win });
    message("not json", { source: win });
    message({ event: "infoDelivery", info: { currentTime: 11 } }, { source: win });
    message(JSON.stringify({ event: "infoDelivery", info: { currentTime: 12, pad: "x".repeat(50_000) } }), { source: win });
    expect(times).toEqual([7.5]);
  });

  it("writes to the player only with its own origin as target, never *", () => {
    const { frame, win } = loaded();
    const post = vi.spyOn(win, "postMessage");
    frame.dispatchEvent(new Event("load"));
    message(JSON.stringify({ event: "onReady" }), { source: win });
    expect(post.mock.calls.length).toBeGreaterThanOrEqual(2);
    for (const call of post.mock.calls) {
      expect(call[1]).toBe("https://www.youtube-nocookie.com");
      expect(JSON.parse(call[0] as string)).toMatchObject({ event: "listening" });
    }
  });
});

describe("seek and the time", () => {
  it("sends a seek command to the player's origin and refuses a bad time", () => {
    const opened = open();
    load(opened.target);
    agree();
    const post = vi.spyOn(iframe(opened.target)!.contentWindow!, "postMessage");
    const player = opened.component as unknown as { seek(s: number): boolean; currentTime(): number | null };
    expect(player.seek(61)).toBe(true);
    expect(post).toHaveBeenCalledTimes(1);
    expect(post.mock.calls[0][1]).toBe(PLAYER_ORIGIN);
    expect(JSON.parse(post.mock.calls[0][0] as string)).toEqual({ event: "command", func: "seekTo", args: [61, true] });
    for (const bad of [NaN, -5, Infinity]) expect(player.seek(bad)).toBe(false);
    expect(post).toHaveBeenCalledTimes(1);
  });

  it("does nothing, and has no time, while the player is not loaded", () => {
    const opened = open();
    const player = opened.component as unknown as { seek(s: number): boolean; currentTime(): number | null };
    expect(player.seek(5)).toBe(false);
    expect(player.currentTime()).toBeNull();
  });

  it("tells the parent when a player is there", () => {
    const opened = open({ ready: false });
    expect(opened.state.ready).toBe(false);
    load(opened.target);
    agree();
    flushSync();
    expect(opened.state.ready).toBe(true);
  });
});
