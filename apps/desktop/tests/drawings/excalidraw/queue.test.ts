import { afterEach, describe, expect, it, vi } from "vitest";
import { Cancelled, createQueue, JOB_TIMEOUT_MS, TimedOut } from "$lib/drawings/excalidraw/queue";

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

  describe("with a stuck job", () => {
    afterEach(() => {
      vi.useRealTimers();
    });

    it("gives up on it after the timeout and runs the next one", async () => {
      vi.useFakeTimers();
      const enqueue = createQueue();
      const stuck = enqueue(() => new Promise<string>(() => {}));
      const stuckFailed = expect(stuck.done).rejects.toBeInstanceOf(TimedOut);
      let started = false;
      const next = enqueue(async () => {
        started = true;
        return "drawn";
      });
      await vi.advanceTimersByTimeAsync(JOB_TIMEOUT_MS - 1);
      expect(started).toBe(false);
      await vi.advanceTimersByTimeAsync(1);
      await stuckFailed;
      await expect(next.done).resolves.toBe("drawn");
    });

    it("counts time from when a job starts, not from when it was queued", async () => {
      vi.useFakeTimers();
      const enqueue = createQueue();
      const slow = enqueue(() => new Promise<string>((r) => setTimeout(() => r("slow"), JOB_TIMEOUT_MS - 1000)));
      const second = enqueue(() => new Promise<string>((r) => setTimeout(() => r("second"), JOB_TIMEOUT_MS - 1000)));
      await vi.advanceTimersByTimeAsync(2 * (JOB_TIMEOUT_MS - 1000));
      await expect(slow.done).resolves.toBe("slow");
      await expect(second.done).resolves.toBe("second");
      expect(vi.getTimerCount()).toBe(0);
    });
  });
});
