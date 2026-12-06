<script lang="ts">
  import { api, failure, type MergeReport, type Topic } from "./api";
  import { destinations, flatten } from "./tree";

  let { topic, topics, done }: { topic: Topic; topics: Topic[]; done: (select: number | null, notice?: string) => void } =
    $props();

  // The panel is re-created for each topic, so these start from the current one.
  // svelte-ignore state_referenced_locally
  let name = $state(topic.name);
  let child = $state("");
  let error = $state("");
  let message = $state("");
  let busy = $state(false);
  const total = (t: Topic) => t.notes + t.cards + t.questions;
  let targets = $derived(destinations(topics, topic));
  let parent = $derived(flatten(topics).find((e) => e.id === topic.id)?.parent ?? null);
  /** "" is nothing chosen, 0 is the top level. */
  let moveTo = $state<number | "">("");
  let mergeInto = $state<number | "">("");
  let confirmingMerge = $state(false);

  let empty = $derived(total(topic) === 0 && topic.children.length === 0);
  // Content goes to the parent unless another place is chosen.
  let chosen = $state<number | "">("");
  let destination = $derived<number | "">(chosen !== "" ? chosen : (parent ?? ""));
  let confirmingDelete = $state(false);

  async function remove() {
    if (busy) return;
    busy = true;
    error = message = "";
    try {
      const target = empty ? null : Number(destination);
      const next = target ?? parent;
      const report = await api.deleteTopic(topic.id, target);
      done(next, empty ? "Topic deleted." : `Topic deleted. ${summary(report)}`);
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  const pathOf = (id: number | "") => targets.find((e) => e.id === id)?.path ?? "";

  const summary = (report: MergeReport) =>
    `Moved ${report.items_moved} items.` +
    (report.renamed_keys.length ? ` Keys renamed: ${report.renamed_keys.join(", ")}.` : "");

  function move() {
    run(async () => {
      await api.moveTopic(topic.id, moveTo === 0 ? null : Number(moveTo));
      moveTo = "";
      return topic.id;
    }, "Moved.");
  }

  async function merge() {
    if (busy || mergeInto === "") return;
    busy = true;
    error = message = "";
    try {
      const target = mergeInto;
      const report = await api.mergeTopic(topic.id, target);
      // This topic is gone, so the target is shown and reports what happened.
      done(target, summary(report));
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  async function run(action: () => Promise<number>, success: string) {
    if (busy) return;
    busy = true;
    error = message = "";
    try {
      const select = await action();
      message = success;
      done(select);
    } catch (e) {
      const problem = failure(e);
      error = [problem.message, ...problem.details].join(" ");
    }
    busy = false;
  }

  function rename(event: Event) {
    event.preventDefault();
    run(async () => {
      await api.renameTopic(topic.id, name);
      return topic.id;
    }, "Renamed.");
  }

  function addChild(event: Event) {
    event.preventDefault();
    run(async () => {
      const id = await api.createTopic(topic.id, child);
      child = "";
      return id;
    }, "Subtopic added.");
  }
</script>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if message}<p class="good" role="status">{message}</p>{/if}

<form class="panel" onsubmit={rename}>
  <label>Name <input type="text" bind:value={name} /></label>
  <div class="actions"><button class="primary" disabled={busy || !name.trim()}>Rename</button></div>
</form>

<form class="panel" onsubmit={addChild}>
  <label>New subtopic <input type="text" bind:value={child} /></label>
  <div class="actions"><button class="primary" disabled={busy || !child.trim()}>Add subtopic</button></div>
</form>

<section class="panel">
  <label>
    Move under
    <select bind:value={moveTo}>
      <option value="" disabled>Choose…</option>
      {#if parent !== null}<option value={0}>Top level</option>{/if}
      {#each targets.filter((e) => e.id !== parent) as entry (entry.id)}
        <option value={entry.id}>{entry.path}</option>
      {/each}
    </select>
  </label>
  <div class="actions"><button onclick={move} disabled={busy || moveTo === ""}>Move</button></div>
</section>

<section class="panel">
  <label>
    Merge into
    <select bind:value={mergeInto} onchange={() => (confirmingMerge = false)}>
      <option value="" disabled>Choose…</option>
      {#each targets as entry (entry.id)}
        <option value={entry.id}>{entry.path}</option>
      {/each}
    </select>
  </label>
  {#if confirmingMerge}
    <p class="bad">
      Merge “{topic.name}” ({total(topic)} items) into “{pathOf(mergeInto)}”? This cannot be undone.
    </p>
    <div class="actions">
      <button onclick={() => (confirmingMerge = false)}>Cancel</button>
      <button class="primary" onclick={merge} disabled={busy}>Confirm merge</button>
    </div>
  {:else}
    <div class="actions">
      <button onclick={() => (confirmingMerge = true)} disabled={mergeInto === ""}>Merge…</button>
    </div>
  {/if}
</section>

<section class="panel">
  <h3>Delete topic</h3>
  {#if empty}
    <p class="muted">This topic is empty.</p>
  {:else}
    <p class="muted">
      Nothing is destroyed. Its {total(topic)} items and {topic.children.length} subtopics move to:
    </p>
    <label>
      Destination
      <select value={destination} onchange={(e) => { chosen = Number(e.currentTarget.value); confirmingDelete = false; }}>
        <option value="" disabled>Choose…</option>
        {#each targets as entry (entry.id)}
          <option value={entry.id}>{entry.path}</option>
        {/each}
      </select>
    </label>
    {#if !targets.length}<p class="muted">Create another topic first, to receive the content.</p>{/if}
  {/if}
  {#if confirmingDelete}
    <p class="bad">
      Delete “{topic.name}”{empty ? "" : ` and move its content to “${pathOf(destination)}”`}? This cannot be undone.
    </p>
    <div class="actions">
      <button onclick={() => (confirmingDelete = false)}>Cancel</button>
      <button class="primary" onclick={remove} disabled={busy}>Confirm delete</button>
    </div>
  {:else}
    <div class="actions">
      <button onclick={() => (confirmingDelete = true)} disabled={!empty && destination === ""}>Delete…</button>
    </div>
  {/if}
</section>
