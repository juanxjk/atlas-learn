<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { failure, type Failure, type Language } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import { flatten, type Entry } from "../topics/tree";

  const api = useApi();

  let {
    language,
    source,
    close,
    saved,
  }: {
    language: Language;
    source: string;
    close: () => void;
    saved: (path: string, language: Language, source: string, left: boolean) => void;
  } = $props();

  // A save can finish after the dialog was dismissed, with another one open in its place.
  let left = false;
  onDestroy(() => (left = true));

  let topics = $state<Entry[] | null>(null);
  let topic = $state<number>();
  let title = $state("");
  // svelte-ignore state_referenced_locally
  let name = $state(language === "lua" ? "script.lua" : "script.js");
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  let dialog: HTMLDialogElement;

  onMount(() => {
    dialog.showModal();
    api.topics().then(
      (v) => {
        topics = flatten(v);
        topic = topics[0]?.id;
      },
      (e) => (problem = failure(e)),
    );
  });

  async function save(event: Event) {
    event.preventDefault();
    if (busy || topic === undefined) return;
    busy = true;
    problem = null;
    try {
      // Taken now: the dialog can be dismissed and the text edited before the write is done.
      const written = { language, source };
      const files = [{ name, content: written.source }];
      await api.createCode(topic, { type: "code", title, description: "", tags: [], files });
      saved(topics!.find((e) => e.id === topic)!.path, written.language, written.source, left);
    } catch (e) {
      problem = failure(e);
      busy = false;
    }
  }
</script>

<dialog
  class="w-[min(26rem,90vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={close}
  aria-labelledby="save-script-title"
>
  <form onsubmit={save}>
    <h3 class="mt-0" id="save-script-title">{t("scratch.saveToTopic")}</h3>
    {#if topics && !topics.length}
      <p>{t("scratch.noTopic")}</p>
    {:else}
      <label>
        {t("scratch.topic")}
        <select class="select-field mt-1 block w-full" bind:value={topic}>
          {#each topics ?? [] as entry (entry.id)}
            <option value={entry.id}>{entry.path}</option>
          {/each}
        </select>
      </label>
      <label>{t("code.title")} <input class="field" type="text" bind:value={title} /></label>
      <label>
        {t("code.fileName")}
        <input class="field" type="text" bind:value={name} spellcheck="false" autocapitalize="off" autocorrect="off" />
      </label>
    {/if}
    {#if problem}
      <div role="alert">
        <p class="text-bad">{problem.message}</p>
        <ul class="text-bad text-[.85rem]">
          {#each problem.details as line}<li>{line}</li>{/each}
        </ul>
      </div>
    {/if}
    <div class="actions">
      <button class="btn" type="button" onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class="btn-primary" disabled={busy || topic === undefined}>{t("common.save")}</button>
    </div>
  </form>
</dialog>
