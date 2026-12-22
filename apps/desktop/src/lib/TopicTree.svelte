<script lang="ts">
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Folder from "@lucide/svelte/icons/folder";
  import FolderInput from "@lucide/svelte/icons/folder-input";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Merge from "@lucide/svelte/icons/merge";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Plus from "@lucide/svelte/icons/plus";
  import Trash from "@lucide/svelte/icons/trash-2";
  import { tick } from "svelte";
  import { type Topic } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import NameInput from "./NameInput.svelte";
  import NewTopicForm from "./NewTopicForm.svelte";
  import Tree from "./TopicTree.svelte";
  import { closeTreeUi, isCollapsed, setCollapsed, treeUi } from "./tree-ui.svelte";

  const api = useApi();

  type Props = {
    topics: Topic[];
    selected: number | null;
    select: (id: number) => void;
    changed: () => Promise<void>;
    act: (mode: "move" | "merge" | "delete", topic: Topic) => void;
    nested?: boolean;
  };
  let { topics, selected, select, changed, act, nested = false }: Props = $props();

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
    setCollapsed(parent, false);
    closeTreeUi();
    await changed();
    select(id);
  }

  async function reorder(id: number, direction: "up" | "down") {
    closeTreeUi();
    try {
      await api.reorderTopic(id, direction);
    } catch {
      // The tree changed under us (an import, another window): the refresh below shows how it is now.
    }
    await changed();
  }

  /** The focus goes back to the topic's name, which is always shown; the + button it came from may not be. */
  async function cancelChild(parent: number) {
    closeTreeUi();
    await tick();
    document.querySelector<HTMLElement>(`[data-topic="${parent}"]`)?.focus();
  }

  /** A move by the arrows of a row. The row keeps them shown and, after it moves, gets its focus back. */
  async function nudge(id: number, direction: "up" | "down", arrow: HTMLButtonElement) {
    if (treeUi.moving !== null) return;
    const focused = document.activeElement === arrow;
    treeUi.moving = id;
    await reorder(id, direction);
    await tick();
    // Moving the row in the page drops its focus. Leave it alone if something else took it since.
    if (focused && document.activeElement === document.body) arrow.focus();
    treeUi.moving = null;
  }

  function choose(mode: "move" | "merge" | "delete", topic: Topic) {
    closeTreeUi();
    act(mode, topic);
  }
</script>

{#snippet arrow(topic: Topic, direction: "up" | "down", atEnd: boolean)}
  <!-- aria-disabled, not disabled: an arrow that reaches the end keeps the focus it has. -->
  <button
    class="inline-flex h-4 w-4 cursor-pointer items-center justify-center rounded border-0 bg-transparent p-0 text-muted transition-colors hover:bg-accent/10 hover:text-accent aria-disabled:cursor-default aria-disabled:opacity-35 aria-disabled:hover:bg-transparent aria-disabled:hover:text-muted"
    aria-label={t(direction === "up" ? "tree.moveUpTarget" : "tree.moveDownTarget", { name: topic.name })}
    title={t(direction === "up" ? "tree.moveUp" : "tree.moveDown")}
    aria-disabled={atEnd}
    onclick={(e) => !atEnd && nudge(topic.id, direction, e.currentTarget)}
  >
    {#if direction === "up"}<ArrowUp size={13} />{:else}<ArrowDown size={13} />{/if}
  </button>
{/snippet}

<ul class={["tree m-0 list-none p-0", nested ? "ml-2 border-l border-line pl-1" : "min-h-0 flex-1 overflow-y-auto"]}>
  {#each topics as topic, index (topic.id)}
    <li>
      {#if treeUi.input?.id === topic.id && treeUi.input.kind === "rename"}
        <NameInput label={t("tree.topicName")} value={topic.name} save={(name) => rename(topic.id, name)} cancel={closeTreeUi} />
      {:else}
        {@const shown = topic.id === selected || treeUi.menu === topic.id}
        <div class={["group flex items-center rounded-lg pr-1 hover:bg-accent/10", topic.id === selected && "bg-accent/15"]}>
          {#if topic.children.length}
            <button
              class="icon-btn flex-none"
              aria-label={t(isCollapsed(topic.id) ? "tree.expand" : "tree.collapse", { name: topic.name })}
              title={t(isCollapsed(topic.id) ? "tree.expandTitle" : "tree.collapseTitle")}
              aria-expanded={!isCollapsed(topic.id)}
              onclick={() => setCollapsed(topic.id, !isCollapsed(topic.id))}
            >
              {#if isCollapsed(topic.id)}<ChevronRight size={15} />{:else}<ChevronDown size={15} />{/if}
            </button>
          {:else}
            <span class="w-[1.625rem] flex-none" aria-hidden="true"></span>
          {/if}
          <button
            class={["flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 border-0 bg-transparent py-1.5 pr-0.5 pl-0.5 text-left", topic.id === selected ? "font-medium text-accent" : "text-ink"]}
            data-topic={topic.id}
            onclick={() => select(topic.id)}
            aria-current={topic.id === selected}
          >
            {#if topic.id === selected}<FolderOpen size={16} class="flex-none" />{:else}<Folder size={16} class="flex-none text-muted" />{/if}
            <span class="overflow-hidden text-ellipsis whitespace-nowrap">{topic.name}</span>
          </button>
          {#if topic.due}<small class={["px-1.5 text-xs font-medium text-accent", shown ? "hidden" : "group-focus-within:hidden group-hover:hidden"]} title={t("tree.readyToDrill")}>{topic.due}</small>{/if}
          <span class={["flex-none flex-col", treeUi.moving === topic.id ? "flex" : "hidden group-focus-within:flex group-hover:flex"]}>
            {@render arrow(topic, "up", index === 0)}
            {@render arrow(topic, "down", index === topics.length - 1)}
          </span>
          <span class={["items-center", shown ? "flex" : "hidden group-focus-within:flex group-hover:flex"]}>
            <button class="icon-btn" aria-label={t("tree.addSubtopicTo", { name: topic.name })} title={t("tree.addSubtopic")} onclick={() => start(topic.id, "add")}>
              <Plus size={15} />
            </button>
            <button class="icon-btn" aria-label={t("common.renameTarget", { name: topic.name })} title={t("common.rename")} onclick={() => start(topic.id, "rename")}>
              <Pencil size={15} />
            </button>
            <button
              class="icon-btn"
              aria-label={t("tree.more", { name: topic.name })}
              title={t("tree.moreTitle")}
              aria-expanded={treeUi.menu === topic.id}
              onclick={() => (treeUi.menu = treeUi.menu === topic.id ? null : topic.id)}
            >
              <Ellipsis size={15} />
            </button>
          </span>
        </div>
        {#if treeUi.menu === topic.id}
          <div class="menu menu-box my-1 ml-6">
            <button class="menu-item" disabled={index === 0} onclick={() => reorder(topic.id, "up")}><ArrowUp size={15} /> {t("tree.moveUp")}</button>
            <button class="menu-item" disabled={index === topics.length - 1} onclick={() => reorder(topic.id, "down")}><ArrowDown size={15} /> {t("tree.moveDown")}</button>
            <button class="menu-item" onclick={() => choose("move", topic)}><FolderInput size={15} /> {t("tree.move")}</button>
            <button class="menu-item" onclick={() => choose("merge", topic)}><Merge size={15} /> {t("tree.merge")}</button>
            <button class="menu-item text-bad!" onclick={() => choose("delete", topic)}><Trash size={15} /> {t("tree.delete")}</button>
          </div>
        {/if}
      {/if}
      {#if treeUi.input?.id === topic.id && treeUi.input.kind === "add"}
        <div class="ml-4">
          <NewTopicForm label={t("tree.newSubtopic")} save={(name) => addChild(topic.id, name)} cancel={() => cancelChild(topic.id)} />
        </div>
      {/if}
      {#if topic.children.length && !isCollapsed(topic.id)}<Tree topics={topic.children} {selected} {select} {changed} {act} nested />{/if}
    </li>
  {/each}
</ul>
