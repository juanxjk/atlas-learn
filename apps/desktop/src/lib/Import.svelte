<script lang="ts">
  import { failure, type Failure, type ImportReport } from "./api";
  import { useApi } from "./context";

  const api = useApi();

  let { done }: { done: () => void } = $props();

  let json = $state("");
  let createTopics = $state(false);
  let updateExisting = $state(false);
  let report = $state<ImportReport | null>(null);
  let problem = $state<Failure | null>(null);
  let prompt = $state("");
  let copied = $state(false);

  api.agentPrompt().then((v) => (prompt = v));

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

  async function copy() {
    await navigator.clipboard.writeText(prompt);
    copied = true;
  }
</script>

<header><h2>Import</h2></header>
<article class="panel">
  <label>File <input type="file" accept=".json,application/json" onchange={load} /></label>
  <textarea bind:value={json} rows="14" spellcheck="false" placeholder="…or paste JSON here"></textarea>
  <label><input type="checkbox" bind:checked={createTopics} /> Create missing topics</label>
  <label><input type="checkbox" bind:checked={updateExisting} /> Update items that have the same key</label>
  <div class="actions"><button class="primary" onclick={submit} disabled={!json.trim()}>Import</button></div>
  {#if report}
    <p class="good">
      Added {report.added}, updated {report.updated}, unchanged {report.unchanged}.
      {#if report.duplicates}{report.duplicates} added items repeat existing content.{/if}
    </p>
  {/if}
  {#if problem}
    <p class="bad">{problem.message}</p>
    <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
  {/if}
</article>

<article class="panel">
  <details>
    <summary>Prompt for your AI agent</summary>
    <pre>{prompt}</pre>
    <button onclick={copy}>{copied ? "Copied" : "Copy"}</button>
  </details>
</article>
