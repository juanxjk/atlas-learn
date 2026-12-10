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
  const LEVEL: Record<string, string> = { easy: "text-good", medium: "text-accent", hard: "text-bad" };
</script>

<div class="challenge-list">
  <header class="flex flex-wrap items-center justify-between gap-4">
    <h2>Challenges</h2>
    <button class="btn" onclick={addExamples} disabled={busy}><Plus size={16} /> Add example challenges</button>
  </header>
  <p class="text-muted">Write a function in Lua or JavaScript. It runs on your computer and is checked against tests.</p>
  {#if error}<p class="text-bad">{error}</p>{/if}
  {#if notice}<p class="text-good" role="status">{notice}</p>{/if}
  {#if list?.length}
    <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
      <span>{solved} of {list.length} solved</span>
      <label>
        Difficulty
        <select class="select-field ml-1.5" bind:value={drafts.filter.difficulty}>
          <option value="all">All</option>
          <option value="easy">Easy</option>
          <option value="medium">Medium</option>
          <option value="hard">Hard</option>
        </select>
      </label>
      <label><input type="checkbox" bind:checked={drafts.filter.unsolved} /> Unsolved only</label>
    </div>
    {#each groups as [topic, entries] (topic)}
      <h3 class="mb-2 mt-5 text-[.95rem]">{topic}</h3>
      <ul class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(min(17rem,100%),1fr))] gap-2.5 p-0">
        {#each entries as c (c.id)}
          <li class="flex">
            <button
              class="grid w-full cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] content-start items-center gap-x-2 gap-y-0.5 rounded-lg border border-line bg-panel px-3 py-2.5 text-left text-ink transition-colors hover:border-accent"
              onclick={() => open(c.id)}
            >
              <span class={["inline-flex", c.solved ? "text-good" : "text-muted"]}>
                {#if c.solved}<Check size={16} aria-label="Solved" />{:else}<Circle size={16} aria-label="Not solved" />{/if}
              </span>
              <span class="font-semibold [overflow-wrap:anywhere]">{c.title}</span>
              <span class={["rounded-full border border-current px-2 text-xs capitalize", LEVEL[c.difficulty]]}>{c.difficulty}</span>
              <small class="col-start-2 -col-end-1 text-muted">{c.tags.join(", ")}{c.shipped ? "" : " · imported"}</small>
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
