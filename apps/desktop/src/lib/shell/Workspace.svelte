<script lang="ts">
  import BookOpen from "@lucide/svelte/icons/book-open";
  import GraduationCap from "@lucide/svelte/icons/graduation-cap";
  import LifeBuoy from "@lucide/svelte/icons/life-buoy";
  import Plus from "@lucide/svelte/icons/plus";
  import Repeat from "@lucide/svelte/icons/repeat";
  import Search from "@lucide/svelte/icons/search";
  import SettingsIcon from "@lucide/svelte/icons/settings";
  import Upload from "@lucide/svelte/icons/upload";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Wrench from "@lucide/svelte/icons/wrench";
  import { onMount, untrack } from "svelte";
  import Help from "../help/Help.svelte";
  import { appVersion, failure, type Language, type Topic } from "../api";
  import { provideApi } from "../context";
  import { warningText } from "../errors";
  import { t } from "../i18n.svelte";
  import NewTopicForm from "../topics/NewTopicForm.svelte";
  import ProfileScreen from "../profiles/ProfileScreen.svelte";
  import ProfileSwitcher from "../profiles/ProfileSwitcher.svelte";
  import { listenForOutsideWrites } from "../outside.svelte";
  import { profiles } from "../profiles/profiles.svelte";
  import Scratchpad from "../code/Scratchpad.svelte";
  import StudyTools from "./StudyTools.svelte";
  import Settings from "../settings/Settings.svelte";
  import Browse from "../browse/Browse.svelte";
  import CommandPicker from "./CommandPicker.svelte";
  import { isPickerChord, type Command } from "../ui/commandPicker";
  import { pickerBlocked } from "../shortcuts";
  import { shownText } from "../ui/shownText";
  import { ancestors, flatten } from "../topics/tree";
  import { pruneCollapsed, reveal, useCollapsed } from "../topics/tree-ui.svelte";
  import ChallengeRunner from "../challenges/ChallengeRunner.svelte";
  import Challenges from "../challenges/Challenges.svelte";
  import Drill from "../study/Drill.svelte";
  import Exam from "../study/Exam.svelte";
  import Import from "../import/Import.svelte";
  import Words from "../highlights/Words.svelte";
  import TopicDialog from "../topics/TopicDialog.svelte";
  import TopicTree from "../topics/TopicTree.svelte";
  import Trash from "../browse/Trash.svelte";
  import { discard, leave, panelPending, unsaved } from "../unsaved.svelte";

  let version = $state("");
  onMount(async () => {
    try {
      version = await appVersion();
    } catch {
      // The About screen says when the version is unavailable.
    }
  });

  /** Which tab of Settings is open. */
  let settingsTab = $state<"general" | "agents" | "about">("general");
  function openSettings(tab: "general" | "agents" | "about") {
    settingsTab = tab;
    open("settings");
  }
  /** Opens General and puts the focus on one of its fields, once the screen has drawn and the picker has closed. */
  function openSetting(field: string) {
    openSettings("general");
    setTimeout(() => document.getElementById(field)?.focus(), 50);
  }

  type View =
    | "browse"
    | "drill"
    | "exam"
    | "import"
    | "run"
    | "challenges"
    | "help"
    | "profiles"
    | "settings"
    | "tools"
    | "words"
    | "trash";
  /** Screens that belong to no topic. */
  const standalone = (v: View) =>
    v === "import" ||
    v === "run" ||
    v === "challenges" ||
    v === "help" ||
    v === "profiles" ||
    v === "settings" ||
    v === "tools" ||
    v === "words" ||
    v === "trash";

  // One workspace per profile: App remounts it, so nothing carries over.
  let { profile }: { profile: string } = $props();
  // svelte-ignore state_referenced_locally
  const api = provideApi(profile);
  // svelte-ignore state_referenced_locally
  useCollapsed(profile);

  let topics = $state<Topic[]>([]);
  let selected = $state<number | null>(null);
  let view = $state<View>("browse");
  // The note a link from the Highlights screen asked for: the topic opens with that note in view.
  let focusItem = $state<number | null>(null);
  /** The challenge shown on the Challenges screen, or its list. */
  let challenge = $state<number | null>(null);
  /** The topic the Import screen opens with, when it was opened from a topic. */
  let importTopic = $state<number | null>(null);
  /** The category the Import screen opens with, when it was opened for one. */
  let importScope = $state<"challenges" | null>(null);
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
      pruneCollapsed(new Set(flatten(topics).map((e) => e.id)));
      selected ??= topics[0]?.id ?? null;
      error = "";
    } catch (e) {
      error = failure(e).message;
    }
  }
  void refresh();
  // A topic chosen from the picker, a link or a new subtopic is never left hidden inside a folded one.
  // Only a change in where the topic sits reopens its parents, so folding one by hand sticks across refreshes.
  let above = $derived(selected === null ? "" : ancestors(topics, selected).join(","));
  $effect(() => {
    const ids = above ? above.split(",").map(Number) : [];
    untrack(() => reveal(ids));
  });
  // An agent may add content while the app is open: read the topics and their counts again.
  onMount(() => listenForOutsideWrites(() => void refresh()));

  let addingTop = $state(false);
  let newTopicButton: HTMLButtonElement;
  /** Counts the dismissed forms, so a slow save does not close the one opened after it. */
  let topForms = 0;
  function cancelTop() {
    topForms += 1;
    addingTop = false;
    newTopicButton.focus();
  }
  let dialog = $state<{ mode: "move" | "merge" | "delete"; topic: Topic } | null>(null);

  async function addTopic(name: string) {
    const form = topForms;
    const id = await api.createTopic(null, name);
    if (form === topForms) addingTop = false;
    await refresh();
    select(id);
  }

  // Moving or removing the shown topic would close the editor, so ask first. An exam is lost only when
  // the open topic is merged or deleted, alone or with a parent.
  const act = (mode: "move" | "merge" | "delete", topic: Topic) =>
    leave(() => (dialog = { mode, topic }), !(unsaved.exam && mode !== "move" && takesOpen(topic.id)));

  /** The Trash entry of the topic just deleted, offered back while its notice is on screen. */
  let undoable = $state<{ entry: number; notice: string } | null>(null);
  /** Counts the changes that make the list of the open topic read its content again. */
  let reloads = $state(0);
  /** Counts deletions and their undoing, for the screens that list items of every topic. */
  let removals = $state(0);

  /** Whether `id` is the open topic or one inside it, so its content shows there. */
  const within = (id: number) => selected !== null && (selected === id || ancestors(topics, id).includes(selected));

  /** Whether the open topic is `id` or one inside it, so removing `id` can take it away. */
  const takesOpen = (id: number) => selected !== null && (selected === id || ancestors(topics, selected).includes(id));

  async function changed(
    id: number | null,
    message: string,
    trashed: number | undefined,
    of: { mode: "move" | "merge" | "delete"; topic: Topic; left: boolean },
  ) {
    const gone = of.topic.id;
    const mode = of.mode;
    const deleting = mode === "delete";
    if (!of.left) dialog = null;
    // A dialog dismissed before it ended takes no editor opened meanwhile with it.
    const writing = of.left && (unsaved.dirty || panelPending());
    notice = message;
    // The Trash screen has its own way back, and lists what was just deleted.
    undoable = trashed === undefined || view === "trash" ? null : { entry: trashed, notice: message };
    // Whatever was deleted from under the open topic must leave its list too. A topic deleted
    // elsewhere leaves the screen alone, so a drill or an exam in progress goes on.
    const touched = !writing && (trashed === undefined || within(gone));
    // A deletion that does not take the open topic away leaves it open. So does any change under a running
    // exam that keeps its topic, since opening another one would end the exam.
    const stays =
      writing ||
      (unsaved.exam ? mode === "move" || !takesOpen(gone) : deleting && selected !== null && !takesOpen(gone));
    if (!stays) selected = id;
    if (deleting) {
      removals += 1;
      if (touched) reloads += 1;
    }
    await refresh();
  }

  // Reading the list again closes an editor, so ask first.
  function undoDelete() {
    const editing = unsaved.dirty;
    leave(() => {
      // Text the user just agreed to discard goes now, so only what is typed afterwards counts.
      if (editing) reloads += 1;
      void restoreDeleted();
    }, true);
  }

  async function restoreDeleted() {
    const offered = undoable;
    if (!offered) return;
    undoable = null;
    try {
      const restored = await api.restoreEntry(offered.entry, "original");
      if (restored.outcome === "needs_destination") {
        notice = "";
        error = t("trash.needsPlace");
      } else if (restored.outcome === "topic") {
        notice = restored.renamed === null ? "" : t("trash.renamedTopic", { name: shownText(restored.renamed) });
        removals += 1;
        await refresh();
        // A drill or an exam in progress is not left for the topic that came back.
        // Nor is text that was typed while the restore was running.
        if ((view === "drill" || view === "exam" || unsaved.dirty || panelPending()) && find(topics, selected)) return;
        if (within(restored.id)) reloads += 1;
        selected = restored.id;
      }
    } catch (e) {
      notice = "";
      error = failure(e).message;
    }
  }

  function open(next: View) {
    if (next === view) return void refresh();
    leave(() => {
      view = next;
      // The Trash screen restores and purges by itself: an older offer to undo would be stale there.
      if (next === "trash") {
        notice = "";
        undoable = null;
      }
      void refresh();
    });
  }

  /** Opens the Import screen from the sidebar, for no topic in particular. */
  function openImport() {
    if (view === "import" && importTopic === null && importScope === null) return void refresh();
    leave(() => {
      importTopic = null;
      importScope = null;
      view = "import";
      void refresh();
    });
  }

  /** Opens the Import screen for the topic that is open. */
  function importInto(id: number) {
    if (view === "import" && importTopic === id && importScope === null) return void refresh();
    leave(() => {
      notice = "";
      importTopic = id;
      importScope = null;
      view = "import";
      void refresh();
    });
  }

  /** Opens the Import screen ready to ask an AI agent for new challenges. */
  function importChallenges() {
    leave(() => {
      notice = "";
      importTopic = null;
      importScope = "challenges";
      view = "import";
      void refresh();
    });
  }

  /** Opens the topic that was just imported into, once the tree holds it. */
  async function openImported(id: number) {
    await refresh();
    if (find(topics, id)) select(id);
    else error ||= t("import.topicGone");
  }

  function challenges(id: number | null) {
    leave(() => {
      notice = "";
      view = "challenges";
      challenge = id;
      void refresh();
    });
  }

  /** The Study tools row is current on the page and on each of its tools. */
  let inTools = $derived(view === "tools" || view === "challenges" || view === "words" || view === "run");

  let picking = $state(false);
  const mac = navigator.platform.startsWith("Mac");

  // Opens anywhere, fields included, unless a dialog or menu is already in front.
  function onkey(event: KeyboardEvent) {
    if (!isPickerChord(event, mac)) return;
    if (picking) picking = false;
    else if (!pickerBlocked()) picking = true;
    event.preventDefault();
  }

  let commands = $derived.by((): Command[] => {
    const list: Command[] = [];
    const add = (id: string, label: string, run: () => void, hint?: string) => list.push({ id, label, hint, run });
    const shown = current && !standalone(view) ? current : undefined;
    if (shown) {
      add("browse", t("workspace.browse"), () => open("browse"), shown.name);
      add("drill", t("workspace.drill", { due: shown.due }), () => open("drill"), shown.name);
      add("exam", t("workspace.exam"), () => open("exam"), shown.name);
      add("import-into", t("picker.importInto", { name: shown.name }), () => importInto(shown.id));
    }
    add("new-topic", t("workspace.newTopic"), () => (addingTop = true));
    add("tools", t("workspace.tools"), () => open("tools"));
    add("challenges", t("workspace.challenges"), () => challenges(null));
    add("words", t("workspace.words"), () => open("words"));
    add("run", t("workspace.scratchpad"), () => open("run"));
    add("import", t("workspace.import"), openImport);
    add("agents", t("workspace.agents"), () => openSettings("agents"));
    add("trash", t("workspace.trash"), () => open("trash"));
    add("help", t("workspace.help"), () => open("help"));
    add("about", t("workspace.about"), () => openSettings("about"));
    add("settings", t("workspace.settings"), () => open("settings"));
    add("setting-theme", t("theme.label"), () => openSetting("setting-theme"), t("workspace.settings"));
    add("setting-language", t("language.label"), () => openSetting("setting-language"), t("workspace.settings"));
    add("profiles", t("profile.manage"), () => open("profiles"));
    for (const topic of flatten(topics))
      add(`topic-${topic.id}`, t("picker.goTo", { name: topic.path }), () => select(topic.id));
    return list;
  });

  // The path of each topic by its id, built once per change of the tree, for the rows of the Words screen.
  const topicPaths = $derived(new Map(flatten(topics).map((e) => [e.id, e.path])));

  /** The code of a note on its way to the Scratchpad, until the Scratchpad has taken it. */
  let scratchCode = $state<{ language: Language; text: string } | null>(null);
  /** Opens the Scratchpad with the code of a block of a note. Nothing runs. */
  function openScratchpad(code: { language: Language; text: string }) {
    leave(() => {
      notice = "";
      scratchCode = code;
      view = "run";
      void refresh();
    });
  }

  /** Opens the topic of a note and brings the note into view. */
  function openNote(topicId: number, itemId: number) {
    leave(() => {
      notice = "";
      selected = topicId;
      view = "browse";
      focusItem = itemId;
    });
  }

  /** Opens a topic on one of its screens, asking about unsaved work once. */
  function goTo(next: "browse" | "drill" | "exam" | "import", id: number) {
    if (next === "import") return importInto(id);
    // Already there: opening it again would restart a drill or an exam.
    if (view === next && selected === id) return void refresh();
    leave(() => {
      notice = "";
      selected = id;
      view = next;
      void refresh();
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

<svelte:window onkeydowncapture={onkey} />

<div class="layout grid h-screen grid-cols-[clamp(200px,26vw,280px)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)]">
  <aside
    class="flex min-h-0 flex-col gap-2 overflow-hidden border-r border-line bg-side px-2.5 py-3 min-[820px]:p-4 [&>:not(.tree)]:flex-none"
  >
    <div class="flex items-center gap-2">
      <img src="/logo.svg" alt="" width="28" height="28" class="size-7 flex-none" />
      <h1 class="m-0 text-[1.05rem] font-bold">Atlas Learn</h1>
      <button
        class="icon-btn ml-auto"
        aria-label={t("picker.open")}
        title={t("picker.openKeys", { keys: mac ? "Cmd+K" : "Ctrl+K" })}
        aria-keyshortcuts={mac ? "Meta+K" : "Control+K"}
        onclick={() => (picking = true)}
      >
        <Search size={16} />
      </button>
    </div>
    <ProfileSwitcher manage={() => open("profiles")} managing={view === "profiles"} />
    <div class="mt-2 flex items-center justify-between">
      <h2 class="m-0 text-xs font-semibold uppercase tracking-wider text-muted">{t("workspace.topics")}</h2>
      <button
        bind:this={newTopicButton}
        class="icon-btn"
        aria-label={t("workspace.newTopic")}
        title={t("workspace.newTopic")}
        onclick={() => (addingTop = true)}
      >
        <Plus size={16} />
      </button>
    </div>
    {#if addingTop}
      <NewTopicForm label={t("workspace.newTopic")} save={addTopic} cancel={cancelTop} />
    {/if}
    <TopicTree {topics} selected={standalone(view) ? null : selected} {select} changed={refresh} {act} go={goTo} />
    <button class="nav-item" aria-current={inTools} onclick={() => open("tools")}>
      <Wrench size={16} />
      {t("workspace.tools")}
    </button>
    <button class="nav-item" aria-current={view === "import"} onclick={openImport}>
      <Upload size={16} />
      {t("workspace.import")}
    </button>
    <div class="flex flex-wrap items-center justify-between gap-1">
      <div class="flex items-center gap-1.5">
        <button
          class="flex cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-1.5 py-1 text-[.8rem] text-muted hover:text-accent aria-[current=true]:text-accent"
          aria-current={view === "help"}
          onclick={() => open("help")}
        >
          <LifeBuoy size={14} />
          {t("workspace.help")}
        </button>
        {#if version}<span class="text-xs text-muted" title={t("workspace.version", { version })}>v{version}</span>{/if}
      </div>
      <button
        class="flex cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-1.5 py-1 text-[.8rem] text-muted hover:text-accent aria-[current=true]:text-accent"
        aria-current={view === "trash"}
        onclick={() => open("trash")}
      >
        <Trash2 size={14} />
        {t("workspace.trash")}
      </button>
      <button
        class="flex cursor-pointer items-center gap-1.5 rounded-md border-0 bg-transparent px-1.5 py-1 text-[.8rem] text-muted hover:text-accent aria-[current=true]:text-accent"
        aria-current={view === "settings"}
        onclick={() => openSettings("general")}
      >
        <SettingsIcon size={14} />
        {t("workspace.settings")}
      </button>
    </div>
  </aside>

  <main class="min-w-0 overflow-auto px-4 pb-8 pt-3 min-[820px]:px-8 min-[820px]:pb-12 min-[820px]:pt-4">
    {#if unsaved.pending}
      {@const importing = unsaved.importing && !unsaved.dirty}
      <div
        class="panel confirm sticky top-0 z-10 flex items-center justify-between gap-3 border-bad"
        role="alertdialog"
        aria-label={t(unsaved.exam ? "unsaved.examLabel" : "unsaved.label")}
      >
        <span>
          {t(
            unsaved.exam
              ? "unsaved.exam"
              : importing
                ? "unsaved.importing"
                : unsaved.pasted && !unsaved.dirty
                  ? "unsaved.pasted"
                  : "unsaved.question",
          )}
        </span>
        <div class="flex shrink-0 items-center gap-2">
          <button class="btn" onclick={() => (unsaved.pending = null)}>
            {t(unsaved.exam ? "unsaved.stayExam" : importing ? "unsaved.stay" : "unsaved.keep")}
          </button>
          <button class="btn-primary" onclick={discard}>
            {t(unsaved.exam ? "unsaved.leaveExam" : importing ? "unsaved.leave" : "unsaved.discard")}
          </button>
        </div>
      </div>
    {/if}
    {#if profiles.list?.warning}<p class="text-bad" role="alert">{warningText(profiles.list.warning)}</p>{/if}
    {#if profiles.error}<p class="text-bad" role="alert">{profiles.error}</p>{/if}
    {#if error}<p class="text-bad">{error}</p>{/if}
    {#if notice}
      <div class="flex flex-wrap items-center gap-3">
        <p class="text-good" role="status">{notice}</p>
        {#if undoable?.notice === notice}<button class="btn" onclick={undoDelete}>{t("trash.undo")}</button>{/if}
      </div>
    {/if}
    {#if view === "import"}
      {#key `${importTopic}:${importScope}`}
        <Import done={refresh} openTopic={openImported} topic={importTopic} scope={importScope} {topics} />
      {/key}
    {:else if view === "tools"}
      <StudyTools challenges={() => challenges(null)} scratchpad={() => open("run")} words={() => open("words")} />
    {:else if view === "run"}
      <Scratchpad saved={refresh} incoming={scratchCode} taken={() => (scratchCode = null)} />
    {:else if view === "challenges"}
      {#if challenge === null}
        {#key removals}<Challenges open={challenges} added={refresh} importNew={importChallenges} />{/key}
      {:else}
        {#key challenge}
          <ChallengeRunner {profile} id={challenge} back={() => challenges(null)} />
        {/key}
      {/if}
    {:else if view === "words"}
      {#key removals}<Words topicPath={(id) => topicPaths.get(id) ?? ""} openTopic={select} {openNote} />{/key}
    {:else if view === "trash"}
      {#key removals}<Trash {profile} {topics} changed={refresh} />{/key}
    {:else if view === "help"}
      <Help />
    {:else if view === "profiles"}
      <ProfileScreen />
    {:else if view === "settings"}
      {#key settingsTab}<Settings manage={() => open("profiles")} tab={settingsTab} />{/key}
    {:else if current}
      <header class="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2>{current.name}</h2>
          {#if current.notes + current.cards + current.questions}
            <small class="text-muted">
              {t("workspace.learned", {
                learned: current.learned,
                total: current.notes + current.cards + current.questions,
              })}
            </small>
          {/if}
        </div>
        <nav class="flex items-center gap-2">
          <button class="btn" class:active={view === "browse"} onclick={() => open("browse")}>
            <BookOpen size={16} />
            {t("workspace.browse")}
          </button>
          <button class="btn" class:active={view === "drill"} onclick={() => open("drill")}>
            <Repeat size={16} />
            {t("workspace.drill", { due: current.due })}
          </button>
          <button class="btn" class:active={view === "exam"} onclick={() => open("exam")}>
            <GraduationCap size={16} />
            {t("workspace.exam")}
          </button>
          <button class="btn" onclick={() => importInto(current.id)}>
            <Upload size={16} />
            {t("workspace.import")}
          </button>
        </nav>
      </header>
      {#key `${view}:${current.id}:${view === "browse" ? reloads : 0}`}
        {#if view === "browse"}
          <Browse
            topic={current.id}
            done={refresh}
            openChallenge={challenges}
            focus={focusItem}
            focusDone={() => (focusItem = null)}
            {openScratchpad}
          />
        {:else if view === "drill"}
          <Drill topic={current.id} done={refresh} />
        {:else}
          <Exam {topics} start={current.id} done={refresh} />
        {/if}
      {/key}
    {:else}
      <p>{t("workspace.empty")}</p>
    {/if}
  </main>
</div>

{#if dialog}
  <TopicDialog {...dialog} {topics} close={() => (dialog = null)} done={changed} />
{/if}

{#if picking}
  <CommandPicker {commands} close={() => (picking = false)} />
{/if}
