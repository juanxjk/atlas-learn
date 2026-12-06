<script lang="ts">
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Folder from "@lucide/svelte/icons/folder";
  import FolderInput from "@lucide/svelte/icons/folder-input";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Merge from "@lucide/svelte/icons/merge";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Plus from "@lucide/svelte/icons/plus";
  import Trash from "@lucide/svelte/icons/trash-2";
  import { type Topic } from "./api";
  import { useApi } from "./context";
  import NameInput from "./NameInput.svelte";
  import Tree from "./TopicTree.svelte";
  import { closeTreeUi, treeUi } from "./tree-ui.svelte";

  const api = useApi();

  type Props = {
    topics: Topic[];
    selected: number | null;
    select: (id: number) => void;
    changed: () => Promise<void>;
    act: (mode: "move" | "merge" | "delete", topic: Topic) => void;
  };
  let { topics, selected, select, changed, act }: Props = $props();

  function start(id: number, kind: "rename" | "add") {
    closeTreeUi();
    treeUi.input = { id, kind };
  }

  async function rename(id: number, name: string) {
    await api.renameTopic(id, name);
    closeTreeUi();
    await changed();
  }

  async function addChild(parent: number, name: string) {
    const id = await api.createTopic(parent, name);
    closeTreeUi();
    await changed();
    select(id);
  }

  function choose(mode: "move" | "merge" | "delete", topic: Topic) {
    closeTreeUi();
    act(mode, topic);
  }
</script>

<ul class="tree">
  {#each topics as topic (topic.id)}
    <li>
      {#if treeUi.input?.id === topic.id && treeUi.input.kind === "rename"}
        <NameInput label="Topic name" value={topic.name} save={(name) => rename(topic.id, name)} cancel={closeTreeUi} />
      {:else}
        <div class="row" class:active={topic.id === selected} class:open={treeUi.menu === topic.id}>
          <button class="name" onclick={() => select(topic.id)} aria-current={topic.id === selected}>
            {#if topic.id === selected}<FolderOpen size={16} />{:else}<Folder size={16} />{/if}
            <span>{topic.name}</span>
          </button>
          {#if topic.due}<small class="badge" title="ready to drill">{topic.due}</small>{/if}
          <span class="row-actions">
            <button class="icon" aria-label="Add subtopic to {topic.name}" title="Add subtopic" onclick={() => start(topic.id, "add")}>
              <Plus size={15} />
            </button>
            <button class="icon" aria-label="Rename {topic.name}" title="Rename" onclick={() => start(topic.id, "rename")}>
              <Pencil size={15} />
            </button>
            <button
              class="icon"
              aria-label="More actions for {topic.name}"
              title="Move, merge or delete"
              aria-expanded={treeUi.menu === topic.id}
              onclick={() => (treeUi.menu = treeUi.menu === topic.id ? null : topic.id)}
            >
              <Ellipsis size={15} />
            </button>
          </span>
        </div>
        {#if treeUi.menu === topic.id}
          <div class="menu">
            <button onclick={() => choose("move", topic)}><FolderInput size={15} /> Move…</button>
            <button onclick={() => choose("merge", topic)}><Merge size={15} /> Merge…</button>
            <button class="bad" onclick={() => choose("delete", topic)}><Trash size={15} /> Delete…</button>
          </div>
        {/if}
      {/if}
      {#if treeUi.input?.id === topic.id && treeUi.input.kind === "add"}
        <div class="indent">
          <NameInput label="New subtopic" save={(name) => addChild(topic.id, name)} cancel={closeTreeUi} />
        </div>
      {/if}
      {#if topic.children.length}<Tree topics={topic.children} {selected} {select} {changed} {act} />{/if}
    </li>
  {/each}
</ul>
