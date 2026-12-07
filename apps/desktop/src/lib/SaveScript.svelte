<script lang="ts">
  import { onMount } from "svelte";
  import { failure, type Failure, type Language } from "./api";
  import { useApi } from "./context";
  import { flatten, type Entry } from "./tree";

  const api = useApi();

  let {
    language,
    source,
    close,
    saved,
  }: { language: Language; source: string; close: () => void; saved: (path: string) => void } = $props();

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
      const files = [{ name, content: source }];
      await api.createCode(topic, { type: "code", title, description: "", tags: [], files });
      saved(topics!.find((e) => e.id === topic)!.path);
    } catch (e) {
      problem = failure(e);
      busy = false;
    }
  }
</script>

<dialog bind:this={dialog} onclose={close} aria-labelledby="save-script-title">
  <form onsubmit={save}>
    <h3 id="save-script-title">Save to topic</h3>
    {#if topics && !topics.length}
      <p>There is no topic yet. Create one first.</p>
    {:else}
      <label>
        Topic
        <select bind:value={topic}>
          {#each topics ?? [] as entry (entry.id)}
            <option value={entry.id}>{entry.path}</option>
          {/each}
        </select>
      </label>
      <label>Title <input type="text" bind:value={title} /></label>
      <label>File name <input type="text" bind:value={name} spellcheck="false" autocapitalize="off" autocorrect="off" /></label>
    {/if}
    {#if problem}
      <div role="alert">
        <p class="bad">{problem.message}</p>
        <ul class="bad small">{#each problem.details as line}<li>{line}</li>{/each}</ul>
      </div>
    {/if}
    <div class="actions">
      <button type="button" onclick={() => dialog.close()}>Cancel</button>
      <button class="primary" disabled={busy || topic === undefined}>Save</button>
    </div>
  </form>
</dialog>
