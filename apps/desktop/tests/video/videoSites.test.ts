import { describe, expect, it } from "vitest";
import { canSeek, isVideo, playerOf, videoOf } from "$lib/video/videoSites";

const YT = "abcDEF_12-x";
const frame = {};
const from = (origin: string, data: unknown) => ({
  origin,
  source: frame,
  data: typeof data === "string" ? data : JSON.stringify(data),
});

describe("videoOf: YouTube", () => {
  it("reads the links people paste", () => {
    for (const link of [
      `https://www.youtube.com/watch?v=${YT}`,
      `https://youtube.com/watch?v=${YT}&t=90s&list=PLx`,
      `https://m.youtube.com/watch?v=${YT}`,
      `https://music.youtube.com/watch?v=${YT}`,
      `https://youtu.be/${YT}`,
      `https://youtu.be/${YT}?si=abc`,
      `https://youtu.be/${YT}/`,
      `https://www.youtube.com/shorts/${YT}`,
      `https://www.youtube.com/live/${YT}`,
      `https://www.youtube.com/embed/${YT}`,
      `https://www.youtube-nocookie.com/embed/${YT}`,
      `HTTPS://WWW.YOUTUBE.COM/watch?v=${YT}`,
    ])
      expect(videoOf(link), link).toEqual({ site: "youtube", id: YT });
  });

  it("leaves everything else as text", () => {
    for (const link of [
      "",
      `youtu.be/${YT}`,
      `http://youtu.be/${YT}`,
      `https://evil.com/watch?v=${YT}`,
      `https://youtube.com.evil.com/watch?v=${YT}`,
      `https://user@www.youtube.com/watch?v=${YT}`,
      `https://www.youtube.com:8080/watch?v=${YT}`,
      `https://www.youtube.com/watch?v=${YT}&v=zzzzzzzzzzz`,
      `https://www.youtube.com/watch?v=${YT}x`,
      `https://www.youtube.com/watch?v=short`,
      `https://www.youtube.com/playlist?list=PLabcdefghij`,
      `https://www.youtube.com/@channel`,
      `https://youtu.be/${YT}/more`,
      `https://www.youtube.com/watch`,
      `https://${"a".repeat(2100)}.com`,
      `https://youtube.com:443/watch?v=${YT}`,
      `https://youtube\u3002com/watch?v=${YT}`,
      `https://youtube\uFF0Ecom/watch?v=${YT}`,
    ])
      expect(videoOf(link), link).toBeNull();
  });
});

describe("videoOf: Vimeo, Dailymotion and Rumble", () => {
  it("reads Vimeo, with the hash of an unlisted video", () => {
    expect(videoOf("https://vimeo.com/76979871")).toEqual({ site: "vimeo", id: "76979871" });
    expect(videoOf("https://www.vimeo.com/76979871/")).toEqual({ site: "vimeo", id: "76979871" });
    expect(videoOf("https://vimeo.com/76979871/abcdef1234")).toEqual({
      site: "vimeo",
      id: "76979871",
      hash: "abcdef1234",
    });
    expect(videoOf("https://player.vimeo.com/video/76979871")).toEqual({ site: "vimeo", id: "76979871" });
    expect(videoOf("https://player.vimeo.com/video/76979871?h=abcdef1234&dnt=1")).toEqual({
      site: "vimeo",
      id: "76979871",
      hash: "abcdef1234",
    });
  });

  it("reads Dailymotion", () => {
    expect(videoOf("https://www.dailymotion.com/video/x8abc12")).toEqual({ site: "dailymotion", id: "x8abc12" });
    expect(videoOf("https://dailymotion.com/embed/video/x8abc12")).toEqual({ site: "dailymotion", id: "x8abc12" });
    expect(videoOf("https://dai.ly/x8abc12")).toEqual({ site: "dailymotion", id: "x8abc12" });
  });

  it("reads the embed address of Rumble, and the address of a video's page, which names another id", () => {
    expect(videoOf("https://rumble.com/embed/v5abc12/")).toEqual({ site: "rumble", id: "v5abc12" });
    expect(
      videoOf("https://rumble.com/v7k3y78-she-was-saving-every-dollar-for-repairs-and-couldnt-keep-up.html"),
    ).toEqual({ site: "rumble", id: "v7k3y78", page: true });
    expect(videoOf("https://www.rumble.com/v5abc12-some-title.html?e9s=src_v1_ucp")).toEqual({
      site: "rumble",
      id: "v5abc12",
      page: true,
    });
    for (const link of [
      "https://rumble.com/v5abc12.html",
      "https://rumble.com/c/SBMowing",
      "https://rumble.com/v5abc12-a/b.html",
      "https://rumble.com/V5ABC12-x.html",
      "https://rumble.com/user/x-y.html",
    ]) {
      expect(videoOf(link), link).toBeNull();
    }
  });

  it("leaves look-alikes, other pages and odd ids as text", () => {
    for (const link of [
      "http://vimeo.com/76979871",
      "https://vimeo.com/channels/staffpicks",
      "https://vimeo.com/76979871/short",
      "https://vimeo.com/76979871/abc/def",
      "https://vimeo.com.evil.com/76979871",
      "https://evilvimeo.com/76979871",
      "https://vimeo.com:444/76979871",
      "https://player.vimeo.com/video/76979871?h=bad!hash",
      "https://player.vimeo.com/video/76979871?h=abcdef1234&h=abcdef5678",
      "https://www.dailymotion.com/video/X8ABC12",
      "https://www.dailymotion.com/playlist/x6hqpt",
      "https://www.dailymotion.com/video/x8abc12/extra",
      "https://dai.ly/a/b",
      "https://rumble.com/embed/../x",
      "https://rumble.com/c/channel",
    ])
      expect(videoOf(link), link).toBeNull();
  });

  it("checks the parts again before a player is built from them", () => {
    expect(isVideo({ site: "vimeo", id: "123", hash: "abcdef1234" })).toBe(true);
    expect(isVideo({ site: "vimeo", id: "12a" })).toBe(false);
    expect(isVideo({ site: "vimeo", id: "123", hash: "../.." })).toBe(false);
    expect(isVideo({ site: "youtube", id: YT, hash: "abcdef1234" })).toBe(false);
    expect(isVideo({ site: "dailymotion", id: "x8abc12" })).toBe(true);
    expect(isVideo({ site: "rumble", id: "v5abc12" })).toBe(true);
    expect(isVideo({ site: "rumble", id: "5abc12" })).toBe(false);
  });
});

describe("the players", () => {
  it("builds the addresses only from checked parts", () => {
    expect(playerOf("vimeo").src({ site: "vimeo", id: "76979871" }, "https://app", null)).toBe(
      "https://player.vimeo.com/video/76979871?app_id=122963",
    );
    expect(playerOf("vimeo").src({ site: "vimeo", id: "76979871", hash: "abcdef1234" }, "https://app", 75.9)).toBe(
      "https://player.vimeo.com/video/76979871?app_id=122963&h=abcdef1234#t=75s",
    );
    expect(playerOf("vimeo").src({ site: "vimeo", id: "x/../y" }, "https://app", null)).toBeNull();
    // Dailymotion has no player here: nothing is ever built.
    expect(playerOf("dailymotion").src({ site: "dailymotion", id: "x8abc12" }, "https://app", 30)).toBeNull();
    expect(playerOf("rumble").src({ site: "rumble", id: "v5abc12" }, "https://app", null)).toBe(
      "https://rumble.com/embed/v5abc12/",
    );
  });

  it("speaks to Vimeo and believes only its own window and origin", () => {
    const vimeo = playerOf("vimeo");
    expect(vimeo.listening().map((m) => JSON.parse(m))).toEqual([{ method: "addEventListener", value: "timeupdate" }]);
    expect(vimeo.seek(75.5)!.map((m) => JSON.parse(m))).toEqual([
      { method: "setCurrentTime", value: 75.5 },
      { method: "play" },
    ]);
    for (const bad of [NaN, -1, Infinity]) expect(vimeo.seek(bad)).toBeNull();
    const origin = "https://player.vimeo.com";
    expect(vimeo.isReady(from(origin, { event: "ready" }), frame)).toBe(true);
    expect(vimeo.time(from(origin, { event: "timeupdate", data: { seconds: 12.5 } }), frame)).toBe(12.5);
    expect(vimeo.time(from("https://evil.test", { event: "timeupdate", data: { seconds: 12.5 } }), frame)).toBeNull();
    expect(
      vimeo.time({ ...from(origin, { event: "timeupdate", data: { seconds: 12.5 } }), source: {} }, frame),
    ).toBeNull();
    for (const data of [
      { event: "timeupdate", data: { seconds: -1 } },
      { event: "timeupdate", data: { seconds: "5" } },
      { event: "timeupdate" },
      { event: "play" },
      "not json",
      "[1]",
    ]) {
      expect(vimeo.time(from(origin, data), frame), JSON.stringify(data)).toBeNull();
    }
    expect(vimeo.isReady(from("https://evil.test", { event: "ready" }), frame)).toBe(false);
  });

  it("says nothing to the players that only play, and believes nothing from them", () => {
    for (const site of ["dailymotion", "rumble"] as const) {
      const player = playerOf(site);
      expect(player.listening()).toEqual([]);
      expect(player.seek(5)).toBeNull();
      expect(player.time(from(player.origin, { event: "timeupdate", data: { seconds: 5 } }), frame)).toBeNull();
      expect(player.isReady(from(player.origin, { event: "ready" }), frame)).toBe(false);
      expect(canSeek(site)).toBe(false);
    }
    expect(canSeek("vimeo")).toBe(true);
  });
});
