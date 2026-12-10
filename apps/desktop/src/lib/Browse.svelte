<script lang="ts">
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import FileUp from "@lucide/svelte/icons/file-up";
  import PenLine from "@lucide/svelte/icons/pen-line";
  import Pencil from "@lucide/svelte/icons/pencil";
  import { onMount } from "svelte";
  import { failure, type Drawing, type Item } from "./api";
  import { useApi } from "./context";
  import DrawingEditor from "./DrawingEditor.svelte";
  import DrawingPreview from "./DrawingPreview.svelte";
  import ItemEditor from "./ItemEditor.svelte";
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
      error = "This file is too large to import.";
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

  const load = () =>
    api.items(topic).then((v) => (items = v), (e) => (error = failure(e).message));
  onMount(() => {
    load();
  });

  function close(saved: boolean) {
    editing = null;
    drawing = null;
    if (saved) {
      load();
      done();
    }
  }

  const draft = (item: Item | "new") =>
    item !== "new" && item.content.type === "note"
      ? { id: item.id, revision: item.revision, ...item.content, tags: item.content.tags ?? [] }
      : null;
</script>

{#if error}<p class="text-bad">{error}</p>{/if}
{#if drawing}
  <DrawingEditor {topic} drawing={drawing === "new" ? null : drawing} {close} />
{:else if editing && editing !== "new" && (editing.content.type === "card" || editing.content.type === "multiple_choice")}
  <ItemEditor item={{ ...editing, content: editing.content }} {close} />
{:else if editing}
  <NoteEditor {topic} note={draft(editing)} {close} />
{:else}
<div class="actions">
  <button class="btn" onclick={() => (editing = "new")}><FilePlus size={16} /> New note</button>
  <button class="btn" onclick={() => (drawing = "new")}><PenLine size={16} /> New drawing</button>
  <label class="btn cursor-pointer">
    <FileUp size={16} /> Import .excalidraw
    <input class="sr-only" type="file" accept=".excalidraw,application/json" onchange={importFile} />
  </label>
</div>
{#each items ?? [] as item (item.id)}
  {@const content = item.content}
  <article class="panel">
    {#if content.type === "note"}
      <small>Note</small>
      <h3>{content.title}</h3>
      <Markdown source={content.body} />
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> Edit</button></div>
    {:else if content.type === "card"}
      <small>Card</small>
      <Markdown source={content.front} />
      <details><summary>Answer</summary><Markdown source={content.back} /></details>
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> Edit</button></div>
    {:else if content.type === "drawing"}
      <small>Drawing</small>
      <h3>{content.title}</h3>
      <DrawingPreview id={item.id} title={content.title} />
      <div class="actions"><button class="btn" onclick={() => openDrawing(item.id)}><Pencil size={15} /> Edit</button></div>
    {:else if content.type === "challenge"}
      <small>Challenge ({content.difficulty})</small>
      <h3>{content.title}</h3>
      <Markdown source={content.prompt} />
      <div class="actions"><button class="btn" onclick={() => openChallenge(item.id)}>Open challenge</button></div>
    {:else}
      <small>Question</small>
      <Markdown source={content.prompt} />
      <details>
        <summary>Options and answer</summary>
        {#each content.options as option}
          <div class="option" class:right={option.correct}>
            <Markdown source={option.text} />
            {#if option.explanation}<div class="text-muted"><Markdown source={option.explanation} /></div>{/if}
          </div>
        {/each}
      </details>
      <div class="actions"><button class="btn" onclick={() => (editing = item)}><Pencil size={15} /> Edit</button></div>
    {/if}
  </article>
{/each}
{#if items && !items.length}<p>This topic has no content yet.</p>{/if}
{/if}
