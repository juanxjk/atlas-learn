<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import { onDestroy } from "svelte";
  import { failure, runnerApi, type Outcome } from "./api";
  import { scratch } from "./scratch.svelte";
  import ScriptEditor from "./ScriptEditor.svelte";

  let running = $state(false);
  let outcome = $state<Outcome | null>(null);
  let error = $state("");

  async function run() {
    if (running) return;
    running = true;
    outcome = null;
    error = "";
    try {
      outcome = await runnerApi.run(scratch.language, scratch.source[scratch.language]);
    } catch (e) {
      error = failure(e).message;
    }
    running = false;
  }

  const stop = () => runnerApi.stop();

  // Leaving the screen does not leave a script behind.
  onDestroy(() => {
    if (running) stop();
  });
</script>

<div class="scratch-page">
<header class="flex flex-wrap items-center justify-between gap-4"><h2>Scratchpad</h2></header>
<p class="text-muted">
  Runs on your computer with no access to files or the network, and stops after 5 seconds. This is not
  a full sandbox: only run code you understand.
</p>
<div class="scratch">
<article class="panel">
  <div class="runbar">
    <label>
      Language
      <select class="select-field" bind:value={scratch.language} disabled={running}>
        <option value="lua">Lua</option>
        <option value="javascript">JavaScript</option>
      </select>
    </label>
    <div class="actions">
      <button class="btn" onclick={stop} disabled={!running}><Square size={15} /> Stop</button>
      <button class="btn-primary" onclick={run} disabled={running} title="Run (Cmd or Ctrl + Enter)">
        <Play size={15} /> {running ? "Running…" : "Run"}
      </button>
    </div>
  </div>
  {#key scratch.language}
    <ScriptEditor
      initial={scratch.source[scratch.language]}
      language={scratch.language}
      change={(text) => (scratch.source[scratch.language] = text)}
      {run}
    />
  {/key}
</article>

<section class="panel" aria-live="polite">
  <small>Output</small>
  {#if outcome?.output}<pre class="output">{outcome.output}</pre>{/if}
  {#if outcome?.truncated}<p class="text-muted">The output was cut at its limit.</p>{/if}
  {#if outcome?.error}<pre class="output text-bad">{outcome.error}</pre>{/if}
  {#if error}<p class="text-bad">{error}</p>{/if}
  {#if outcome && !outcome.output && !outcome.error}<p class="text-muted">The script printed nothing.</p>{/if}
</section>
</div>
</div>
