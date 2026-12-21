// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setLocale } from "./i18n.svelte";
import { forgetConsent } from "./videoConsent";
import VideoPlayer from "./VideoPlayer.svelte";
import { profiles } from "./profiles.svelte";
import { forgetPositions } from "./videoPosition";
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
  forgetPositions();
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

  it("is asked once per session for every note of the profile, and again in another profile", () => {
    const first = open({ itemId: 1 });
    load(first.target);
    agree();
    const other = open({ itemId: 2 });
    load(other.target);
    expect(dialog()).toBeNull();
    expect(iframe(other.target)).not.toBeNull();
    profiles.list = { active: "other", profiles: [] } as unknown as typeof profiles.list;
    const elsewhere = open({ itemId: 1 });
    load(elsewhere.target);
    expect(dialog()).not.toBeNull();
    expect(iframe(elsewhere.target)).toBeNull();
    profiles.list = null;
  });

  it("says in the three languages who sees what and that the player keeps its own cookies", () => {
    for (const [locale, words] of [
      ["en", ["YouTube and Google", "network address", "cookies"]],
      ["pt-BR", ["YouTube e ao Google", "endereço de rede", "cookies"]],
      ["es", ["YouTube y a Google", "dirección de red", "cookies"]],
    ] as const) {
      setLocale(locale);
      forgetConsent();
      const { target } = open();
      load(target);
      for (const word of words) expect(dialog()!.textContent, locale).toContain(word);
      dialog()!.close();
      flushSync();
    }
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

  const base = `https://www.youtube-nocookie.com/embed/${ID}?enablejsapi=1&origin=${window.location.origin}`;
  type Player = { seek(s: number): boolean; currentTime(): number | null };
  const src = (target: HTMLElement) => iframe(target)?.getAttribute("src");

  it("asks before loading a player for a time, and starts it there", () => {
    const times: number[] = [];
    const opened = open({ ontime: (s) => times.push(s) });
    const player = opened.component as unknown as Player;
    expect(player.seek(NaN)).toBe(false);
    expect(dialog()).toBeNull();
    expect(player.seek(75.5)).toBe(true);
    flushSync();
    expect(iframe(opened.target)).toBeNull();
    expect(player.currentTime()).toBeNull();
    agree();
    expect(src(opened.target)).toBe(`${base}&start=75`);
    expect(times).toEqual([75.5]);
    expect(player.currentTime()).toBe(75.5);

    // The seek is said once more when the player is ready, so it plays from there; only once.
    const win = iframe(opened.target)!.contentWindow!;
    const post = vi.spyOn(win, "postMessage");
    message(JSON.stringify({ event: "onReady" }), { source: win });
    message(JSON.stringify({ event: "onReady" }), { source: win });
    const sent = post.mock.calls.map((call) => JSON.parse(call[0] as string)).filter((m) => m.func === "seekTo");
    expect(sent).toEqual([{ event: "command", func: "seekTo", args: [75.5, true] }]);
    for (const call of post.mock.calls as unknown[][]) expect(call[1]).toBe(PLAYER_ORIGIN);
  });

  it("loads at once when already agreed to, and forgets the time when the dialog is cancelled", () => {
    const first = open();
    (first.component as unknown as Player).seek(40);
    flushSync();
    [...dialog()!.querySelectorAll("button")][0].click();
    flushSync();
    expect(iframe(first.target)).toBeNull();
    load(first.target);
    agree();
    expect(src(first.target)).toBe(base);

    unmount(first.component);
    mounted.pop();
    const again = open();
    (again.component as unknown as Player).seek(12);
    flushSync();
    expect(dialog()).toBeNull();
    expect(src(again.target)).toBe(`${base}&start=12`);
  });

  it("starts where the note's video was when it is loaded again", () => {
    const first = open();
    load(first.target);
    agree();
    message(info(93.2), { source: iframe(first.target)!.contentWindow });
    unmount(first.component);
    mounted.pop();

    const again = open();
    expect(iframe(again.target)).toBeNull();
    load(again.target);
    expect(src(again.target)).toBe(`${base}&start=93`);
    // A player that has not started says 0, which does not lose the place.
    message(info(0), { source: iframe(again.target)!.contentWindow });
    expect((again.component as unknown as Player).currentTime()).toBe(93.2);
    expect(open({ itemId: 2 }).target.querySelector("iframe")).toBeNull();
  });

  it("starts again where it was when the frame loads a second time, as when the list moves it", () => {
    const opened = open();
    load(opened.target);
    agree();
    const frame = iframe(opened.target)!;
    frame.dispatchEvent(new Event("load"));
    flushSync();
    expect(src(opened.target)).toBe(base);
    message(info(50), { source: frame.contentWindow });
    frame.dispatchEvent(new Event("load"));
    flushSync();
    expect(src(opened.target)).toBe(`${base}&start=50`);
    message(info(0), { source: iframe(opened.target)!.contentWindow });
    expect((opened.component as unknown as Player).currentTime()).toBe(50);
  });

  it("brings the player into view on a seek, without animation when motion is reduced", () => {
    const scroll = vi.fn();
    HTMLElement.prototype.scrollIntoView = scroll;
    const opened = open();
    load(opened.target);
    agree();
    const player = opened.component as unknown as Player;
    player.seek(3);
    expect(scroll).toHaveBeenLastCalledWith({ block: "nearest", behavior: "smooth" });
    window.matchMedia = (query: string) => ({ matches: query === "(prefers-reduced-motion: reduce)" }) as MediaQueryList;
    player.seek(4);
    expect(scroll).toHaveBeenLastCalledWith({ block: "nearest", behavior: "instant" });
    delete (window as Partial<Window>).matchMedia;
    delete (HTMLElement.prototype as Partial<HTMLElement>).scrollIntoView;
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
