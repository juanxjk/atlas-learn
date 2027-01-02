<script lang="ts">
  import Save from "@lucide/svelte/icons/save";
  import { onDestroy, onMount, tick } from "svelte";
  import type { Language, Outcome } from "../api";
  import { t } from "../i18n.svelte";
  import { createRunSession } from "./runSession.svelte";
  import SaveScript from "./SaveScript.svelte";
  import { scratch, STARTER } from "../scratch.svelte";
  import CodeWorkbench from "./CodeWorkbench.svelte";
  import RunOutput from "./RunOutput.svelte";

  let {
    saved,
    incoming = null,
    taken,
  }: {
    /** Called after code is saved into a topic. */
    saved: () => void;
    /** Code from a block of a note to put in the editor, once it is there; `taken` says it was. */
    incoming?: { language: Language; text: string } | null;
    taken?: () => void;
  } = $props();

  let saving = $state(false);
  let savedTo = $state("");
  const session = createRunSession();
  let outcome = $state<Outcome | null>(null);

  async function run() {
    if (session.running) return;
    outcome =
      (await session.script(scratch.language, scratch.source[scratch.language], () => (outcome = null))) ?? null;
  }

  // Code from a note goes into the editor of its language once that editor is there, in one change that Undo takes
  // back. It replaces the text without asking only when nothing of the user's would be lost: no text, the starting
  // text or the same code. Nothing runs.
  // svelte-ignore state_referenced_locally
  let pending = incoming;
  if (pending) scratch.language = pending.language;
  // Taken at once: leaving before the editor is there must not bring old code back on a later visit.
  onMount(() => {
    if (pending) taken?.();
  });
  let workbench: CodeWorkbench | undefined = $state();
  /** The code waiting for a yes, because the editor holds text of the user's. */
  let asking = $state<string | null>(null);
  let confirm = $state<HTMLElement>();
  const lines = (text: string) => text.replace(/\r\n/g, "\n");

  async function arrived() {
    const code = pending;
    pending = null;
    if (!code || !workbench) return;
    const now = lines(workbench.getText());
    if (now === lines(code.text)) return;
    if (now.trim() === "" || now === lines(STARTER[code.language])) {
      put(code.text);
      return;
    }
    asking = code.text;
    await tick();
    confirm?.querySelector<HTMLElement>("[data-cancel]")?.focus();
  }

  // Text from a note can be had again, so closing the app does not ask about it until it is edited.
  function put(text: string) {
    if (workbench?.replaceText(text)) scratch.clean[scratch.language] = text;
  }

  function answer(replace: boolean) {
    const text = asking;
    asking = null;
    if (replace && text !== null) put(text);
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
      <button class="btn" onclick={() => ((saving = true), (savedTo = ""))}>
        <Save size={15} />
        {t("scratch.saveToTopic")}
      </button>
    </div>
  </header>
  <p class="text-muted">
    {t("scratch.intro")}
  </p>
  <div class="scratch grid grid-cols-[repeat(auto-fit,minmax(min(30rem,100%),1fr))] items-stretch gap-4">
    <article class="panel m-0 flex flex-col">
      {#if asking !== null}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div
          class="mb-2.5 rounded-lg border border-bad px-3 py-2"
          role="alertdialog"
          aria-label={t("noteCode.replaceLabel")}
          tabindex="-1"
          bind:this={confirm}
          onkeydown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              answer(false);
            }
          }}
        >
          <p class="mt-0 mb-2">{t("noteCode.replaceAsk")}</p>
          <div class="flex gap-2">
            <button class="btn" data-cancel onclick={() => answer(false)}>{t("common.cancel")}</button>
            <button class="btn-primary" data-replace onclick={() => answer(true)}>{t("examples.replace")}</button>
          </div>
        </div>
      {/if}
      {#key scratch.language}
        <CodeWorkbench
          bind:this={workbench}
          ready={arrived}
          initial={scratch.source[scratch.language]}
          language={scratch.language}
          change={(text) => (scratch.source[scratch.language] = text)}
          {session}
          {run}
          examples={{
            starter: STARTER[scratch.language],
            replaced: (text) => (scratch.clean[scratch.language] = text),
          }}
        >
          {#snippet lead()}
            <label>
              {t("scratch.language")}
              <select
                id="scratch-language"
                class="select-field ml-1.5"
                bind:value={scratch.language}
                disabled={session.slow || asking !== null}
                onchange={refocus}
              >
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
    saved={(path, language, source, left) => {
      if (!left) saving = false;
      scratch.clean[language] = source;
      savedTo = path;
      saved();
    }}
  />
{/if}
