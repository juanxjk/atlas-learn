<script lang="ts">
  import ArrowDown from "@lucide/svelte/icons/arrow-down";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Folder from "@lucide/svelte/icons/folder";
  import FolderInput from "@lucide/svelte/icons/folder-input";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import GraduationCap from "@lucide/svelte/icons/graduation-cap";
  import Merge from "@lucide/svelte/icons/merge";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Plus from "@lucide/svelte/icons/plus";
  import Repeat from "@lucide/svelte/icons/repeat";
  import Trash from "@lucide/svelte/icons/trash-2";
  import Upload from "@lucide/svelte/icons/upload";
  import { onDestroy, tick } from "svelte";
  import { type Topic } from "../api";
  import ContextMenu, { type MenuEntry } from "../ui/ContextMenu.svelte";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import NameInput from "../ui/NameInput.svelte";
  import NewTopicForm from "./NewTopicForm.svelte";
  import Tree from "./TopicTree.svelte";
  import { locate } from "./tree";
  import { closeTreeUi, isCollapsed, setCollapsed, treeUi } from "./tree-ui.svelte";

  const api = useApi();

  type Props = {
    topics: Topic[];
    selected: number | null;
    select: (id: number) => void;
    changed: () => Promise<void>;
    act: (mode: "move" | "merge" | "delete", topic: Topic) => void;
    /** Opens a topic on one of its screens. */
    go: (screen: "browse" | "drill" | "exam" | "import", id: number) => void;
    nested?: boolean;
  };
  let { topics, selected, select, changed, act, go, nested = false }: Props = $props();

  function start(id: number, kind: "rename" | "add") {
    closeTreeUi();
    treeUi.input = { id, kind };
  }

  async function rename(id: number, name: string) {
    // Another box may be open by the time the save is done, with a name half typed.
    const box = treeUi.input;
    await api.renameTopic(id, name);
    if (treeUi.input === box) closeTreeUi();
    await changed();
  }

  async function addChild(parent: number, name: string) {
    const box = treeUi.input;
    const id = await api.createTopic(parent, name);
    setCollapsed(parent, false);
    if (treeUi.input === box) closeTreeUi();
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

  const row = (id: number) => document.querySelector<HTMLElement>(`[data-topic="${id}"]`);

  /** Opens the menu of a topic at the pointer, or under its row when there is none (the keyboard). */
  function openMenu(event: MouseEvent | KeyboardEvent, id: number) {
    event.preventDefault();
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const pointed = event instanceof MouseEvent && (event.clientX || event.clientY);
    const anchor = pointed
      ? { x: event.clientX, y: event.clientY }
      : { x: rect.left + 24, y: rect.bottom, above: rect.top };
    closeTreeUi();
    treeUi.context = { id, anchor };
  }

  /** The "..." button of a row: the same menu, under the button. */
  function toggleMenu(opener: HTMLElement, id: number) {
    if (treeUi.context?.id === id) return closeMenu(true);
    const rect = opener.getBoundingClientRect();
    closeTreeUi();
    treeUi.context = { id, anchor: { x: rect.left, y: rect.bottom, above: rect.top }, opener };
  }

  function menuKey(event: KeyboardEvent, id: number) {
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event, id);
  }

  function closeMenu(back: boolean) {
    const from = treeUi.context;
    treeUi.context = null;
    if (back && from) (from.opener ?? row(from.id))?.focus();
  }

  /** Only the top list draws the menu, so there is one however deep the topic is. */
  // svelte-ignore state_referenced_locally
  const root = !nested;
  let target = $derived(root && treeUi.context ? locate(topics, treeUi.context.id) : null);
  if (root) onDestroy(() => (treeUi.context = null));

  let entries = $derived.by((): MenuEntry[] => {
    if (!target) return [];
    const { topic, siblings, index } = target;
    const { id } = topic;
    // The menu goes first, so whatever the action opens takes the focus after it.
    const then = (back: boolean, run: () => void) => () => {
      closeMenu(back);
      run();
    };
    const move = (direction: "up" | "down") => async () => {
      closeMenu(true);
      await reorder(id, direction);
      await tick();
      if (document.activeElement === document.body) row(id)?.focus();
    };
    const fold: MenuEntry[] = topic.children.length
      ? [
          {
            label: t(isCollapsed(id) ? "tree.expandTitle" : "tree.collapseTitle"),
            icon: isCollapsed(id) ? ChevronRight : ChevronDown,
            run: then(true, () => setCollapsed(id, !isCollapsed(id))),
          },
        ]
      : [];
    return [
      { label: t("workspace.browse"), icon: BookOpen, run: then(false, () => go("browse", id)) },
      { label: t("workspace.drill", { due: topic.due }), icon: Repeat, run: then(false, () => go("drill", id)) },
      { label: t("workspace.exam"), icon: GraduationCap, run: then(false, () => go("exam", id)) },
      { label: t("workspace.import"), icon: Upload, run: then(false, () => go("import", id)) },
      { label: t("tree.addSubtopic"), icon: Plus, divided: true, run: then(false, () => start(id, "add")) },
      { label: t("common.rename"), icon: Pencil, run: then(false, () => start(id, "rename")) },
      ...fold,
      { label: t("tree.moveUp"), icon: ArrowUp, divided: true, disabled: index === 0, run: move("up") },
      { label: t("tree.moveDown"), icon: ArrowDown, disabled: index === siblings.length - 1, run: move("down") },
      { label: t("tree.move"), icon: FolderInput, run: then(true, () => act("move", topic)) },
      { label: t("tree.merge"), icon: Merge, run: then(true, () => act("merge", topic)) },
      {
        label: t("tree.delete"),
        icon: Trash,
        divided: true,
        danger: true,
        run: then(true, () => act("delete", topic)),
      },
    ];
  });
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
        <NameInput
          label={t("tree.topicName")}
          value={topic.name}
          save={(name) => rename(topic.id, name)}
          cancel={closeTreeUi}
        />
      {:else}
        {@const open = treeUi.context?.id === topic.id}
        {@const shown = topic.id === selected || open}
        <div
          class={[
            "group @container flex items-center rounded-lg pr-1 hover:bg-accent/10",
            topic.id === selected ? "bg-accent/15" : open && "bg-accent/10",
          ]}
          role="presentation"
          oncontextmenu={(e) => openMenu(e, topic.id)}
          onkeydown={(e) => menuKey(e, topic.id)}
        >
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
            class={[
              "flex min-w-0 flex-1 cursor-pointer items-center gap-1.5 border-0 bg-transparent py-1.5 pr-0.5 pl-0.5 text-left",
              topic.id === selected ? "font-medium text-accent" : "text-ink",
            ]}
            data-topic={topic.id}
            title={topic.name}
            onclick={() => select(topic.id)}
            aria-current={topic.id === selected}
          >
            {#if topic.id === selected}<FolderOpen size={16} class="flex-none" />{:else}<Folder
                size={16}
                class="flex-none text-muted"
              />{/if}
            <span class="overflow-hidden text-ellipsis whitespace-nowrap">{topic.name}</span>
          </button>
          {#if topic.due}<small
              class={[
                "px-1.5 text-xs font-medium text-accent",
                shown ? "hidden" : "group-focus-within:hidden group-hover:hidden",
              ]}
              title={t("tree.readyToDrill")}
            >
              {topic.due}
            </small>{/if}
          <!-- A narrow row (a small window, a deep subtopic) keeps room for the name: the arrows, add and rename are
               left to the menu, which has them all. -->
          <span
            class={[
              "flex-none flex-col @max-[13.5rem]:!hidden",
              treeUi.moving === topic.id ? "flex" : "hidden group-focus-within:flex group-hover:flex",
            ]}
          >
            {@render arrow(topic, "up", index === 0)}
            {@render arrow(topic, "down", index === topics.length - 1)}
          </span>
          <span class={["items-center", shown ? "flex" : "hidden group-focus-within:flex group-hover:flex"]}>
            <button
              class="icon-btn @max-[13.5rem]:!hidden"
              aria-label={t("tree.addSubtopicTo", { name: topic.name })}
              title={t("tree.addSubtopic")}
              onclick={() => start(topic.id, "add")}
            >
              <Plus size={15} />
            </button>
            <button
              class="icon-btn @max-[13.5rem]:!hidden"
              aria-label={t("common.renameTarget", { name: topic.name })}
              title={t("common.rename")}
              onclick={() => start(topic.id, "rename")}
            >
              <Pencil size={15} />
            </button>
            <button
              class="icon-btn"
              aria-label={t("tree.more", { name: topic.name })}
              title={t("tree.moreTitle")}
              aria-haspopup="menu"
              aria-expanded={open}
              onclick={(e) => toggleMenu(e.currentTarget, topic.id)}
            >
              <Ellipsis size={15} />
            </button>
          </span>
        </div>
      {/if}
      {#if treeUi.input?.id === topic.id && treeUi.input.kind === "add"}
        <div class="ml-4">
          <NewTopicForm
            label={t("tree.newSubtopic")}
            save={(name) => addChild(topic.id, name)}
            cancel={() => cancelChild(topic.id)}
          />
        </div>
      {/if}
      {#if topic.children.length && !isCollapsed(topic.id)}<Tree
          topics={topic.children}
          {selected}
          {select}
          {changed}
          {act}
          {go}
          nested
        />{/if}
    </li>
  {/each}
</ul>

{#if target && treeUi.context}
  <ContextMenu
    label={t("tree.menu", { name: target.topic.name })}
    anchor={treeUi.context.anchor}
    {entries}
    close={closeMenu}
  />
{/if}
