<script lang="ts">
  import Save from "@lucide/svelte/icons/save";
  import { onDestroy } from "svelte";
  import type { Outcome } from "./api";
  import { t } from "./i18n.svelte";
  import { createRunSession } from "./runSession.svelte";
  import SaveScript from "./SaveScript.svelte";
  import { scratch, STARTER } from "./scratch.svelte";
  import CodeWorkbench from "./CodeWorkbench.svelte";
  import RunOutput from "./RunOutput.svelte";

  /** Called after code is saved into a topic. */
  let { saved }: { saved: () => void } = $props();

  let saving = $state(false);
  let savedTo = $state("");
  const session = createRunSession();
  let outcome = $state<Outcome | null>(null);

  async function run() {
    if (session.running) return;
    outcome = null;
    outcome = (await session.script(scratch.language, scratch.source[scratch.language])) ?? null;
  }

  // Changing the language rebuilds the editor and its toolbar, so the choice gets the focus back.
  const refocus = () => setTimeout(() => document.getElementById("scratch-language")?.focus(), 0);

  // Leaving the screen does not leave a script behind.
  onDestroy(() => session.dispose());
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
  {#key scratch.language}
    <CodeWorkbench
      initial={scratch.source[scratch.language]}
      language={scratch.language}
      change={(text) => (scratch.source[scratch.language] = text)}
      {session}
      {run}
      examples={{ starter: STARTER[scratch.language] }}
    >
      {#snippet lead()}
        <label>
          {t("scratch.language")}
          <select id="scratch-language" class="select-field ml-1.5" bind:value={scratch.language} disabled={session.running} onchange={refocus}>
            <option value="lua">Lua</option>
            <option value="javascript">JavaScript</option>
          </select>
        </label>
      {/snippet}
    </CodeWorkbench>
  {/key}
</article>

<RunOutput {outcome} error={session.error} />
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
