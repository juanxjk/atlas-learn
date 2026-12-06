<script lang="ts">
  import { api, failure, type Topic } from "./api";

  let { topic, done }: { topic: Topic; done: (select: number) => void } = $props();

  // The panel is re-created for each topic, so these start from the current one.
  // svelte-ignore state_referenced_locally
  let name = $state(topic.name);
  let child = $state("");
  let error = $state("");
  let message = $state("");
  let busy = $state(false);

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
