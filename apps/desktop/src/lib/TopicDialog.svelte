<script lang="ts">
  import { onMount } from "svelte";
  import { failure, type MergeReport, type Topic } from "./api";
  import { useApi } from "./context";
  import { destinations, flatten } from "./tree";

  const api = useApi();

  let {
    mode,
    topic,
    topics,
    close,
    done,
  }: {
    mode: "move" | "merge" | "delete";
    topic: Topic;
    topics: Topic[];
    close: () => void;
    done: (select: number | null, notice: string) => void;
  } = $props();

  // The dialog is created for one topic and action, so these are read once.
  // svelte-ignore state_referenced_locally
  const parent = flatten(topics).find((e) => e.id === topic.id)?.parent ?? null;
  // svelte-ignore state_referenced_locally
  const targets = destinations(topics, topic).filter((e) => mode !== "move" || e.id !== parent);
  // svelte-ignore state_referenced_locally
  const items = topic.notes + topic.cards + topic.questions + topic.challenges;
  // svelte-ignore state_referenced_locally
  const empty = items === 0 && topic.children.length === 0;
  // svelte-ignore state_referenced_locally
  const canGoTop = mode === "move" && parent !== null;
  // Deleting defaults to the parent. 0 stands for the top level.
  // svelte-ignore state_referenced_locally
  let target = $state<number | "">(mode === "delete" ? (parent ?? "") : "");
  let error = $state("");
  let busy = $state(false);
  let dialog: HTMLDialogElement;

  onMount(() => dialog.showModal());

  const titles = { move: "Move", merge: "Merge", delete: "Delete" };
  let targetPath = $derived(targets.find((e) => e.id === target)?.path ?? "");
  let ready = $derived((mode === "delete" && empty) || target !== "");

  const summary = (report: MergeReport) =>
    `Moved ${report.items_moved} items.` +
    (report.renamed_keys.length ? ` Keys renamed: ${report.renamed_keys.join(", ")}.` : "");

  async function confirm(event: Event) {
    event.preventDefault();
    if (busy || !ready) return;
    busy = true;
    try {
      if (mode === "move") {
        await api.moveTopic(topic.id, target === 0 ? null : Number(target));
        done(topic.id, `Moved “${topic.name}”.`);
      } else if (mode === "merge") {
        const report = await api.mergeTopic(topic.id, Number(target));
        done(Number(target), summary(report));
      } else {
        const destination = empty ? null : Number(target);
        const report = await api.deleteTopic(topic.id, destination);
        done(destination ?? parent, empty ? "Topic deleted." : `Topic deleted. ${summary(report)}`);
      }
    } catch (e) {
      error = failure(e).message;
      busy = false;
    }
  }
</script>

<dialog
  class="w-[min(26rem,90vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog} onclose={close} aria-labelledby="topic-dialog-title">
  <form onsubmit={confirm}>
    <h3 class="mt-0" id="topic-dialog-title">{titles[mode]} “{topic.name}”</h3>
    {#if mode === "delete" && empty}
      <p>This topic is empty.</p>
    {:else}
      {#if mode === "delete"}
        <p class="text-muted">Nothing is destroyed. {items} items and {topic.children.length} subtopics will be moved.</p>
      {:else if mode === "merge"}
        <p class="text-muted">{items} items and their history join the other topic.</p>
      {/if}
      <label>
        {mode === "move" ? "Move under" : mode === "merge" ? "Merge into" : "Move content to"}
        <select class="select-field mt-1 block w-full" bind:value={target}>
          <option value="" disabled>Choose…</option>
          {#if canGoTop}<option value={0}>Top level</option>{/if}
          {#each targets as entry (entry.id)}
            <option value={entry.id}>{entry.path}</option>
          {/each}
        </select>
      </label>
      {#if !targets.length && !canGoTop}<p class="text-muted">There is no other topic to choose yet.</p>{/if}
    {/if}
    {#if mode !== "move" && ready}
      <p class="text-bad">
        {targetPath && !(mode === "delete" && empty) ? `Everything goes to “${targetPath}”. ` : ""}This cannot be undone.
      </p>
    {/if}
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" onclick={() => dialog.close()}>Cancel</button>
      <button class="btn-primary" disabled={busy || !ready}>{titles[mode]}</button>
    </div>
  </form>
</dialog>
