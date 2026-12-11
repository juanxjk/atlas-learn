<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Circle from "@lucide/svelte/icons/circle";
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import FileUp from "@lucide/svelte/icons/file-up";
  import PenLine from "@lucide/svelte/icons/pen-line";
  import Pencil from "@lucide/svelte/icons/pencil";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import { onMount } from "svelte";
  import { failure, type Drawing, type Item } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import DrawingEditor from "./DrawingEditor.svelte";
  import DrawingPreview from "./DrawingPreview.svelte";
  import ItemEditor from "./ItemEditor.svelte";
  import { difficultyText } from "./judging";
  import Markdown from "./Markdown.svelte";
  import NoteEditor from "./NoteEditor.svelte";

  const api = useApi();

  let {
    topic,
    done,
    openChallenge,
  }: { topic: number; done: () => void; openChallenge: (id: number) => void } = $props();
  let items = $state<Item[] | null>(null);
  let error = $state("");
  /** The item being edited, "new" for a new note, or nothing. */
  let editing = $state<Item | "new" | null>(null);
  /** A drawing being edited (loaded with its scene), or "new". */
  let drawing = $state<Drawing | "new" | null>(null);

  async function openDrawing(id: number) {
    error = "";
    try {
      drawing = await api.drawing(id);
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
      const title = file.name.replace(/\.excalidraw$/i, "").trim().slice(0, 120) || "Drawing";
      await api.importExcalidraw(topic, title, await file.text());
      await load();
      done();
    } catch (e) {
      const f = failure(e);
      error = [f.message, ...f.details].join(" ");
    }
  }

  /** Learned items stay in the list, dimmed and below the others, unless hidden. */
  let showLearned = $state(true);
  const isLearned = (item: Item) => item.learned_at !== null;
  const learnedCount = $derived((items ?? []).filter(isLearned).length);
  const shown = $derived.by(() => {
    const all = items ?? [];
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

  const load = () =>
    api.items(topic).then((v) => (items = v), (e) => (error = failure(e).message));
  onMount(() => {
    load();
  });

  /** A learned item that was just saved: the user chooses whether it goes back to active. */
  let askReset = $state<Item | null>(null);

  function close(saved: boolean) {
    const edited = editing !== "new" ? editing : null;
    editing = null;
    drawing = null;
    if (saved) {
      askReset = edited && isLearned(edited) ? edited : null;
      load();
      done();
    }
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

{#snippet learnButton(item: Item)}
  {@const label = isLearned(item) ? t("browse.unlearn") : t("browse.learn")}
  <button
    class="btn group absolute top-2 right-2 !p-1.5"
    class:text-good={isLearned(item)}
    aria-label={label}
    aria-pressed={isLearned(item)}
    onclick={() => toggleLearned(item)}
  >
    {#if isLearned(item)}<Check size={16} />{:else}<Circle size={16} />{/if}
    <span
      role="tooltip"
      class="pointer-events-none absolute top-full right-0 z-10 mt-1.5 rounded-md bg-ink px-2.5 py-1 text-xs font-medium whitespace-nowrap text-bg opacity-0 shadow-lg transition-opacity delay-150 group-hover:opacity-100 group-focus-visible:opacity-100"
    >
      {label}
    </span>
  </button>
{/snippet}
{#if error}<p class="text-bad">{error}</p>{/if}
{#if askReset && !editing && !drawing}
  <div class="panel" role="alert">
    <p>{t("browse.resetAsk")}</p>
    <div class="actions">
      <button class="btn" onclick={() => answerReset(true)}><RotateCcw size={15} /> {t("browse.unlearn")}</button>
      <button class="btn" onclick={() => answerReset(false)}>{t("browse.keepLearned")}</button>
    </div>
  </div>
{/if}
{#if drawing}
  <DrawingEditor {topic} drawing={drawing === "new" ? null : drawing} {close} />
{:else if editing && editing !== "new" && (editing.content.type === "card" || editing.content.type === "multiple_choice")}
  <ItemEditor item={{ ...editing, content: editing.content }} {close} />
{:else if editing}
  <NoteEditor {topic} note={draft(editing)} {close} />
{:else}
<div class="actions">
  <button class="btn" onclick={() => (editing = "new")}><FilePlus size={16} /> {t("browse.newNote")}</button>
  <button class="btn" onclick={() => (drawing = "new")}><PenLine size={16} /> {t("browse.newDrawing")}</button>
  <label class="btn cursor-pointer">
    <FileUp size={16} /> {t("browse.importDrawing")}
    <input class="sr-only" type="file" accept=".excalidraw,application/json" onchange={importFile} />
  </label>
  {#if learnedCount}
    <label class="inline-flex items-center gap-2">
      <input type="checkbox" bind:checked={showLearned} /> {t("browse.showLearned", { count: learnedCount })}
    </label>
  {/if}
</div>
{#each shown as item (item.id)}
  {@const content = item.content}
  <article class="panel relative pr-12">
    {#if content.type === "note" || content.type === "card" || content.type === "multiple_choice"}
      {@render learnButton(item)}
    {/if}
    <div class:opacity-60={isLearned(item)}>
    {#if content.type === "note"}
      <small>{t("browse.note")}{#if isLearned(item)} · {t("browse.learned")}{/if}</small>
      <h3>{content.title}</h3>
      <Markdown source={content.body} />
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {:else if content.type === "card"}
      <small>{t("browse.card")}{#if isLearned(item)} · {t("browse.learned")}{/if}</small>
      <Markdown source={content.front} />
      <details><summary>{t("browse.answer")}</summary><Markdown source={content.back} /></details>
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {:else if content.type === "drawing"}
      <small>{t("browse.drawing")}</small>
      <h3>{content.title}</h3>
      <DrawingPreview id={item.id} title={content.title} />
      <div class="actions"><button class="btn" onclick={() => openDrawing(item.id)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {:else if content.type === "challenge"}
      <small>{t("browse.challenge", { difficulty: difficultyText(content.difficulty) })}</small>
      <h3>{content.title}</h3>
      <Markdown source={content.prompt} />
      <div class="actions"><button class="btn" onclick={() => openChallenge(item.id)}>{t("browse.openChallenge")}</button></div>
    {:else}
      <small>{t("browse.question")}{#if isLearned(item)} · {t("browse.learned")}{/if}</small>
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
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {/if}
    </div>
  </article>
{/each}
{#if items && !items.length}<p>{t("browse.empty")}</p>{/if}
{/if}
