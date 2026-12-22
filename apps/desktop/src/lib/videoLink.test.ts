import { describe, expect, it } from "vitest";
import { videoIdOf } from "./videoLink";

const ID = "abcDEF_12-x";

describe("videoIdOf", () => {
  it("reads the links people paste", () => {
    for (const link of [
      `https://www.youtube.com/watch?v=${ID}`,
      `https://youtube.com/watch?v=${ID}&t=90s&list=PLx`,
      `https://m.youtube.com/watch?v=${ID}`,
      `https://music.youtube.com/watch?v=${ID}`,
      `https://youtu.be/${ID}`,
      `https://youtu.be/${ID}?si=abc`,
      `https://youtu.be/${ID}/`,
      `https://www.youtube.com/shorts/${ID}`,
      `https://www.youtube.com/live/${ID}`,
      `https://www.youtube.com/embed/${ID}`,
      `https://www.youtube-nocookie.com/embed/${ID}`,
      `HTTPS://WWW.YOUTUBE.COM/watch?v=${ID}`,
    ])
      expect(videoIdOf(link), link).toBe(ID);
  });

  it("leaves everything else as text", () => {
    for (const link of [
      "",
      "youtu.be/abcDEF_12-x",
      `http://youtu.be/${ID}`,
      `https://evil.com/watch?v=${ID}`,
      `https://youtube.com.evil.com/watch?v=${ID}`,
      `https://user@www.youtube.com/watch?v=${ID}`,
      `https://www.youtube.com:8080/watch?v=${ID}`,
      `https://www.youtube.com/watch?v=${ID}&v=zzzzzzzzzzz`,
      `https://www.youtube.com/watch?v=${ID}x`,
      `https://www.youtube.com/watch?v=short`,
      `https://www.youtube.com/playlist?list=PLabcdefghij`,
      `https://www.youtube.com/@channel`,
      `https://youtu.be/${ID}/more`,
      `https://www.youtube.com/watch`,
      `https://${"a".repeat(2100)}.com`,
    ])
      expect(videoIdOf(link), link).toBeNull();
  });
});
