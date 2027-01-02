import { describe, expect, it } from "vitest";
import type { ChallengeRun, ChallengeSummary } from "$lib/api";
import { setLocale } from "$lib/i18n.svelte";
import { formatTime, grouped, summary } from "$lib/judging";

describe("formatTime", () => {
  it("uses the decimal separator of the language", () => {
    setLocale("pt-BR");
    try {
      expect(formatTime(2345)).toBe("2,35 s");
      expect(formatTime(0)).toBe("< 0,001 ms");
    } finally {
      setLocale("en");
    }
  });

  it("picks a readable unit", () => {
    for (const [ms, text] of [
      [0, "< 0.001 ms"],
      [0.0042, "0.004 ms"],
      [2.5, "2.500 ms"],
      [12.34, "12.3 ms"],
      [999.9, "999.9 ms"],
      [1000, "1.00 s"],
      [2345, "2.35 s"],
    ] as const) {
      expect(formatTime(ms), String(ms)).toBe(text);
    }
  });
});

describe("summary", () => {
  const run = (passed: number, total: number, error: string | null = null): ChallengeRun => ({
    tests: Array(total).fill({}),
    passed,
    total_ms: 0,
    error,
    truncated: false,
    unsaved: null,
  });

  it("says solved only after every test was submitted and passed", () => {
    expect(summary(run(5, 5), true)).toEqual({ text: "Solved: all 5 tests passed", good: true });
    expect(summary(run(2, 2), false)).toEqual({ text: "All examples passed", good: true });
    expect(summary(run(4, 5), true)).toEqual({ text: "4 of 5 tests passed", good: false });
    expect(summary(run(0, 2), false)).toEqual({ text: "0 of 2 examples passed", good: false });
    expect(summary(run(0, 0), true).good).toBe(false);
    expect(summary(run(1, 3, "stopped"), true)).toEqual({ text: "Stopped", good: false });
  });
});

describe("grouped", () => {
  const item = (id: number, topic: string, difficulty: ChallengeSummary["difficulty"], solved: boolean) => ({
    id,
    title: `c${id}`,
    topic,
    difficulty,
    solved,
    tags: [],
    shipped: true,
  });
  const list = [item(1, "A", "easy", true), item(2, "A", "hard", false), item(3, "B", "easy", false)];
  const ids = (filter: Parameters<typeof grouped>[1]) =>
    grouped(list, filter).map(([topic, entries]) => [topic, entries.map((c) => c.id)]);

  it("groups by topic and filters by difficulty and solved state", () => {
    expect(ids({ difficulty: "all", unsolved: false })).toEqual([
      ["A", [1, 2]],
      ["B", [3]],
    ]);
    expect(ids({ difficulty: "easy", unsolved: false })).toEqual([
      ["A", [1]],
      ["B", [3]],
    ]);
    expect(ids({ difficulty: "easy", unsolved: true })).toEqual([["B", [3]]]);
    expect(ids({ difficulty: "medium", unsolved: false })).toEqual([]);
  });
});
