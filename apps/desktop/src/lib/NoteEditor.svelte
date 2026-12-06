<script lang="ts">
  import { api, failure, type Failure } from "./api";
  import CodeEditor from "./CodeEditor.svelte";
  import Markdown from "./Markdown.svelte";

  type Note = { id: number; revision: number; title: string; body: string; tags: string[] };

  let { topic, note = null, close }: { topic: number; note?: Note | null; close: (saved: boolean) => void } =
    $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = note;
  let title = $state(start?.title ?? "");
  let body = $state(start?.body ?? "");
  let tags = $state(start?.tags.join(", ") ?? "");
  let problem = $state<Failure | null>(null);
  let busy = $state(false);

  async function save() {
    busy = true;
    problem = null;
    const list = tags.split(",").map((t) => t.trim()).filter(Boolean);
    try {
      if (start) await api.updateNote(start.id, start.revision, title, body, list);
      else await api.createNote(topic, title, body, list);
      close(true);
    } catch (e) {
      problem = failure(e);
    }
    busy = false;
  }
</script>

<article class="panel">
  <h3>{start ? "Edit note" : "New note"}</h3>
  <label>Title <input type="text" bind:value={title} /></label>
  <div class="split">
    <CodeEditor bind:value={body} label="Note body" />
    <section class="preview" aria-label="Preview"><Markdown source={body} /></section>
  </div>
  <label>Tags, separated by commas <input type="text" bind:value={tags} /></label>
  {#if problem}
    <p class="bad">{problem.message}</p>
    <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
  {/if}
  <div class="actions">
    <button onclick={() => close(false)}>Cancel</button>
    <button class="primary" onclick={save} disabled={busy}>Save</button>
  </div>
</article>
