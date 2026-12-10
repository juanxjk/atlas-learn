import { describe, expect, it } from "vitest";
import { Cancelled, createQueue } from "./queue";

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("createQueue", () => {
  it("runs one job at a time, in order", async () => {
    const enqueue = createQueue();
    const log: string[] = [];
    let running = 0;
    const job = (name: string) => async () => {
      running += 1;
      expect(running).toBe(1);
      log.push(`start ${name}`);
      await tick();
      log.push(`end ${name}`);
      running -= 1;
      return name;
    };
    const results = await Promise.all(["a", "b", "c"].map((n) => enqueue(job(n)).done));
    expect(results).toEqual(["a", "b", "c"]);
    expect(log).toEqual(["start a", "end a", "start b", "end b", "start c", "end c"]);
  });

  it("never runs a job cancelled before its turn", async () => {
    const enqueue = createQueue();
    let ran = false;
    const first = enqueue(async () => tick());
    const second = enqueue(async () => {
      ran = true;
    });
    second.cancel();
    await first.done;
    await expect(second.done).rejects.toBeInstanceOf(Cancelled);
    expect(ran).toBe(false);
  });

  it("goes on after a job fails", async () => {
    const enqueue = createQueue();
    const bad = enqueue(async () => {
      throw new Error("broken scene");
    });
    const good = enqueue(async () => "fine");
    await expect(bad.done).rejects.toThrow("broken scene");
    await expect(good.done).resolves.toBe("fine");
  });
});
