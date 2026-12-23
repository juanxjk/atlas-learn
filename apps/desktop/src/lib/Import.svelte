<script lang="ts">
  import { failure, type Failure, type ImportReport, type Topic } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { readImportFile } from "./importFile";
  import ImportPrompt from "./ImportPrompt.svelte";

  const api = useApi();

  let { done, topic = null, topics = [] }: { done: () => void; topic?: number | null; topics?: Topic[] } = $props();

  let json = $state("");
  let createTopics = $state(false);
  let updateExisting = $state(false);
  let report = $state<ImportReport | null>(null);
  let problem = $state<Failure | null>(null);

  let busy = $state(false);
  let fileProblem = $state<Key | null>(null);
  /** Counts what was put in the box, so a file that is slow to read never replaces something newer. */
  let input = 0;

  async function load(event: Event) {
    const field = event.target as HTMLInputElement;
    const file = field.files?.[0];
    // Cleared, so choosing the same file again (after fixing it) reads it again.
    field.value = "";
    if (!file) return;
    const mine = ++input;
    fileProblem = null;
    const read = await readImportFile(file);
    if (mine !== input) return;
    if ("text" in read) {
      json = read.text;
      report = null;
      problem = null;
    } else fileProblem = read.problem;
  }

  function typed() {
    input++;
    fileProblem = null;
  }

  async function submit() {
    if (busy) return;
    busy = true;
    report = null;
    problem = null;
    fileProblem = null;
    const sent = json;
    try {
      report = await api.importContent(sent, createTopics, updateExisting);
      // Text typed meanwhile is not what was imported, so it stays.
      if (json === sent) json = "";
      done();
    } catch (e) {
      problem = failure(e);
    }
    busy = false;
  }
</script>

<header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("workspace.import")}</h2></header>
<ImportPrompt {topic} {topics} />

<article class="panel">
  <h3 class="mt-0">{t("import.step2")}</h3>
  <label>{t("import.file")} <input type="file" accept=".json,application/json" onchange={load} /></label>
  <textarea class="field font-mono text-[.85rem]" bind:value={json} oninput={typed} rows="14" spellcheck="false" placeholder={t("import.paste")}></textarea>
  <p class="text-muted">{t("import.pasteHint")}</p>
  <label><input type="checkbox" bind:checked={createTopics} /> {t("import.createTopics")}</label>
  <label><input type="checkbox" bind:checked={updateExisting} /> {t("import.update")}</label>
  <div class="actions"><button class="btn-primary" onclick={submit} disabled={busy || !json.trim()}>{t("import.submit")}</button></div>
  {#if fileProblem}<p class="text-bad" role="alert">{t(fileProblem)}</p>{/if}
  {#if report}
    <p class="text-good">
      {t("import.report", { added: report.added, updated: report.updated, unchanged: report.unchanged })}
      {#if report.duplicates}{t("import.duplicates", { count: report.duplicates })}{/if}
    </p>
  {/if}
  {#if problem}
    <p class="text-bad">{problem.message}</p>
    <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
  {/if}
</article>
