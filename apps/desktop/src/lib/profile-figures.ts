import type { Figures } from "./api";

/** The counts of a profile, in the order shown. */
export const counts = (figures: Figures) => [
  { label: "Topics", value: figures.topics },
  { label: "Notes", value: figures.notes },
  { label: "Cards", value: figures.cards },
  { label: "Questions", value: figures.questions },
];

/** `at` is in seconds, as the backend stores it. */
export function lastStudied(at: number | null) {
  if (at === null) return "Not studied yet";
  const day = new Date(at * 1000).toLocaleDateString("en", { dateStyle: "medium" });
  return `Last studied ${day}`;
}
