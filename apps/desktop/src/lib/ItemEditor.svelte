<script lang="ts">
  import Plus from "@lucide/svelte/icons/plus";
  import Save from "@lucide/svelte/icons/save";
  import Trash from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import { onMount } from "svelte";
  import { failure, type Editable, type Failure } from "./api";
  import { useApi } from "./context";
  import { MAX_OPTIONS, MIN_OPTIONS, emptyOption, fromDraft, toDraft } from "./itemDraft";
  import Markdown from "./Markdown.svelte";
  import { leave, unsaved } from "./unsaved.svelte";

  const api = useApi();

  let {
    item,
    close,
  }: { item: { id: number; revision: number; content: Editable }; close: (saved: boolean) => void } = $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = item;
  const initial = JSON.stringify(toDraft(start.content));
  let draft = $state(toDraft(start.content));
  const card = start.content.type === "card";
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  let form: HTMLElement;

  // The editor replaces the list, which may have been scrolled far down.
  onMount(() => form.querySelector("textarea")?.focus());

  $effect(() => {
    unsaved.dirty = JSON.stringify(draft) !== initial;
  });
  $effect(() => () => {
    unsaved.dirty = false;
    unsaved.pending = null;
  });

  function markCorrect(id: number) {
    for (const option of draft.options) option.correct = option.id === id;
  }

  async function save() {
    busy = true;
    problem = null;
    try {
      await api.updateItem(start.id, start.revision, fromDraft(draft, start.content));
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      problem = failure(e);
    }
    busy = false;
  }
</script>

<article class="panel" bind:this={form}>
  <h3>{card ? "Edit card" : "Edit question"}</h3>
  <p class="text-muted text-[.8rem]">Markdown, with formulas between $ signs. Your review progress is kept.</p>
  {#if card}
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
      <label>Front <textarea class="field font-mono text-[.85rem]" rows="5" bind:value={draft.front}></textarea></label>
      <section class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3" aria-label="Front preview"><Markdown source={draft.front} /></section>
    </div>
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
      <label>Back <textarea class="field font-mono text-[.85rem]" rows="5" bind:value={draft.back}></textarea></label>
      <section class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3" aria-label="Back preview"><Markdown source={draft.back} /></section>
    </div>
  {:else}
    <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
      <label>Question <textarea class="field font-mono text-[.85rem]" rows="5" bind:value={draft.prompt}></textarea></label>
      <section class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3" aria-label="Question preview"><Markdown source={draft.prompt} /></section>
    </div>
    {#each draft.options as option, i (option.id)}
      <fieldset class={["my-3 min-w-0 rounded-md px-3 pb-2.5 pt-1", option.correct ? "border-2 border-good" : "border border-line"]}>
        <legend>Option {i + 1}</legend>
        <div class="flex items-center justify-between gap-2">
          <label>
            <input type="radio" name="correct" checked={option.correct} onchange={() => markCorrect(option.id)} />
            Correct answer
          </label>
          <button
            class="tool-btn"
            aria-label="Remove option {i + 1}"
            title="Remove option"
            disabled={draft.options.length <= MIN_OPTIONS}
            onclick={() => draft.options.splice(i, 1)}><Trash size={15} /></button>
        </div>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
          <div>
            <label>Answer text <textarea class="field font-mono text-[.85rem]" rows="2" bind:value={option.text}></textarea></label>
            <label>
              {option.correct ? "Explanation (optional)" : "Why it is wrong"}
              <textarea class="field font-mono text-[.85rem]" rows="2" bind:value={option.explanation}></textarea>
            </label>
          </div>
          <section class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3" aria-label="Option {i + 1} preview">
            <Markdown source={option.text} />
            <div class="text-muted"><Markdown source={option.explanation} /></div>
          </section>
        </div>
      </fieldset>
    {/each}
    <button
      class="btn"
      disabled={draft.options.length >= MAX_OPTIONS}
      onclick={() => draft.options.push(emptyOption(draft.options))}><Plus size={15} /> Add option</button>
  {/if}
  <label>Tags, separated by commas <input class="field" type="text" bind:value={draft.tags} /></label>
  {#if problem}
    <div role="alert">
      <p class="text-bad">{problem.message}</p>
      <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
    </div>
  {/if}
  <div class="actions">
    <button class="btn" onclick={() => leave(() => close(false))}><X size={16} /> Cancel</button>
    <button class="btn-primary" onclick={save} disabled={busy}><Save size={16} /> Save</button>
  </div>
</article>
