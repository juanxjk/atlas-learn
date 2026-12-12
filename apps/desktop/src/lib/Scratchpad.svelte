<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import Save from "@lucide/svelte/icons/save";
  import Square from "@lucide/svelte/icons/square";
  import { onDestroy } from "svelte";
  import { failure, runnerApi, type Outcome } from "./api";
  import { t } from "./i18n.svelte";
  import SaveScript from "./SaveScript.svelte";
  import { scratch } from "./scratch.svelte";
  import ScriptEditor from "./ScriptEditor.svelte";

  /** Called after code is saved into a topic. */
  let { saved }: { saved: () => void } = $props();

  let saving = $state(false);
  let savedTo = $state("");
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
<header class="flex flex-wrap items-center justify-between gap-4">
  <h2>{t("workspace.scratchpad")}</h2>
  <div class="flex flex-wrap items-center gap-3">
    <span class="text-good text-[.85rem]" role="status">{savedTo && t("scratch.savedTo", { path: savedTo })}</span>
    <button class="btn" onclick={() => ((saving = true), (savedTo = ""))}><Save size={15} /> {t("scratch.saveToTopic")}</button>
  </div>
</header>
<p class="text-muted">
  {t("scratch.intro")}
</p>
<div class="scratch grid grid-cols-[repeat(auto-fit,minmax(min(30rem,100%),1fr))] items-stretch gap-4">
<article class="panel m-0 flex flex-col">
  <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2">
    <label>
      {t("scratch.language")}
      <select class="select-field ml-1.5" bind:value={scratch.language} disabled={running}>
        <option value="lua">Lua</option>
        <option value="javascript">JavaScript</option>
      </select>
    </label>
    <div class="flex items-center justify-end gap-2">
      <button class="btn" onclick={stop} disabled={!running}><Square size={15} /> {t("scratch.stop")}</button>
      <button class="btn-primary" onclick={run} disabled={running} title={t("scratch.runTitle")}>
        <Play size={15} /> {running ? t("scratch.running") : t("scratch.run")}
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

<section class="panel m-0 flex flex-col" aria-live="polite">
  <small>{t("scratch.output")}</small>
  {#if outcome?.output}<pre class="my-2 max-h-[calc(100vh-19rem)] overflow-auto whitespace-pre-wrap font-mono text-[.85rem]">{outcome.output}</pre>{/if}
  {#if outcome?.truncated}<p class="text-muted">{t("scratch.truncated")}</p>{/if}
  {#if outcome?.error}<pre class="my-2 max-h-[calc(100vh-19rem)] overflow-auto whitespace-pre-wrap font-mono text-[.85rem] text-bad">{outcome.error}</pre>{/if}
  {#if error}<p class="text-bad">{error}</p>{/if}
  {#if outcome && !outcome.output && !outcome.error}<p class="text-muted">{t("scratch.nothing")}</p>{/if}
</section>
</div>
</div>

{#if saving}
  <SaveScript
    language={scratch.language}
    source={scratch.source[scratch.language]}
    close={() => (saving = false)}
    saved={(path) => {
      saving = false;
      savedTo = path;
      saved();
    }}
  />
{/if}
