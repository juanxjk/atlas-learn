<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Circle from "@lucide/svelte/icons/circle";
  import Plus from "@lucide/svelte/icons/plus";
  import { onMount } from "svelte";
  import { failure, type ChallengeSummary } from "./api";
  import { useApi } from "./context";
  import { drafts } from "./drafts.svelte";
  import { grouped } from "./judging";

  const api = useApi();

  let { open, added }: { open: (id: number) => void; added: () => void } = $props();

  let list = $state<ChallengeSummary[] | null>(null);
  let error = $state("");
  let notice = $state("");
  let busy = $state(false);

  let groups = $derived(grouped(list ?? [], drafts.filter));
  let solved = $derived((list ?? []).filter((c) => c.solved).length);

  const load = () =>
    api.challenges().then((v) => (list = v), (e) => (error = failure(e).message));
  onMount(() => {
    load();
  });

  async function addExamples() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const count = await api.addExampleChallenges();
      notice = count ? `Added ${count} example challenges.` : "You already have all the example challenges.";
      await load();
      added();
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }
</script>

<div class="challenge-list">
  <header>
    <h2>Challenges</h2>
    <button class="btn" onclick={addExamples} disabled={busy}><Plus size={16} /> Add example challenges</button>
  </header>
  <p class="text-muted">Write a function in Lua or JavaScript. It runs on your computer and is checked against tests.</p>
  {#if error}<p class="text-bad">{error}</p>{/if}
  {#if notice}<p class="text-good" role="status">{notice}</p>{/if}
  {#if list?.length}
    <div class="filters">
      <span>{solved} of {list.length} solved</span>
      <label>
        Difficulty
        <select class="select-field" bind:value={drafts.filter.difficulty}>
          <option value="all">All</option>
          <option value="easy">Easy</option>
          <option value="medium">Medium</option>
          <option value="hard">Hard</option>
        </select>
      </label>
      <label><input type="checkbox" bind:checked={drafts.filter.unsolved} /> Unsolved only</label>
    </div>
    {#each groups as [topic, entries] (topic)}
      <h3>{topic}</h3>
      <ul class="cards">
        {#each entries as c (c.id)}
          <li>
            <button class="card" onclick={() => open(c.id)}>
              <span class="state" class:good={c.solved}>
                {#if c.solved}<Check size={16} aria-label="Solved" />{:else}<Circle size={16} aria-label="Not solved" />{/if}
              </span>
              <span class="title">{c.title}</span>
              <span class="level {c.difficulty}">{c.difficulty}</span>
              <small>{c.tags.join(", ")}{c.shipped ? "" : " · imported"}</small>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="text-muted">No challenge matches the filter.</p>
    {/each}
  {:else if list}
    <p>No challenges yet. Add the examples, or import your own from the Import screen.</p>
  {/if}
</div>
