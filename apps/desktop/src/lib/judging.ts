// Wording and filtering for the challenges screens.
import type { ChallengeRun, ChallengeSummary, Difficulty, TestStatus } from "./api";

/** A measured time, in a unit that keeps it readable. */
export function formatTime(ms: number): string {
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)} s`;
  if (ms >= 10) return `${ms.toFixed(1)} ms`;
  // Anything quicker than a microsecond is below what is worth showing.
  return ms < 0.001 ? "< 0.001 ms" : `${ms.toFixed(3)} ms`;
}

export const statusText: Record<TestStatus, string> = {
  passed: "Passed",
  failed: "Wrong answer",
  error: "Error",
  timed_out: "Too slow",
  not_run: "Not run",
};

/** The headline over the results. `submitted` means every test was tried. */
export function summary(run: ChallengeRun, submitted: boolean): { text: string; good: boolean } {
  if (run.error === "stopped") return { text: "Stopped", good: false };
  const total = run.tests.length;
  const good = total > 0 && run.passed === total;
  if (good) return { text: submitted ? `Solved: all ${total} tests passed` : "All examples passed", good };
  return { text: `${run.passed} of ${total} ${submitted ? "tests" : "examples"} passed`, good };
}

export type Filter = { difficulty: Difficulty | "all"; unsolved: boolean };

/** Challenges that pass the filter, grouped by topic in the order given. */
export function grouped(list: ChallengeSummary[], filter: Filter): [string, ChallengeSummary[]][] {
  const groups = new Map<string, ChallengeSummary[]>();
  for (const challenge of list) {
    if (filter.difficulty !== "all" && challenge.difficulty !== filter.difficulty) continue;
    if (filter.unsolved && challenge.solved) continue;
    groups.set(challenge.topic, [...(groups.get(challenge.topic) ?? []), challenge]);
  }
  return [...groups];
}
