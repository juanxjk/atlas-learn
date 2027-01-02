<script lang="ts">
  import Plus from "@lucide/svelte/icons/plus";
  import Save from "@lucide/svelte/icons/save";
  import Trash from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import { onDestroy, onMount } from "svelte";
  import { failure, type Editable, type Failure } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import { MAX_OPTIONS, MIN_OPTIONS, emptyOption, fromDraft, toDraft } from "./itemDraft";
  import Markdown from "../markdown/Markdown.svelte";
  import { lateWrite } from "../outside.svelte";
  import TagInput from "../ui/TagInput.svelte";
  import { withTags } from "../ui/tags";
  import { leave, unsaved } from "../unsaved.svelte";

  const api = useApi();

  let {
    item,
    close,
  }: {
    /** A stored item to edit, or the topic and blank content of a new one. */
    item: { id: number; revision: number; content: Editable } | { topic: number; content: Editable };
    close: (saved: boolean) => void;
  } = $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = item;
  const initial = JSON.stringify(toDraft(start.content));
  let draft = $state(toDraft(start.content));
  let typedTag = $state("");
  const card = start.content.type === "card";
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  let form: HTMLElement;

  // The editor replaces the list, which may have been scrolled far down.
  onMount(() => form.querySelector("textarea")?.focus());

  $effect(() => {
    void unsaved.discards;
    unsaved.dirty = JSON.stringify(draft) !== initial || withTags(draft.tags, typedTag).length !== draft.tags.length;
  });
  $effect(() => () => {
    unsaved.dirty = false;
    unsaved.pending = null;
  });

  function markCorrect(id: number) {
    for (const option of draft.options) option.correct = option.id === id;
  }

  // A save can finish after the editor was left: it then has nothing to close or to mark saved.
  let left = false;
  onDestroy(() => (left = true));

  async function save() {
    // A second press while the first is saving must not make a second item.
    if (busy) return;
    busy = true;
    problem = null;
    draft.tags = withTags(draft.tags, typedTag);
    typedTag = "";
    try {
      const content = fromDraft(draft, start.content);
      if ("topic" in start) await api.createItem(start.topic, content);
      else await api.updateItem(start.id, start.revision, content);
      if (left) return lateWrite();
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      problem = failure(e);
    }
    busy = false;
  }
</script>

<article class="panel" bind:this={form}>
  <h3>
    {t(
      "topic" in start
        ? card
          ? "browse.newCard"
          : "browse.newQuestion"
        : card
          ? "item.editCard"
          : "item.editQuestion",
    )}
  </h3>
  <p class="text-muted text-[.8rem]">{t("topic" in start ? "item.newHint" : "item.hint")}</p>
  {#if card}
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
      <label>
        {t("item.front")}
        <textarea class="field font-mono text-[.85rem]" rows="5" readonly={busy} bind:value={draft.front}></textarea>
      </label>
      <section
        class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3"
        aria-label={t("item.frontPreview")}
      >
        <Markdown source={draft.front} />
      </section>
    </div>
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
      <label>
        {t("item.back")}
        <textarea class="field font-mono text-[.85rem]" rows="5" readonly={busy} bind:value={draft.back}></textarea>
      </label>
      <section
        class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3"
        aria-label={t("item.backPreview")}
      >
        <Markdown source={draft.back} />
      </section>
    </div>
  {:else}
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
      <label>
        {t("item.question")}
        <textarea class="field font-mono text-[.85rem]" rows="5" readonly={busy} bind:value={draft.prompt}></textarea>
      </label>
      <section
        class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3"
        aria-label={t("item.questionPreview")}
      >
        <Markdown source={draft.prompt} />
      </section>
    </div>
    {#each draft.options as option, i (option.id)}
      <fieldset
        class={[
          "my-3 min-w-0 rounded-md px-3 pb-2.5 pt-1",
          option.correct ? "border-2 border-good" : "border border-line",
        ]}
      >
        <legend>{t("item.option", { n: i + 1 })}</legend>
        <div class="flex items-center justify-between gap-2">
          <label>
            <input
              type="radio"
              name="correct"
              disabled={busy}
              checked={option.correct}
              onchange={() => markCorrect(option.id)}
            />
            {t("item.correct")}
          </label>
          <button
            class="tool-btn"
            aria-label={t("item.removeOption", { n: i + 1 })}
            title={t("item.removeOptionTitle")}
            disabled={busy || draft.options.length <= MIN_OPTIONS}
            onclick={() => draft.options.splice(i, 1)}
          >
            <Trash size={15} />
          </button>
        </div>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
          <div>
            <label>
              {t("item.answerText")}
              <textarea class="field font-mono text-[.85rem]" rows="2" readonly={busy} bind:value={option.text}
              ></textarea>
            </label>
            <label>
              {option.correct ? t("item.explanation") : t("item.why")}
              <textarea class="field font-mono text-[.85rem]" rows="2" readonly={busy} bind:value={option.explanation}
              ></textarea>
            </label>
          </div>
          <section
            class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3"
            aria-label={t("item.optionPreview", { n: i + 1 })}
          >
            <Markdown source={option.text} />
            <div class="text-muted"><Markdown source={option.explanation} /></div>
          </section>
        </div>
      </fieldset>
    {/each}
    <button
      class="btn"
      disabled={busy || draft.options.length >= MAX_OPTIONS}
      onclick={() => draft.options.push(emptyOption(draft.options))}
    >
      <Plus size={15} />
      {t("item.addOption")}
    </button>
  {/if}
  <TagInput bind:tags={draft.tags} bind:pending={typedTag} readonly={busy} />
  {#if problem}
    <div role="alert">
      <p class="text-bad">{problem.message}</p>
      <ul>
        {#each problem.details as line}<li>{line}</li>{/each}
      </ul>
    </div>
  {/if}
  <div class="actions">
    <button class="btn" onclick={() => leave(() => close(false))} disabled={busy}>
      <X size={16} />
      {t("common.cancel")}
    </button>
    <button class="btn-primary" onclick={save} disabled={busy}><Save size={16} /> {t("common.save")}</button>
  </div>
</article>
