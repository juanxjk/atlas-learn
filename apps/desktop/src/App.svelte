<script lang="ts">
  import { api, failure, type Topic } from "./lib/api";
  import Browse from "./lib/Browse.svelte";
  import Drill from "./lib/Drill.svelte";
  import Exam from "./lib/Exam.svelte";
  import Import from "./lib/Import.svelte";
  import TopicPanel from "./lib/TopicPanel.svelte";
  import TopicTree from "./lib/TopicTree.svelte";
  import { discard, leave, unsaved } from "./lib/unsaved.svelte";

  type View = "browse" | "drill" | "exam" | "topic" | "import";

  let topics = $state<Topic[]>([]);
  let selected = $state<number | null>(null);
  let view = $state<View>("browse");
  let error = $state("");
  let notice = $state("");

  const find = (list: Topic[], id: number | null): Topic | undefined => {
    for (const t of list) {
      const hit = t.id === id ? t : find(t.children, id);
      if (hit) return hit;
    }
  };
  let current = $derived(find(topics, selected));

  async function refresh() {
    try {
      topics = await api.topics();
      selected ??= topics[0]?.id ?? null;
      error = "";
    } catch (e) {
      error = failure(e).message;
    }
  }
  refresh();

  let adding = $state(false);
  let newTopic = $state("");

  async function addTopic(event: Event) {
    event.preventDefault();
    try {
      const id = await api.createTopic(null, newTopic);
      newTopic = "";
      adding = false;
      await refresh();
      select(id);
    } catch (e) {
      const problem = failure(e);
      error = [problem.message, ...problem.details].join(" ");
    }
  }

  async function changed(id: number | null, message = "") {
    notice = message;
    selected = id;
    if (id === null) view = "browse";
    await refresh();
  }

  function open(next: View) {
    if (next === view) return void refresh();
    leave(() => {
      view = next;
      refresh();
    });
  }

  function select(id: number) {
    if (id === selected && view !== "import") return;
    leave(() => {
      notice = "";
      selected = id;
      if (view === "import") view = "browse";
    });
  }
</script>

<div class="layout">
  <aside>
    <h1>Atlas Learn</h1>
    <TopicTree {topics} {selected} {select} />
    {#if adding}
      <form onsubmit={addTopic}>
        <input type="text" aria-label="Name of the new topic" placeholder="Topic name" bind:value={newTopic} />
        <div class="actions">
          <button type="button" onclick={() => (adding = false)}>Cancel</button>
          <button class="primary" disabled={!newTopic.trim()}>Add</button>
        </div>
      </form>
    {:else}
      <button onclick={() => (adding = true)}>New topic</button>
    {/if}
    <button class="wide" class:active={view === "import"} onclick={() => open("import")}>Import</button>
  </aside>

  <main>
    {#if unsaved.pending}
      <div class="panel confirm" role="alertdialog" aria-label="Unsaved changes">
        <span>Discard unsaved changes?</span>
        <div class="actions">
          <button onclick={() => (unsaved.pending = null)}>Keep editing</button>
          <button class="primary" onclick={discard}>Discard</button>
        </div>
      </div>
    {/if}
    {#if error}<p class="bad">{error}</p>{/if}
    {#if notice}<p class="good" role="status">{notice}</p>{/if}
    {#if view === "import"}
      <Import done={refresh} />
    {:else if current}
      <header>
        <h2>{current.name}</h2>
        <nav>
          <button class:active={view === "browse"} onclick={() => open("browse")}>Browse</button>
          <button class:active={view === "drill"} onclick={() => open("drill")}>Drill ({current.due})</button>
          <button class:active={view === "exam"} onclick={() => open("exam")}>Exam</button>
          <button class:active={view === "topic"} onclick={() => open("topic")}>Edit topic</button>
        </nav>
      </header>
      {#key `${view}:${current.id}`}
        {#if view === "browse"}
          <Browse topic={current.id} done={refresh} />
        {:else if view === "drill"}
          <Drill topic={current.id} done={refresh} />
        {:else if view === "exam"}
          <Exam {topics} start={current.id} done={refresh} />
        {:else}
          <TopicPanel topic={current} {topics} done={changed} />
        {/if}
      {/key}
    {:else}
      <p>No topics yet. Import some content to begin.</p>
    {/if}
  </main>
</div>
