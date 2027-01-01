// Wording and filtering for the challenges screens.
import { formatNumber, t } from "./i18n.svelte";
import type { Key } from "./i18n/en";
import type { ChallengeRun, ChallengeSummary, Difficulty, TestStatus } from "./api";

/** A measured time, in a unit that keeps it readable. */
export function formatTime(ms: number): string {
  if (ms >= 1000) return `${formatNumber(ms / 1000, 2)} s`;
  if (ms >= 10) return `${formatNumber(ms, 1)} ms`;
  // Anything quicker than a microsecond is below what is worth showing.
  return ms < 0.001 ? `< ${formatNumber(0.001, 3)} ms` : `${formatNumber(ms, 3)} ms`;
}

export const statusText = (status: TestStatus): string => t(`judging.${status}` as Key);

/** The name of a difficulty, as the reader sees it. */
export const difficultyText = (difficulty: Difficulty | "all"): string => t(`difficulty.${difficulty}` as Key);

/** The headline over the results. `submitted` means every test was tried. */
export function summary(run: ChallengeRun, submitted: boolean): { text: string; good: boolean } {
  if (run.error === "stopped") return { text: t("judging.stopped"), good: false };
  const total = run.tests.length;
  const good = total > 0 && run.passed === total;
  if (good) return { text: submitted ? t("judging.solved", { count: total }) : t("judging.examplesPassed"), good };
  return {
    text: t(submitted ? "judging.partialTests" : "judging.partialExamples", { passed: run.passed, total }),
    good,
  };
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
