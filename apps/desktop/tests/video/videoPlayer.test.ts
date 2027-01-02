import { describe, expect, it } from "vitest";
import {
  embedSrc,
  isReady,
  isVideoId,
  listeningMessage,
  PLAYER_ORIGIN,
  seekMessage,
  timeFrom,
} from "$lib/video/videoPlayer";

const frame = {};
const info = (currentTime: unknown) => JSON.stringify({ event: "infoDelivery", info: { currentTime } });
const from = (data: unknown, origin = PLAYER_ORIGIN, source: unknown = frame) =>
  timeFrom({ origin, source, data }, frame);

describe("video ids", () => {
  it("accepts exactly 11 characters of letters, digits, underscore and hyphen", () => {
    for (const id of ["dQw4w9WgXcQ", "abcDEF_12-x", "___________", "-----------"]) expect(isVideoId(id), id).toBe(true);
  });

  it("refuses anything else, with no iframe address", () => {
    const bad = [
      "abc?x=1&yy",
      '"><script>',
      "../../x",
      "abcDEF_12-",
      "abcDEF_12-xy",
      "",
      "abcDEF_12-x\n",
      " abcDEF_12-x",
      "abcDEF_12-é",
      null,
      undefined,
      12345678901,
      {},
    ];
    for (const id of bad) {
      expect(isVideoId(id), String(id)).toBe(false);
      expect(embedSrc(id, "tauri://localhost"), String(id)).toBeNull();
    }
  });
});

describe("the address of the player", () => {
  it("is the nocookie embed, with the player API on and the page's origin, and nothing else", () => {
    expect(embedSrc("dQw4w9WgXcQ", "tauri://localhost")).toBe(
      "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?enablejsapi=1&origin=tauri://localhost",
    );
    expect(embedSrc("dQw4w9WgXcQ", "http://tauri.localhost")).toBe(
      "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?enablejsapi=1&origin=http://tauri.localhost",
    );
  });

  it("starts at a whole number of seconds, and only a number", () => {
    const base = "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?enablejsapi=1&origin=tauri://localhost";
    expect(embedSrc("dQw4w9WgXcQ", "tauri://localhost", 90.9)).toBe(`${base}&start=90`);
    expect(embedSrc("dQw4w9WgXcQ", "tauri://localhost", 0)).toBe(`${base}&start=0`);
    expect(embedSrc("dQw4w9WgXcQ", "tauri://localhost", 9e9)).toBe(`${base}&start=359999`);
    for (const bad of [null, NaN, -1, Infinity, "5" as unknown as number])
      expect(embedSrc("dQw4w9WgXcQ", "tauri://localhost", bad), String(bad)).toBe(base);
  });

  it("escapes an origin that is not a plain one, so it cannot add parameters", () => {
    expect(embedSrc("dQw4w9WgXcQ", "null")).toBe(
      "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?enablejsapi=1&origin=null",
    );
    expect(embedSrc("dQw4w9WgXcQ", "x://a&autoplay=1")).toBe(
      "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?enablejsapi=1&origin=x%3A%2F%2Fa%26autoplay%3D1",
    );
  });
});

describe("what is said to the player", () => {
  it("is a seek command in the player's own format", () => {
    expect(JSON.parse(seekMessage(90)!)).toEqual({ event: "command", func: "seekTo", args: [90, true] });
    expect(JSON.parse(seekMessage(0)!)).toEqual({ event: "command", func: "seekTo", args: [0, true] });
    expect(JSON.parse(listeningMessage())).toMatchObject({ event: "listening" });
  });

  it("refuses a time that is not a number of at least 0", () => {
    for (const bad of [NaN, -1, Infinity, -Infinity, "5" as unknown as number, null as unknown as number])
      expect(seekMessage(bad), String(bad)).toBeNull();
  });
});

describe("what is believed from the player", () => {
  it("takes a finite time of at least 0, from its origin and its window", () => {
    expect(from(info(12.5))).toBe(12.5);
    expect(from(info(0))).toBe(0);
  });

  it("ignores another origin, an origin of null, and the right origin from another window", () => {
    expect(from(info(5), "https://www.youtube.com")).toBeNull();
    expect(from(info(5), "https://www.youtube-nocookie.com.evil.test")).toBeNull();
    expect(from(info(5), "http://www.youtube-nocookie.com")).toBeNull();
    expect(from(info(5), "null")).toBeNull();
    expect(from(info(5), "")).toBeNull();
    expect(from(info(5), PLAYER_ORIGIN, {})).toBeNull();
    expect(from(info(5), PLAYER_ORIGIN, null)).toBeNull();
    expect(timeFrom({ origin: PLAYER_ORIGIN, source: null, data: info(5) }, null)).toBeNull();
  });

  it("ignores a time that is NaN, negative, infinite, a string, an object or missing", () => {
    for (const time of [-1, -0.001, "7", { v: 1 }, [3], null, true])
      expect(from(info(time)), JSON.stringify(time)).toBeNull();
    expect(from('{"event":"infoDelivery","info":{"currentTime":NaN}}')).toBeNull();
    expect(from('{"event":"infoDelivery","info":{"currentTime":1e999}}')).toBeNull();
    expect(from('{"event":"infoDelivery","info":{}}')).toBeNull();
    expect(from('{"event":"infoDelivery"}')).toBeNull();
    expect(from('{"event":"infoDelivery","info":null}')).toBeNull();
  });

  it("ignores other messages, text that is not JSON, non-text data and a huge payload", () => {
    expect(from('{"event":"onStateChange","info":{"currentTime":5}}')).toBeNull();
    expect(from("not json")).toBeNull();
    expect(from("")).toBeNull();
    expect(from("null")).toBeNull();
    expect(from("5")).toBeNull();
    expect(from({ event: "infoDelivery", info: { currentTime: 5 } })).toBeNull();
    expect(from(new ArrayBuffer(8))).toBeNull();
    expect(
      from(JSON.stringify({ event: "infoDelivery", info: { currentTime: 5, pad: "x".repeat(30_000) } })),
    ).toBeNull();
  });

  it("knows the ready message only from the player", () => {
    const ready = JSON.stringify({ event: "onReady" });
    expect(isReady({ origin: PLAYER_ORIGIN, source: frame, data: ready }, frame)).toBe(true);
    expect(isReady({ origin: "https://evil.test", source: frame, data: ready }, frame)).toBe(false);
    expect(isReady({ origin: PLAYER_ORIGIN, source: {}, data: ready }, frame)).toBe(false);
    expect(isReady({ origin: PLAYER_ORIGIN, source: frame, data: "{" }, frame)).toBe(false);
  });
});
