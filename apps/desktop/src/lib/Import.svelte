<script lang="ts">
  import { appApi, failure, type Failure, type ImportReport } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";

  const api = useApi();

  let { done }: { done: () => void } = $props();

  let json = $state("");
  let createTopics = $state(false);
  let updateExisting = $state(false);
  let report = $state<ImportReport | null>(null);
  let problem = $state<Failure | null>(null);
  let prompts = $state([
    { title: "import.agentPrompt" as Key, text: "", copied: false },
    { title: "import.challengePrompt" as Key, text: "", copied: false },
  ]);

  appApi.importPrompt({ scope: "all" }).then((v) => (prompts[0].text = v));
  appApi.importPrompt({ scope: "challenges" }).then((v) => (prompts[1].text = v));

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

  async function copy(prompt: { text: string; copied: boolean }) {
    await navigator.clipboard.writeText(prompt.text);
    prompt.copied = true;
  }
</script>

<header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("workspace.import")}</h2></header>
<article class="panel">
  <label>{t("import.file")} <input type="file" accept=".json,application/json" onchange={load} /></label>
  <textarea class="field font-mono text-[.85rem]" bind:value={json} rows="14" spellcheck="false" placeholder={t("import.paste")}></textarea>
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

{#each prompts as prompt (prompt.title)}
  <article class="panel">
    <details>
      <summary>{t(prompt.title)}</summary>
      <pre>{prompt.text}</pre>
    </details>
    <div class="actions">
      <button class="btn" aria-label={t("import.copyLabel", { title: t(prompt.title) })} onclick={() => copy(prompt)}>{prompt.copied ? t("import.copied") : t("import.copy")}</button>
    </div>
  </article>
{/each}
