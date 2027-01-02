// @vitest-environment jsdom
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChallengeSummary } from "$lib/api";

const api = { challenges: vi.fn(async (): Promise<ChallengeSummary[]> => []) };
vi.mock("$lib/context", () => ({ useApi: () => api }));

import Challenges from "$lib/challenges/Challenges.svelte";
import { outside } from "$lib/outside.svelte";

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const mounted: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const m of mounted.splice(0)) unmount(m);
  document.body.innerHTML = "";
});

describe("challenges page", () => {
  it("offers new challenges from AI, and shows those an agent adds while it is open", async () => {
    const target = document.body.appendChild(document.createElement("div"));
    const importNew = vi.fn();
    mounted.push(mount(Challenges, { target, props: { open: () => {}, added: () => {}, importNew } }));
    await settle();
    [...target.querySelectorAll("button")]
      .find((b) => b.textContent!.trim() === "New coding challenges from AI")!
      .click();
    expect(importNew).toHaveBeenCalledTimes(1);

    api.challenges.mockResolvedValue([
      { id: 1, title: "From the agent", difficulty: "easy", tags: [], topic: "Code", solved: false, shipped: false },
    ]);
    outside.count += 1;
    flushSync();
    await settle();
    flushSync();
    expect(target.textContent).toContain("From the agent");
    expect(target.textContent).toContain("imported");
  });

  it("clears the error of a failed read once a later read works", async () => {
    api.challenges.mockRejectedValueOnce({ message: "the database is busy" });
    const target = document.body.appendChild(document.createElement("div"));
    mounted.push(mount(Challenges, { target, props: { open: () => {}, added: () => {}, importNew: () => {} } }));
    await settle();
    flushSync();
    expect(target.querySelector("[role=alert]")?.textContent).toContain("busy");
    outside.count += 1;
    flushSync();
    await settle();
    flushSync();
    expect(target.querySelector("[role=alert]")).toBeNull();
  });
});
