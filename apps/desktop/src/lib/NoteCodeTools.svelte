<script lang="ts">
  // The tools under one code block of a note. Mounted by `noteCode.svelte.ts` after each render, so it holds no state
  // of its own: the run, its output and the tick are read from `code`, by block.
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import { tick } from "svelte";
  import ConsentGate from "./ConsentGate.svelte";
  import { t } from "./i18n.svelte";
  import type { CodeBlock } from "./markdown";
  import { hasHiddenCharacters } from "./noteConsent.svelte";
  import { languageName, runBlocked, type NoteCode, type NoteRef } from "./noteCode.svelte";
  import RunOutput from "./RunOutput.svelte";

  let { code, note, block }: { code: NoteCode; note: NoteRef; block: CodeBlock } = $props();
  const id = $props.id();
  let root: HTMLDivElement;

  let view = $derived(code.view(note, block));
  let name = $derived(languageName(block));
  let label = $derived(name ? t("noteCode.tools", { language: name }) : t("noteCode.toolsPlain"));
  let blocked = $derived(runBlocked(block));
  let runOff = $derived(!view.running && (view.busy || !!blocked));
  // Read once: the text of a block never changes under its tools, a new text is a new block.
  // svelte-ignore state_referenced_locally
  const hidden = hasHiddenCharacters(block.text);

  async function press() {
    if (view.running) return code.stop();
    if (runOff) return;
    if ((await code.run(note, block)) === "gated") {
      await tick();
      root.querySelector<HTMLElement>("input[type=checkbox]")?.focus();
    }
  }
</script>

<div bind:this={root} class="note-code">
  <div class="note-code-bar" role="group" aria-label={label}>
    {#if block.run}
      <button
        class="btn-sm"
        data-part="run"
        aria-disabled={runOff ? "true" : undefined}
        aria-describedby={blocked ? `${id}-why` : undefined}
        onclick={press}
      >
        {#if view.running}<Square size={14} /> {t("scratch.stop")}{:else}<Play size={14} /> {t("scratch.run")}{/if}
      </button>
    {/if}
    {#if blocked}<span id="{id}-why" class="text-muted text-[.8rem]">{blocked}</span>{/if}
  </div>
  {#if view.gate}
    <ConsentGate
      heading={t("noteCode.consentHeading")}
      body={t("noteCode.consentBody")}
      label={t("noteCode.accept")}
      warning={hidden ? t("noteCode.hidden") : ""}
      accepted={view.ticked}
      accept={(value) => code.read(note, block, value)}
      focus
    />
  {/if}
  {#if view.result}
    <RunOutput outcome={view.result.outcome} error={view.result.error} title={t("noteCode.output", { language: name ?? "" })} />
  {/if}
</div>
