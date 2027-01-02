import { describe, expect, it, vi } from "vitest";
import { forgetPreviews, parsePreviews, previewOf, setPreviews } from "$lib/video/videoPreviews.svelte";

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

  it("give null for a failure, and ask again the next time", async () => {
    forgetPreviews();
    const ask = vi
      .fn()
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValueOnce({ title: "back", thumbnail: null });
    expect(await previewOf("fffffffffff", ask)).toBeNull();
    expect((await previewOf("fffffffffff", ask))?.title).toBe("back");
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("send nothing that was still waiting when previews are turned off", async () => {
    forgetPreviews();
    setPreviews(true);
    const ask = vi.fn(async (id: string) => {
      await new Promise((r) => setTimeout(r, 5));
      return { title: id, thumbnail: null };
    });
    const ids = ["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", "ddddddddddd", "eeeeeeeeeee"];
    const all = ids.map((id) => previewOf(id, () => ask(id)));
    setPreviews(false);
    const found = await Promise.all(all);
    // The three already sent finish; the two waiting are dropped and forgotten.
    expect(ask).toHaveBeenCalledTimes(3);
    expect(found.map((f) => f?.title ?? null)).toEqual(["aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", null, null]);
    setPreviews(true);
    expect((await previewOf("ddddddddddd", () => ask("ddddddddddd")))?.title).toBe("ddddddddddd");
  });

  it("keep only the latest sixty", async () => {
    forgetPreviews();
    setPreviews(true);
    const ask = vi.fn(async () => ({ title: "t", thumbnail: null }));
    for (let i = 0; i < 70; i++) await previewOf(`k${i}`, ask);
    expect(ask).toHaveBeenCalledTimes(70);
    await previewOf("k69", ask);
    expect(ask).toHaveBeenCalledTimes(70);
    await previewOf("k0", ask);
    expect(ask).toHaveBeenCalledTimes(71);
  });
});
