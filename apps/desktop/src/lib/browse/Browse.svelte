<script lang="ts">
  import Copy from "@lucide/svelte/icons/copy";
  import FileCode from "@lucide/svelte/icons/file-code";
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import FileUp from "@lucide/svelte/icons/file-up";
  import PenLine from "@lucide/svelte/icons/pen-line";
  import Pencil from "@lucide/svelte/icons/pencil";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { failure, type CodeFile, type CodeItem, type Drawing, type Item, type Language } from "../api";
  import ChallengeExamples from "../challenges/ChallengeExamples.svelte";
  import CodeItemEditor from "../code/CodeItemEditor.svelte";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import DrawingEditor from "../drawings/DrawingEditor.svelte";
  import DrawingPreview from "../drawings/DrawingPreview.svelte";
  import ItemEditor from "./ItemEditor.svelte";
  import { blankItem } from "./itemDraft";
  import LearnedButton from "../ui/LearnedButton.svelte";
  import { ITEM_ICONS } from "./itemIcons";
  import { stripIds } from "../markdown/highlightSyntax";
  import { deletedAt, itemName } from "./trashedItem";
  import { difficultyText } from "../judging";
  import Markdown from "../markdown/Markdown.svelte";
  import NoteHighlights from "../highlights/NoteHighlights.svelte";
  import NoteEditor from "../notes/NoteEditor.svelte";
  import { createNoteCode, fileNameFor } from "../code/noteCode.svelte";
  import { shownText } from "../ui/shownText";
  import TagList from "../ui/TagList.svelte";
  import TopicFilter from "./TopicFilter.svelte";
  import { ITEM_TYPES, topicFilter, type ItemType } from "./topicFilter";
  import { outside } from "../outside.svelte";
  import { leave } from "../unsaved.svelte";
  import { profiles } from "../profiles/profiles.svelte";

  const api = useApi();

  let {
    topic,
    done,
    openChallenge,
    focus = null,
    focusDone,
    openScratchpad,
  }: {
    topic: number;
    done: () => void;
    openChallenge: (id: number) => void;
    focus?: number | null;
    focusDone?: () => void;
    /** Opens the Scratchpad with the text of a Lua or JavaScript block of a note. */
    openScratchpad?: (code: { language: Language; text: string }) => void;
  } = $props();
  let items = $state<Item[] | null>(null);
  let error = $state("");
  /** The item being edited, "new" for a new note, the type of a new card or question, or nothing. */
  let editing = $state<Item | "new" | "card" | "multiple_choice" | null>(null);
  /** A drawing being edited (loaded with its scene), or "new". */
  let drawing = $state<Drawing | "new" | null>(null);

  async function openDrawing(id: number) {
    error = "";
    try {
      const loaded = await api.drawing(id);
      leave(() => {
        if (!editing && !drawing && !code) drawing = loaded;
      }, true);
    } catch (e) {
      error = failure(e).message;
    }
  }

  /** The most a `.excalidraw` file may weigh before it is even read. */
  const MAX_FILE = 2_000_000;

  async function importFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = "";
    if (file.size > MAX_FILE) {
      error = t("browse.tooLarge");
      return;
    }
    try {
      const title =
        file.name
          .replace(/\.excalidraw$/i, "")
          .trim()
          .slice(0, 120) || "Drawing";
      await api.importExcalidraw(topic, title, await file.text());
      clearFilter();
      await load();
      done();
    } catch (e) {
      const f = failure(e);
      error = [f.message, ...f.details].join(" ");
    }
  }

  // The Run buttons under the code blocks of the notes: one run at a time for the whole page, and none left behind when
  // the page is left or an editor takes the place of the list.
  // Open takes Lua and JavaScript to the Scratchpad and any other code to a new saved-code draft in this topic.
  const noteCode = createNoteCode({
    noteOwn: (id, revision) => api.noteOwn(id, revision),
    profile: () => profiles.list?.active ?? "",
    open: (block) => {
      if (block.run) openScratchpad?.({ language: block.run, text: block.text });
      else {
        leave(() => {
          codeFiles = [{ name: fileNameFor(block), content: block.text }];
          code = "new";
        }, true);
      }
    },
  });
  onDestroy(() => noteCode.dispose());
  $effect(() => {
    if (editing || drawing || code) untrack(() => noteCode.leave());
  });

  /** Learned items stay in the list, dimmed and below the others, unless hidden. */
  let showLearned = $state(true);
  const isLearned = (item: Item) => item.learned_at !== null;
  const learnedCount = $derived((items ?? []).filter(isLearned).length);
  // The filter narrows what is listed. It starts empty in every topic.
  let query = $state("");
  let wantedType = $state<ItemType | "all">("all");
  const filtering = $derived(query.trim() !== "" || wantedType !== "all");
  const present = $derived(ITEM_TYPES.filter((type) => (items ?? []).some((i) => i.content.type === type)));
  const search = $derived(topicFilter(items ?? []));
  const matching = $derived(search(query, wantedType));
  /** How many items each type would list with this text; learned items that are hidden do not count. */
  const counts = $derived.by(() => {
    const n = { all: 0, note: 0, card: 0, multiple_choice: 0, code: 0, drawing: 0, challenge: 0 };
    for (const item of search(query, "all")) {
      if (!showLearned && isLearned(item)) continue;
      n.all += 1;
      n[item.content.type] += 1;
    }
    return n;
  });
  function clearFilter() {
    query = "";
    wantedType = "all";
  }
  const shown = $derived.by(() => {
    const all = matching;
    const active = all.filter((i) => !isLearned(i));
    return showLearned ? [...active, ...all.filter(isLearned)] : active;
  });

  async function toggleLearned(item: Item) {
    error = "";
    try {
      await api.setLearned([item.id], !isLearned(item));
      await load();
      done();
    } catch (e) {
      error = failure(e).message;
    }
  }

  /** The item just moved to the Trash: where its card was, how tall, and the entry that brings it back. */
  let deleted = $state<{ entry: number; id: number; at: number; height: number } | null>(null);
  let restoredNotice = $state("");
  let busy = false;

  // The focus moves between Delete and Undo, so a held Enter must not go back and forth.
  const heldEnter = (event: KeyboardEvent) => {
    if (event.key === "Enter" && event.repeat) event.preventDefault();
  };

  async function trash(item: Item, event: MouseEvent) {
    // The second click of a double click must not do anything more.
    if (busy || event.detail > 1) return;
    busy = true;
    error = "";
    restoredNotice = "";
    const card = document.querySelector<HTMLElement>(`[data-item="${item.id}"]`);
    const height = card?.offsetHeight ?? 0;
    const at = shown.findIndex((i) => i.id === item.id);
    try {
      const entry = await api.trashItem(item.id);
      if (askReset?.id === item.id) askReset = null;
      await load();
      deleted = { entry, id: item.id, at, height };
      done();
      await tick();
      document.querySelector<HTMLElement>("[data-undo]")?.focus();
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  async function undo(event: MouseEvent) {
    if (busy || event.detail > 1 || !deleted) return;
    busy = true;
    error = "";
    const { entry, id } = deleted;
    try {
      const restored = await api.restoreEntry(entry, "original");
      if (restored.outcome === "needs_destination") error = t("trash.needsPlace");
      else if (restored.outcome === "item" && restored.renamed_key !== null) {
        const renamed = t("trash.renamedKey", { key: shownText(restored.renamed_key) });
        restoredNotice = restored.challenge_reset ? `${renamed} ${t("trash.challengeReset")}` : renamed;
      }
      deleted = null;
      await load();
      done();
      await tick();
      document.querySelector<HTMLElement>(`[data-delete="${id}"]`)?.focus();
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  /** The code item being edited, with its files, or a new one. */
  let code = $state<CodeItem | "new" | null>(null);
  /** The files a new code item starts with, when it was opened from a block of a note. */
  let codeFiles = $state<CodeFile[] | null>(null);

  const openCode = (id: number) =>
    api.codeItem(id).then(
      (v) =>
        leave(() => {
          if (!editing && !drawing && !code) ((code = v), (error = ""));
        }, true),
      (e) => (error = failure(e).message),
    );

  /** Stores a note's new text (a highlight was added, changed or removed) and shows what was stored. */
  async function changeNoteBody(item: Item, body: string) {
    if (item.content.type !== "note") return;
    await api.updateNote(item.id, item.revision, item.content.title, body, item.content.tags ?? []);
    await load();
  }
  const load = () =>
    api.items(topic).then(
      (v) => {
        items = v;
        // The last item of the chosen type is gone, and its chip with it.
        if (wantedType !== "all" && !v.some((i) => i.content.type === wantedType)) wantedType = "all";
      },
      (e) => (error = failure(e).message),
    );
  // What the last press of a note's copy button did, said beside that button for a moment (a failure stays).
  let copy = $state<{ id: number; ok: boolean } | null>(null);
  let copyTimer: ReturnType<typeof setTimeout> | undefined;
  /** The note's Markdown with its highlights and colors. The ids go, and the highlight notes were never in the text. */
  async function copyMarkdown(id: number, body: string) {
    clearTimeout(copyTimer);
    copy = null;
    try {
      await navigator.clipboard.writeText(stripIds(body));
      clearTimeout(copyTimer);
      copy = { id, ok: true };
      copyTimer = setTimeout(() => (copy = null), 1600);
    } catch {
      copy = { id, ok: false };
    }
  }
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  onMount(() => {
    void load();
    return () => {
      clearTimeout(flashTimer);
      clearTimeout(copyTimer);
    };
  });
  // A note asked for by a link (from the Highlights screen) is brought into view once the list is there, and marked for a
  // moment so it is easy to find.
  let flashed = $state<number | null>(null);
  let focused = false;
  $effect(() => {
    if (focused || focus === null || items === null) return;
    focused = true;
    const wanted = focus;
    void tick().then(() => {
      document.querySelector(`[data-item="${wanted}"]`)?.scrollIntoView({ block: "start" });
      flashed = wanted;
      focusDone?.();
      flashTimer = setTimeout(() => (flashed = null), 2500);
    });
  });
  // Items an agent added to this topic appear without a restart. While something is being edited
  // the list stays as it is and is read again when the editor closes, saved or not.
  let seen = outside.count;
  let stale = false;
  $effect(() => {
    const now = outside.count;
    if (now === seen) return;
    seen = now;
    if (untrack(() => !editing && !drawing)) void untrack(load);
    else stale = true;
  });

  /** A learned item that was just saved: the user chooses whether it goes back to active. */
  let askReset = $state<Item | null>(null);

  function close(saved: boolean) {
    const edited = typeof editing === "object" ? editing : null;
    // A new item must not be saved out of sight.
    if (saved && (typeof editing === "string" || drawing === "new" || code === "new")) clearFilter();
    editing = null;
    drawing = null;
    code = null;
    codeFiles = null;
    if (saved) {
      askReset = edited && isLearned(edited) ? edited : null;
      void load();
      done();
    } else if (stale) void load();
    stale = false;
  }

  async function answerReset(reset: boolean) {
    const item = askReset;
    askReset = null;
    if (item && reset) await toggleLearned(item);
  }

  const draft = (item: Item | "new") =>
    item !== "new" && item.content.type === "note"
      ? { id: item.id, revision: item.revision, ...item.content, tags: item.content.tags ?? [] }
      : null;
</script>

<!-- What an item is: an icon for the eye and the name of the type in words. -->
{#snippet type(kind: ItemType, name: string, learned: boolean)}
  {@const Icon = ITEM_ICONS[kind]}
  <div class="item-type mb-2 flex items-center gap-2 pr-10 text-[.8rem] text-muted">
    <span class="inline-flex shrink-0 rounded-md border border-line bg-bg p-1 text-accent" aria-hidden="true">
      <Icon size={15} />
    </span>
    <span>
      {name}{#if learned}
        · {t("browse.learned")}{/if}
    </span>
  </div>
{/snippet}

{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
<!-- Always in the page, so that screen readers hear the text when it appears. -->
<p class="sr-only" role="status">{deleted ? t("trash.deleted") : ""}</p>
<p class="text-good" role="status">{restoredNotice}</p>
{#if askReset && !editing && !drawing && !code}
  <div class="panel" role="alert">
    <p>{t("browse.resetAsk")}</p>
    <div class="actions">
      <button class="btn" onclick={() => answerReset(true)}><RotateCcw size={15} /> {t("browse.unlearn")}</button>
      <button class="btn" onclick={() => answerReset(false)}>{t("browse.keepLearned")}</button>
    </div>
  </div>
{/if}
{#if code}
  <CodeItemEditor {topic} item={code === "new" ? null : code} files={codeFiles ?? undefined} {close} />
{:else if drawing}
  <DrawingEditor {topic} drawing={drawing === "new" ? null : drawing} {close} />
{:else if editing === "card" || editing === "multiple_choice"}
  <ItemEditor item={{ topic, content: blankItem(editing) }} {close} />
{:else if editing && editing !== "new" && (editing.content.type === "card" || editing.content.type === "multiple_choice")}
  <ItemEditor item={{ ...editing, content: editing.content }} {close} />
{:else if editing}
  <NoteEditor {topic} note={draft(editing)} {close} />
{:else}
  <div class="actions flex-wrap !justify-start">
    <button class="btn" onclick={() => leave(() => (editing = "new"), true)}>
      <FilePlus size={16} />
      {t("browse.newNote")}
    </button>
    <button class="btn" onclick={() => leave(() => (editing = "card"), true)}>
      <ITEM_ICONS.card size={16} />
      {t("browse.newCard")}
    </button>
    <button class="btn" onclick={() => leave(() => (editing = "multiple_choice"), true)}>
      <ITEM_ICONS.multiple_choice size={16} />
      {t("browse.newQuestion")}
    </button>
    <button class="btn" onclick={() => leave(() => (code = "new"), true)}>
      <FileCode size={16} />
      {t("browse.newCode")}
    </button>
    <button class="btn" onclick={() => leave(() => (drawing = "new"), true)}>
      <PenLine size={16} />
      {t("browse.newDrawing")}
    </button>
    <label class="btn cursor-pointer">
      <FileUp size={16} />
      {t("browse.importDrawing")}
      <input class="sr-only" type="file" accept=".excalidraw,application/json" onchange={importFile} />
    </label>
  </div>
  {#snippet learnedToggle()}
    {#if learnedCount}
      <label class="!my-0 inline-flex items-center gap-2">
        <input class="m-0" type="checkbox" bind:checked={showLearned} />
        {t("browse.showLearned", { count: learnedCount })}
      </label>
    {/if}
  {/snippet}
  {#if (items && items.length > 1) || filtering}
    <TopicFilter bind:query bind:type={wantedType} {present} {counts} shown={filtering ? shown.length : null}>
      {@render learnedToggle()}
    </TopicFilter>
  {:else if learnedCount}
    <div class="my-4 flex justify-end">{@render learnedToggle()}</div>
  {/if}
  {#snippet deleteButton(item: Item)}
    <button
      class="btn"
      data-delete={item.id}
      aria-label={t("trash.deleteNamed", { name: itemName(item.content) })}
      title={t("common.delete")}
      onclick={(event) => trash(item, event)}
      onkeydown={heldEnter}
    >
      <Trash2 size={15} aria-hidden="true" />
    </button>
  {/snippet}
  <!-- Where the deleted card was, as tall as it was, so that nothing else moves under the pointer. -->
  {#snippet placeholder()}
    {#if deleted}
      <div class="panel flex items-center gap-3 text-muted" style:min-height="{deleted.height}px">
        <span>{t("trash.deleted")}</span>
        <button class="btn" data-undo onclick={undo} onkeydown={heldEnter}>
          <Undo2 size={15} aria-hidden="true" />
          {t("trash.undo")}
        </button>
      </div>
    {/if}
  {/snippet}
  {#each shown as item, position (item.id)}
    {@const content = item.content}
    {#if deleted && position === deletedAt(deleted.at, shown.length)}{@render placeholder()}{/if}
    <article
      class="panel relative transition-shadow hover:shadow-md"
      class:ring-2={flashed === item.id}
      class:ring-accent={flashed === item.id}
      data-item={item.id}
    >
      {#if content.type === "note" || content.type === "card" || content.type === "multiple_choice"}
        <LearnedButton learned={isLearned(item)} toggle={() => toggleLearned(item)} />
      {/if}
      <div class:opacity-60={isLearned(item)}>
        {#if content.type === "note"}
          {@render type("note", t("browse.note"), isLearned(item))}
          <h3 class="my-2 [overflow-wrap:anywhere]" dir="auto">{content.title}</h3>
          <TagList tags={content.tags ?? []} />
          <NoteHighlights
            itemId={item.id}
            revision={item.revision}
            source={content.body}
            change={(body) => changeNoteBody(item, body)}
            code={noteCode}
          />
          <div class="card-actions">
            <button class="btn" onclick={() => leave(() => (editing = item), true)}>
              <Pencil size={15} />
              {t("common.edit")}
            </button>
            <span class="relative inline-flex self-stretch">
              <button
                class="btn"
                aria-label={t("browse.copyMarkdown")}
                title={t("browse.copyMarkdown")}
                onclick={() => copyMarkdown(item.id, content.body)}
              >
                <Copy size={15} aria-hidden="true" />
              </button>
              <!-- Always in the page, so that screen readers hear the text when it appears. -->
              <span role="status" class="pointer-events-none absolute bottom-full left-0 z-50 mb-1.5 w-max">
                {#if copy?.id === item.id && copy.ok}<span
                    class="block rounded-lg border border-line bg-panel px-2.5 py-1 text-[.85rem] shadow-lg"
                  >
                    {t("phrases.copied")}
                  </span>{/if}
              </span>
            </span>
            {#if copy?.id === item.id && !copy.ok}<span class="text-bad" role="alert">
                {t("browse.copyFailed")}
              </span>{/if}
            {@render deleteButton(item)}
          </div>
        {:else if content.type === "card"}
          {@render type("card", t("browse.card"), isLearned(item))}
          <TagList tags={content.tags ?? []} />
          <Markdown source={content.front} />
          <details><summary>{t("browse.answer")}</summary><Markdown source={content.back} /></details>
          <div class="card-actions">
            <button class="btn" onclick={() => leave(() => (editing = item), true)}>
              <Pencil size={15} />
              {t("common.edit")}
            </button>{@render deleteButton(item)}
          </div>
        {:else if content.type === "drawing"}
          {@render type("drawing", t("browse.drawing"), false)}
          <h3 class="my-2 [overflow-wrap:anywhere]" dir="auto">{content.title}</h3>
          <DrawingPreview id={item.id} title={content.title} />
          <div class="card-actions">
            <button class="btn" onclick={() => openDrawing(item.id)}>
              <Pencil size={15} />
              {t("common.edit")}
            </button>{@render deleteButton(item)}
          </div>
        {:else if content.type === "code"}
          {@render type("code", t("browse.code"), false)}
          <h3 class="my-2 [overflow-wrap:anywhere]" dir="auto">{content.title}</h3>
          <Markdown source={content.description} />
          <ul class="file-names" aria-label={t("code.files")}>
            {#each content.files as name}<li><bdi>{name}</bdi></li>{/each}
          </ul>
          <div class="card-actions">
            <button class="btn" onclick={() => openCode(item.id)}>
              <Pencil size={15} />
              {t("browse.openCode")}
            </button>{@render deleteButton(item)}
          </div>
        {:else if content.type === "challenge"}
          {@render type("challenge", t("browse.challenge", { difficulty: difficultyText(content.difficulty) }), false)}
          <h3 class="my-2 [overflow-wrap:anywhere]" dir="auto">{content.title}</h3>
          <Markdown source={content.prompt} />
          <ChallengeExamples
            fn={content.function}
            examples={content.examples}
            anyOrder={content.any_order}
            hiddenNote={content.hidden ? t("browse.hiddenTests", { count: content.hidden }) : t("runner.noHidden")}
            level={4}
          />
          <div class="card-actions">
            <button class="btn" onclick={() => openChallenge(item.id)}>
              {t("browse.openChallenge")}
            </button>{@render deleteButton(item)}
          </div>
        {:else}
          {@render type("multiple_choice", t("browse.question"), isLearned(item))}
          <TagList tags={content.tags ?? []} />
          <Markdown source={content.prompt} />
          <details>
            <summary>{t("browse.optionsAnswer")}</summary>
            {#each content.options as option}
              <div class="option" class:right={option.correct}>
                <Markdown source={option.text} />
                {#if option.explanation}<div class="text-muted"><Markdown source={option.explanation} /></div>{/if}
              </div>
            {/each}
          </details>
          <div class="card-actions">
            <button class="btn" onclick={() => leave(() => (editing = item), true)}>
              <Pencil size={15} />
              {t("common.edit")}
            </button>{@render deleteButton(item)}
          </div>
        {/if}
      </div>
    </article>
  {/each}
  {#if deleted && deleted.at >= shown.length}{@render placeholder()}{/if}
  {#if items && !items.length}
    <p>{t("browse.empty")}</p>
  {:else if items && !shown.length}
    <p>{!filtering ? t("browse.allHidden") : matching.length ? t("browse.matchesHidden") : t("browse.noMatch")}</p>
  {/if}
{/if}
