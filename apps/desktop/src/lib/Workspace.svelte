<script lang="ts">
  import BookOpen from "@lucide/svelte/icons/book-open";
  import Code from "@lucide/svelte/icons/code";
  import GraduationCap from "@lucide/svelte/icons/graduation-cap";
  import Info from "@lucide/svelte/icons/info";
  import Plus from "@lucide/svelte/icons/plus";
  import Repeat from "@lucide/svelte/icons/repeat";
  import Terminal from "@lucide/svelte/icons/terminal";
  import Upload from "@lucide/svelte/icons/upload";
  import About from "./About.svelte";
  import { failure, type Topic } from "./api";
  import { provideApi } from "./context";
  import NameInput from "./NameInput.svelte";
  import ProfileScreen from "./ProfileScreen.svelte";
  import { profiles } from "./profiles.svelte";
  import ProfileSwitcher from "./ProfileSwitcher.svelte";
  import Scratchpad from "./Scratchpad.svelte";
  import Browse from "./Browse.svelte";
  import ChallengeRunner from "./ChallengeRunner.svelte";
  import Challenges from "./Challenges.svelte";
  import Drill from "./Drill.svelte";
  import Exam from "./Exam.svelte";
  import Import from "./Import.svelte";
  import ThemePicker from "./ThemePicker.svelte";
  import TopicDialog from "./TopicDialog.svelte";
  import TopicTree from "./TopicTree.svelte";
  import { discard, leave, unsaved } from "./unsaved.svelte";

  type View = "browse" | "drill" | "exam" | "import" | "run" | "challenges" | "about" | "profiles";
  /** Screens that belong to no topic. */
  const standalone = (v: View) => v === "import" || v === "run" || v === "challenges" || v === "about" || v === "profiles";

  // One workspace per profile: App remounts it, so nothing carries over.
  let { profile }: { profile: string } = $props();
  // svelte-ignore state_referenced_locally
  const api = provideApi(profile);

  let topics = $state<Topic[]>([]);
  let selected = $state<number | null>(null);
  let view = $state<View>("browse");
  /** The challenge shown on the Challenges screen, or its list. */
  let challenge = $state<number | null>(null);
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

  let addingTop = $state(false);
  let dialog = $state<{ mode: "move" | "merge" | "delete"; topic: Topic } | null>(null);

  async function addTopic(name: string) {
    const id = await api.createTopic(null, name);
    addingTop = false;
    await refresh();
    select(id);
  }

  // Moving or removing the shown topic would close the editor, so ask first.
  const act = (mode: "move" | "merge" | "delete", topic: Topic) =>
    leave(() => (dialog = { mode, topic }));

  async function changed(id: number | null, message: string) {
    dialog = null;
    notice = message;
    selected = id;
    await refresh();
  }

  function open(next: View) {
    if (next === view) return void refresh();
    leave(() => {
      view = next;
      refresh();
    });
  }

  function challenges(id: number | null) {
    leave(() => {
      notice = "";
      view = "challenges";
      challenge = id;
      refresh();
    });
  }

  function select(id: number) {
    if (id === selected && !standalone(view)) return;
    leave(() => {
      notice = "";
      selected = id;
      if (standalone(view)) view = "browse";
    });
  }
</script>

<div class="layout">
  <aside>
    <h1>Atlas Learn</h1>
    <ProfileSwitcher manage={() => open("profiles")} managing={view === "profiles"} />
    <div class="section">
      <h2>Topics</h2>
      <button class="icon" aria-label="New topic" title="New topic" onclick={() => (addingTop = true)}><Plus size={16} /></button>
    </div>
    {#if addingTop}
      <NameInput label="New topic" save={addTopic} cancel={() => (addingTop = false)} />
    {/if}
    <TopicTree {topics} selected={standalone(view) ? null : selected} {select} changed={refresh} {act} />
    <button class="with-icon" class:active={view === "challenges"} onclick={() => challenges(null)}><Code size={16} /> Challenges</button>
    <button class="with-icon" class:active={view === "run"} onclick={() => open("run")}><Terminal size={16} /> Scratchpad</button>
    <button class="with-icon" class:active={view === "import"} onclick={() => open("import")}><Upload size={16} /> Import</button>
    <div class="foot">
      <button class="with-icon quiet" class:active={view === "about"} onclick={() => open("about")}><Info size={14} /> About</button>
      <ThemePicker />
    </div>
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
    {#if profiles.list?.warning}<p class="bad" role="alert">{profiles.list.warning}</p>{/if}
    {#if profiles.error}<p class="bad" role="alert">{profiles.error}</p>{/if}
    {#if error}<p class="bad">{error}</p>{/if}
    {#if notice}<p class="good" role="status">{notice}</p>{/if}
    {#if view === "import"}
      <Import done={refresh} />
    {:else if view === "run"}
      <Scratchpad />
    {:else if view === "challenges"}
      {#if challenge === null}
        <Challenges open={challenges} added={refresh} />
      {:else}
        {#key challenge}
          <ChallengeRunner {profile} id={challenge} back={() => challenges(null)} />
        {/key}
      {/if}
    {:else if view === "about"}
      <About />
    {:else if view === "profiles"}
      <ProfileScreen />
    {:else if current}
      <header>
        <h2>{current.name}</h2>
        <nav>
          <button class="with-icon" class:active={view === "browse"} onclick={() => open("browse")}><BookOpen size={16} /> Browse</button>
          <button class="with-icon" class:active={view === "drill"} onclick={() => open("drill")}><Repeat size={16} /> Drill ({current.due})</button>
          <button class="with-icon" class:active={view === "exam"} onclick={() => open("exam")}><GraduationCap size={16} /> Exam</button>
        </nav>
      </header>
      {#key `${view}:${current.id}`}
        {#if view === "browse"}
          <Browse topic={current.id} done={refresh} openChallenge={challenges} />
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

{#if dialog}
  <TopicDialog {...dialog} {topics} close={() => (dialog = null)} done={changed} />
{/if}
