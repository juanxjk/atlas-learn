<script lang="ts">
  import FileCode from "@lucide/svelte/icons/file-code";
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import FileUp from "@lucide/svelte/icons/file-up";
  import PenLine from "@lucide/svelte/icons/pen-line";
  import Video from "@lucide/svelte/icons/video";
  import AddVideoDialog from "./AddVideoDialog.svelte";
  import Pencil from "@lucide/svelte/icons/pencil";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import { onMount, tick, untrack } from "svelte";
  import { failure, type AddedVideo, type CodeItem, type Drawing, type Item } from "./api";
  import CodeItemEditor from "./CodeItemEditor.svelte";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import DrawingEditor from "./DrawingEditor.svelte";
  import DrawingPreview from "./DrawingPreview.svelte";
  import ItemEditor from "./ItemEditor.svelte";
  import LearnedButton from "./LearnedButton.svelte";
  import { difficultyText } from "./judging";
  import Markdown from "./Markdown.svelte";
  import NoteBodyView from "./NoteBodyView.svelte";
  import NoteEditor from "./NoteEditor.svelte";
  import TagList from "./TagList.svelte";
  import { outside } from "./outside.svelte";

  const api = useApi();

  let {
    topic,
    done,
    openChallenge,
    focus = null,
    focusDone,
  }: { topic: number; done: () => void; openChallenge: (id: number) => void; focus?: number | null; focusDone?: () => void } = $props();
  let items = $state<Item[] | null>(null);
  let error = $state("");
  /** The item being edited, "new" for a new note, or nothing. */
  let editing = $state<Item | "new" | null>(null);
  /** The dialog that adds a video note is open. */
  let addingVideo = $state(false);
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

  /** The code item being edited, with its files, or a new one. */
  let code = $state<CodeItem | "new" | null>(null);

  const openCode = (id: number) =>
    api.codeItem(id).then(
      (v) => ((code = v), (error = "")),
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
      },
      (e) => (error = failure(e).message),
    );
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  onMount(() => {
    load();
    return () => clearTimeout(flashTimer);
  });
  // A note asked for by a link (from the Highlights screen) is brought into view once the list is there, and marked for a
  // moment so it is easy to find.
  let flashed = $state<number | null>(null);
  let focused = false;
  $effect(() => {
    if (focused || focus === null || items === null) return;
    focused = true;
    const wanted = focus;
    void reveal(wanted).then(() => focusDone?.());
  });

  /** Brings an item of the list into view and marks it for a moment. */
  async function reveal(id: number) {
    await tick();
    document.querySelector(`[data-item="${id}"]`)?.scrollIntoView?.({ block: "start" });
    flashed = id;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (flashed = null), 2500);
  }

  /** Why the video note just added has no transcript, said on that note. */
  let noCaptions = $state<{ id: number; code: string } | null>(null);

  async function videoAdded(added: AddedVideo) {
    noCaptions = added.captions_error ? { id: added.id, code: added.captions_error } : null;
    await load();
    done();
    await reveal(added.id);
  }
  // Items an agent added to this topic appear without a restart. While something is being edited
  // the list stays as it is and is read again when the editor closes, saved or not.
  let seen = outside.count;
  let stale = false;
  $effect(() => {
    const now = outside.count;
    if (now === seen) return;
    seen = now;
    if (untrack(() => !editing && !drawing)) untrack(load);
    else stale = true;
  });

  /** A learned item that was just saved: the user chooses whether it goes back to active. */
  let askReset = $state<Item | null>(null);

  function close(saved: boolean) {
    const edited = editing !== "new" ? editing : null;
    editing = null;
    drawing = null;
    code = null;
    if (saved) {
      askReset = edited && isLearned(edited) ? edited : null;
      load();
      done();
    } else if (stale) load();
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

{#if error}<p class="text-bad">{error}</p>{/if}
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
  <CodeItemEditor {topic} item={code === "new" ? null : code} {close} />
{:else if drawing}
  <DrawingEditor {topic} drawing={drawing === "new" ? null : drawing} {close} />
{:else if editing && editing !== "new" && (editing.content.type === "card" || editing.content.type === "multiple_choice")}
  <ItemEditor item={{ ...editing, content: editing.content }} {close} />
{:else if editing}
  <NoteEditor {topic} note={draft(editing)} {close} />
{:else}
<div class="actions flex flex-wrap items-center gap-2">
  <button class="btn" onclick={() => (editing = "new")}><FilePlus size={16} /> {t("browse.newNote")}</button>
  <button class="btn" onclick={() => (addingVideo = true)}><Video size={16} /> {t("browse.newVideo")}</button>
  <button class="btn" onclick={() => (code = "new")}><FileCode size={16} /> {t("browse.newCode")}</button>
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
{#if addingVideo}
  <AddVideoDialog
    {topic}
    close={(added) => {
      addingVideo = false;
      if (added) void videoAdded(added);
    }}
  />
{/if}
{#each shown as item (item.id)}
  {@const content = item.content}
  <article class="panel relative pr-12" class:ring-2={flashed === item.id} class:ring-accent={flashed === item.id} data-item={item.id}>
    {#if content.type === "note" || content.type === "card" || content.type === "multiple_choice"}
      <LearnedButton learned={isLearned(item)} toggle={() => toggleLearned(item)} />
    {/if}
    <div class:opacity-60={isLearned(item)}>
    {#if content.type === "note"}
      <small>{t("browse.note")}{#if isLearned(item)} · {t("browse.learned")}{/if}</small>
      <h3 class="[overflow-wrap:anywhere]" dir="auto">{content.title}</h3>
      <TagList tags={content.tags ?? []} />
      <NoteBodyView itemId={item.id} captionsError={noCaptions?.id === item.id ? noCaptions.code : null} title={content.title} source={content.body} change={(body) => changeNoteBody(item, body)} />
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {:else if content.type === "card"}
      <small>{t("browse.card")}{#if isLearned(item)} · {t("browse.learned")}{/if}</small>
      <TagList tags={content.tags ?? []} />
      <Markdown source={content.front} />
      <details><summary>{t("browse.answer")}</summary><Markdown source={content.back} /></details>
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {:else if content.type === "drawing"}
      <small>{t("browse.drawing")}</small>
      <h3>{content.title}</h3>
      <DrawingPreview id={item.id} title={content.title} />
      <div class="actions"><button class="btn" onclick={() => openDrawing(item.id)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {:else if content.type === "code"}
      <small>{t("browse.code")}</small>
      <h3>{content.title}</h3>
      <Markdown source={content.description} />
      <ul class="file-names" aria-label={t("code.files")}>
        {#each content.files as name}<li><bdi>{name}</bdi></li>{/each}
      </ul>
      <div class="actions"><button class="btn" onclick={() => openCode(item.id)}><Pencil size={15} /> {t("browse.openCode")}</button></div>
    {:else if content.type === "challenge"}
      <small>{t("browse.challenge", { difficulty: difficultyText(content.difficulty) })}</small>
      <h3>{content.title}</h3>
      <Markdown source={content.prompt} />
      <div class="actions"><button class="btn" onclick={() => openChallenge(item.id)}>{t("browse.openChallenge")}</button></div>
    {:else}
      <small>{t("browse.question")}{#if isLearned(item)} · {t("browse.learned")}{/if}</small>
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
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> {t("common.edit")}</button></div>
    {/if}
    </div>
  </article>
{/each}
{#if items && !items.length}<p>{t("browse.empty")}</p>{:else if items && !shown.length}<p>{t("browse.allHidden")}</p>{/if}
{/if}
