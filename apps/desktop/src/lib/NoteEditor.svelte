<script lang="ts">
  import type { EditorView } from "@codemirror/view";
  import Eye from "@lucide/svelte/icons/eye";
  import Heading from "@lucide/svelte/icons/heading-2";
  import Italic from "@lucide/svelte/icons/italic";
  import List from "@lucide/svelte/icons/list";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Save from "@lucide/svelte/icons/save";
  import Sigma from "@lucide/svelte/icons/sigma";
  import SquareCode from "@lucide/svelte/icons/square-code";
  import X from "@lucide/svelte/icons/x";
  import { onDestroy } from "svelte";
  import { failure, type Failure, type HighlightChange } from "./api";
  import { useApi } from "./context";
  import { storeHeld, without } from "./heldNotes";
  import { i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import CodeEditor from "./CodeEditor.svelte";
  import NoteHighlights from "./NoteHighlights.svelte";
  import { noteTitle } from "./noteTitle";
  import { loadNoteView, type NoteView, saveNoteView } from "./noteView";
  import { editorKey, isSaveChord, surroundings } from "./shortcuts";
  import { codeLanguages } from "./languages";
  import { type Change, type Format, codeBlock, format, formats } from "./toolbar";
  import { keepFocus } from "./keepFocus";
  import { lateWrite } from "./outside.svelte";
  import TagInput from "./TagInput.svelte";
  import { withTags } from "./tags";
  import { afterPanels, leave, panelPending, storePanels, unsaved } from "./unsaved.svelte";

  const api = useApi();

  type Note = { id: number; revision: number; title: string; body: string; tags: string[] };

  let { topic, note = null, close }: { topic: number; note?: Note | null; close: (saved: boolean) => void } =
    $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = note;
  let title = $state(start?.title ?? "");
  let body = $state(start?.body ?? "");
  let tags = $state<string[]>(start?.tags ?? []);
  let typedTag = $state("");
  let problem = $state<Failure | null>(null);
  // The revision the next save is made over: a save that stored the text but not all the held notes is tried again
  // over the revision it made, so the retry is not refused as a change made elsewhere.
  let revision = start?.revision ?? 0;
  let busy = $state(false);
  // The notes and learning statuses given to highlights while editing: stored with the note when it is saved, dropped
  // when it is cancelled. A later change of a field replaces the earlier one; a field never changed stays out.
  let draftNotes = $state<Map<string, HighlightChange>>(new Map());
  function holdNotes(list: HighlightChange[]) {
    const next = new Map(draftNotes);
    for (const n of list) {
      const was = next.get(n.id);
      next.set(n.id, { id: n.id, note: n.note ?? was?.note, status: n.status ?? was?.status });
    }
    draftNotes = next;
  }
  let editor = $state<EditorView>();
  /** A highlight made in the preview is an edit of the text in the editor, so it is one step of its undo and the note is saved as usual. */
  async function changeBody(next: string) {
    if (!editor) {
      body = next;
      return;
    }
    const current = editor.state.doc.toString();
    let from = 0;
    while (from < current.length && from < next.length && current[from] === next[from]) from++;
    let end = current.length;
    let nextEnd = next.length;
    while (end > from && nextEnd > from && current[end - 1] === next[nextEnd - 1]) {
      end--;
      nextEnd--;
    }
    editor.dispatch({ changes: { from, to: end, insert: next.slice(from, nextEnd) } });
    body = next;
  }
  const uid = $props.id();
  let view = $state<NoteView>(loadNoteView());
  const views: NoteView[] = ["edit", "preview"];
  function show(next: NoteView, focus = false) {
    // Leaving the preview takes a highlight's panel with it, so its note is stored first.
    afterPanels(() => {
      view = next;
      saveNoteView(next);
      if (focus) queueMicrotask(() => root.querySelector<HTMLElement>(`#note-tab-${uid}-${next}`)?.focus());
    });
  }
  // The arrow keys move between the two tabs, as the tab pattern asks: the tabs are stacked, and Left and Right work too.
  function tabKey(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if (!["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    show(["ArrowUp", "ArrowLeft", "Home"].includes(event.key) ? "edit" : "preview", true);
  }
  // Bold has no icon in the set, so it shows as a heavy letter.
  const icons = { bold: null, italic: Italic, heading: Heading, list: List, code: SquareCode, formula: Sigma };

  function edit(make: (doc: string, from: number, to: number) => Change) {
    if (!editor) return;
    const { from, to } = editor.state.selection.main;
    const change = make(editor.state.doc.toString(), from, to);
    editor.dispatch({
      changes: { from: change.from, to: change.to, insert: change.insert },
      selection: { anchor: change.anchor, head: change.head },
    });
    editor.focus();
  }

  const apply = (kind: Format) => edit((doc, from, to) => format(kind, doc, from, to));

  function insertBlock(event: Event) {
    const menu = event.currentTarget as HTMLSelectElement;
    const tag = menu.value;
    menu.value = "";
    edit((doc, from, to) => codeBlock(doc, from, to, tag));
  }

  // What the editor opened with, on purpose not reactive.
  // svelte-ignore state_referenced_locally
  const initial = JSON.stringify([title, body, tags]);
  $effect(() => {
    void unsaved.discards;
    unsaved.dirty = JSON.stringify([title, body, tags]) !== initial || draftNotes.size > 0 || withTags(tags, typedTag).length !== tags.length;
  });
  $effect(() => () => {
    unsaved.dirty = false;
    unsaved.pending = null;
  });

  const mac = navigator.platform.startsWith("Mac");
  const saveKeys = mac ? "Cmd+S" : "Ctrl+S";
  let root: HTMLElement;
  const cancel = () => leave(() => close(false));

  function onkey(event: KeyboardEvent) {
    // The webview's own "save page" never applies here.
    const chord = isSaveChord(event, mac);
    const inside = event.target instanceof Node && root.contains(event.target);
    const action = editorKey(event, { busy, mac }, { ...surroundings(event.target), inside });
    if (chord || action) event.preventDefault();
    if (action === "save") save();
    else if (action === "cancel") cancel();
  }

  // A save can finish after the editor was left: a newer editor may then be open, so it closes nothing
  // and marks nothing saved.
  let left = false;
  onDestroy(() => (left = true));

  async function save() {
    if (busy) return;
    // A note typed in a highlight's panel is part of what is saved.
    if (panelPending() && (!(await storePanels()) || busy || left)) return;
    const refocus = keepFocus();
    busy = true;
    problem = null;
    tags = withTags(tags, typedTag);
    typedTag = "";
    // A title left empty is made from the note, so saving never fails for want of one.
    const name = noteTitle(title, body, t("note.untitled"));
    try {
      if (start) {
        const text = body;
        revision = await api.updateNote(start.id, revision, name, text, tags);
        // The text names the notes' ids now, so the notes are stored after it. Each part stored leaves what is held, so
        // after a failure the editor stays open with the rest, and Save tries again.
        await storeHeld(
          draftNotes,
          text,
          (part) => api.setHighlightNotes(start.id, part),
          (part) => (draftNotes = without(draftNotes, part)),
        );
      }
      else await api.createNote(topic, name, body, tags);
      if (left) return lateWrite();
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      // Part of it may be stored.
      if (left) return lateWrite();
      problem = failure(e);
    }
    busy = false;
    await refocus();
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<!-- Nothing can be typed while saving: the editor closes after it, and would drop it. -->
<article class="panel" bind:this={root} inert={busy}>
  <h3>{start ? t("note.edit") : t("note.new")}</h3>
  <label>{t("note.title")} <input class="field" type="text" dir="auto" bind:value={title} placeholder={noteTitle("", body, t("note.untitled"))} /></label>
  <div>
  <div class="min-w-0">
  <!-- Invisible, not gone, in the preview: the switch below must not move under the pointer. -->
  <div class="mb-2 mt-3 flex flex-wrap items-center gap-1.5" class:invisible={view !== "edit"} role="toolbar" aria-label={t("note.formatting")}>
    {#each formats as { id }}
      {@const Icon = icons[id]}
      {@const label = t(`toolbar.${id}` as Key)}
      <button class="tool-btn" aria-label={label} title={label} onclick={() => apply(id)}>
        {#if Icon}<Icon size={16} />{:else}<strong>B</strong>{/if}
      </button>
    {/each}
    <select class="select-field" aria-label={t("note.insertCode")} onchange={insertBlock}>
      <option value="" disabled selected>{t("note.codeBlock")}</option>
      {#each codeLanguages as { name, tag }}
        <option value={tag}>{name}</option>
      {/each}
    </select>
  </div>
  <div class="note-pane">
  <div class="view-switch" role="tablist" aria-orientation="vertical" aria-label={t("note.views")}>
    {#each views as id}
      {@const label = id === "edit" ? t("common.edit") : t("note.preview")}
      <button
        role="tab"
        id="note-tab-{uid}-{id}"
        aria-label={label}
        title={label}
        aria-selected={view === id}
        aria-controls="note-panel-{uid}-{id}"
        tabindex={view === id ? 0 : -1}
        onclick={() => show(id)}
        onkeydown={tabKey}
      >{#if id === "edit"}<Pencil size={15} />{:else}<Eye size={15} />{/if}</button>
    {/each}
  </div>
  <!-- The editor stays mounted while the preview shows, so its text, cursor and undo history survive a switch. It keeps its
       room too: the page would otherwise get shorter, scroll, and move the switch. -->
  <div id="note-panel-{uid}-edit" role="tabpanel" aria-labelledby="note-tab-{uid}-edit" class:invisible={view !== "edit"}>
    <CodeEditor bind:value={body} bind:view={editor} label={t("note.body")} />
  </div>
  <div
    id="note-panel-{uid}-preview"
    role="tabpanel"
    aria-labelledby="note-tab-{uid}-preview"
    class:hidden={view !== "preview"}
    tabindex="0"
    class="note-preview max-h-[60vh] min-h-[16rem] overflow-auto rounded-md border border-dashed border-line pl-3"
  >{#if view === "preview"}<NoteHighlights itemId={start?.id} source={body} change={changeBody} {draftNotes} onNotes={holdNotes} />{/if}</div>
  </div>
  <TagInput bind:tags bind:pending={typedTag} readonly={busy} />
  </div>
  </div>
  {#if problem}
    <p class="text-bad">{problem.message}</p>
    <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
  {/if}
  <div class="actions">
    <button class="btn" onclick={cancel} aria-keyshortcuts="Escape"><X size={16} /> {t("common.cancel")}</button>
    <button class="btn-primary" onclick={save} disabled={busy} aria-keyshortcuts={mac ? "Meta+S" : "Control+S"}>
      <Save size={16} /> {t("common.save")}
    </button>
  </div>
  <p class="text-muted text-[.8rem]">{t("note.keys", { keys: saveKeys })}</p>
</article>
