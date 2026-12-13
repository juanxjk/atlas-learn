<script lang="ts">
  import { failure, type Failure, type ImportReport } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import ImportPrompt from "./ImportPrompt.svelte";

  const api = useApi();

  let { done, topic = null }: { done: () => void; topic?: number | null } = $props();

  let json = $state("");
  let createTopics = $state(false);
  let updateExisting = $state(false);
  let report = $state<ImportReport | null>(null);
  let problem = $state<Failure | null>(null);

  async function load(event: Event) {
    const file = (event.target as HTMLInputElement).files?.[0];
    if (file) json = await file.text();
  }

  async function submit() {
    report = null;
    problem = null;
    try {
      report = await api.importContent(json, createTopics, updateExisting);
      done();
    } catch (e) {
      problem = failure(e);
    }
  }
</script>

<header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("workspace.import")}</h2></header>
<article class="panel">
  <label>{t("import.file")} <input type="file" accept=".json,application/json" onchange={load} /></label>
  <textarea class="field font-mono text-[.85rem]" bind:value={json} rows="14" spellcheck="false" placeholder={t("import.paste")}></textarea>
  <p class="text-muted">{t("import.pasteHint")}</p>
  <label><input type="checkbox" bind:checked={createTopics} /> {t("import.createTopics")}</label>
  <label><input type="checkbox" bind:checked={updateExisting} /> {t("import.update")}</label>
  <div class="actions"><button class="btn-primary" onclick={submit} disabled={!json.trim()}>{t("import.submit")}</button></div>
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

<ImportPrompt {topic} />
