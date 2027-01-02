import type { Figures } from "../api";
import { formatDate, t } from "../i18n.svelte";

/** The counts of a profile, in the order shown. */
export const counts = (figures: Figures) => [
  { label: t("figures.topics"), value: figures.topics },
  { label: t("figures.notes"), value: figures.notes },
  { label: t("figures.cards"), value: figures.cards },
  { label: t("figures.questions"), value: figures.questions },
];

/** `at` is in seconds, as the backend stores it. */
export function lastStudied(at: number | null) {
  if (at === null) return t("figures.never");
  return t("figures.last", { date: formatDate(at * 1000, { dateStyle: "medium" }) });
}
