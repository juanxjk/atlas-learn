<script lang="ts">
  import { api, failure, type Topic } from "./lib/api";
  import Browse from "./lib/Browse.svelte";
  import Drill from "./lib/Drill.svelte";
  import Exam from "./lib/Exam.svelte";
  import Import from "./lib/Import.svelte";
  import TopicTree from "./lib/TopicTree.svelte";

  type View = "browse" | "drill" | "exam" | "import";

  let topics = $state<Topic[]>([]);
  let selected = $state<number | null>(null);
  let view = $state<View>("browse");
  let error = $state("");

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

  function open(next: View) {
    view = next;
    refresh();
  }
</script>

<div class="layout">
  <aside>
    <h1>Atlas Learn</h1>
    <TopicTree {topics} {selected} select={(id) => { selected = id; if (view === "import") view = "browse"; }} />
    <button class="wide" class:active={view === "import"} onclick={() => open("import")}>Import</button>
  </aside>

  <main>
    {#if error}<p class="bad">{error}</p>{/if}
    {#if view === "import"}
      <Import done={refresh} />
    {:else if current}
      <header>
        <h2>{current.name}</h2>
        <nav>
          <button class:active={view === "browse"} onclick={() => open("browse")}>Browse</button>
          <button class:active={view === "drill"} onclick={() => open("drill")}>Drill ({current.due})</button>
          <button class:active={view === "exam"} onclick={() => open("exam")}>Exam</button>
        </nav>
      </header>
      {#key `${view}:${current.id}`}
        {#if view === "browse"}
          <Browse topic={current.id} done={refresh} />
        {:else if view === "drill"}
          <Drill topic={current.id} done={refresh} />
        {:else}
          <Exam {topics} start={current.id} done={refresh} />
        {/if}
      {/key}
    {:else}
      <p>No topics yet. Import some content to begin.</p>
    {/if}
  </main>
</div>
