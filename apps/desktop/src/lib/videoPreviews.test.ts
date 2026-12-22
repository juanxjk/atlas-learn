import { describe, expect, it, vi } from "vitest";
import { forgetPreviews, parsePreviews, previewOf } from "./videoPreviews.svelte";

describe("video previews", () => {
  it("are on unless the stored value says off", () => {
    expect(parsePreviews(null)).toBe(true);
    expect(parsePreviews("on")).toBe(true);
    expect(parsePreviews("junk")).toBe(true);
    expect(parsePreviews("off")).toBe(false);
  });

  it("ask at most three at a time and one time for each video", async () => {
    forgetPreviews();
    let running = 0;
    let most = 0;
    const ask = vi.fn(async (id: string) => {
      running++;
      most = Math.max(most, running);
      await new Promise((r) => setTimeout(r, 5));
      running--;
      return { title: id, thumbnail: null };
    });
    const ids = ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", "ddddddddddd", "eeeeeeeeeee"];
    const found = await Promise.all([...ids, ...ids].map((id) => previewOf(id, () => ask(id))));
    expect(found.map((f) => f?.title)).toEqual([...ids, ...ids]);
    expect(ask).toHaveBeenCalledTimes(5);
    expect(most).toBe(3);
  });

  it("give null for a failure, and keep it", async () => {
    forgetPreviews();
    const ask = vi.fn().mockRejectedValue(new Error("offline"));
    expect(await previewOf("fffffffffff", ask)).toBeNull();
    expect(await previewOf("fffffffffff", ask)).toBeNull();
    expect(ask).toHaveBeenCalledTimes(1);
  });
});
