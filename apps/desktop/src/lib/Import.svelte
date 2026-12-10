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
  let prompts = $state([
    { title: "Prompt for your AI agent", text: "", copied: false },
    { title: "Prompt for coding challenges", text: "", copied: false },
  ]);

  api.agentPrompt().then((v) => (prompts[0].text = v));
  api.challengePrompt().then((v) => (prompts[1].text = v));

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

<header class="flex flex-wrap items-center justify-between gap-4"><h2>Import</h2></header>
<article class="panel">
  <label>File <input type="file" accept=".json,application/json" onchange={load} /></label>
  <textarea class="field font-mono text-[.85rem]" bind:value={json} rows="14" spellcheck="false" placeholder="…or paste JSON here"></textarea>
  <label><input type="checkbox" bind:checked={createTopics} /> Create missing topics</label>
  <label><input type="checkbox" bind:checked={updateExisting} /> Update items that have the same key</label>
  <div class="actions"><button class="btn-primary" onclick={submit} disabled={!json.trim()}>Import</button></div>
  {#if report}
    <p class="text-good">
      Added {report.added}, updated {report.updated}, unchanged {report.unchanged}.
      {#if report.duplicates}{report.duplicates} added items repeat existing content.{/if}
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
      <summary>{prompt.title}</summary>
      <pre>{prompt.text}</pre>
    </details>
    <div class="actions">
      <button class="btn" aria-label="Copy: {prompt.title}" onclick={() => copy(prompt)}>{prompt.copied ? "Copied" : "Copy"}</button>
    </div>
  </article>
{/each}
