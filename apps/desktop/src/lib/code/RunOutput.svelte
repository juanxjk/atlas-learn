<script lang="ts">
  import type { Outcome } from "../api";
  import { t } from "../i18n.svelte";

  /** The outcome of a run, with the runner's own messages already translated, and the text of a refused run. */
  let { outcome, error = "", title }: { outcome: Outcome | null; error?: string; title?: string } = $props();

  // A screen reader hears one short line, not the whole output, which may be long.
  let announced = $derived(error ? error : outcome ? (outcome.error ? t("run.failed") : t("run.finished")) : "");
</script>

<section class="panel m-0 flex flex-col" aria-label={title ?? t("scratch.output")}>
  <small>{title ?? t("scratch.output")}</small>
  <span class="sr-only" role="status">{announced}</span>
  {#if outcome?.output}<pre
      class="my-2 max-h-[calc(100vh-19rem)] overflow-auto whitespace-pre-wrap font-mono text-[.85rem]">{outcome.output}</pre>{/if}
  {#if outcome?.truncated}<p class="text-muted">{t("scratch.truncated")}</p>{/if}
  {#if outcome?.error}<pre
      class="my-2 max-h-[calc(100vh-19rem)] overflow-auto whitespace-pre-wrap font-mono text-[.85rem] text-bad">{outcome.error}</pre>{/if}
  {#if error}<p class="text-bad">{error}</p>{/if}
  {#if outcome && !outcome.output && !outcome.error}<p class="text-muted">{t("scratch.nothing")}</p>{/if}
</section>
