<script lang="ts">
  import type { EditorView } from "@codemirror/view";
  import Heading from "@lucide/svelte/icons/heading-2";
  import Italic from "@lucide/svelte/icons/italic";
  import List from "@lucide/svelte/icons/list";
  import Save from "@lucide/svelte/icons/save";
  import Sigma from "@lucide/svelte/icons/sigma";
  import SquareCode from "@lucide/svelte/icons/square-code";
  import X from "@lucide/svelte/icons/x";
  import Clock from "@lucide/svelte/icons/clock";
  import { failure, type Failure, type HighlightChange } from "./api";
  import { useApi } from "./context";
  import { storeHeld, without } from "./heldNotes";
  import { i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import CodeEditor from "./CodeEditor.svelte";
  import NoteHighlights from "./NoteHighlights.svelte";
  import { noteTitle } from "./noteTitle";
  import { loadNoteView, type NoteView, saveNoteView } from "./noteView";
  import { editorKey, isInsertTimeChord, isSaveChord, surroundings } from "./shortcuts";
  import { codeLanguages } from "./languages";
  import { type Change, type Format, codeBlock, format, formats } from "./toolbar";
  import { insertTimeChange } from "./videoTime";
  import TagInput from "./TagInput.svelte";
  import VideoPanel from "./VideoPanel.svelte";
  import { leave, unsaved } from "./unsaved.svelte";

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
  // The video of the note being edited, if it has one: its player gives the time to write into the text.
  let panel = $state<VideoPanel>();
  let has = $state(false);
  let ready = $state(false);
  // One function for the life of the editor, so the buttons made from the preview never keep an old one.
  const seek = (seconds: number) => void panel?.seek(seconds);
  /**
   * Writes the video's time, `[m:ss]`, after the cursor, as one step of the editor's undo. With no player yet, one is
   * asked for instead.
   */
  function insertTime() {
    if (!editor || view !== "edit") return;
    if (!ready) {
      panel?.loadPlayer();
      return;
    }
    const change = insertTimeChange(editor.state, panel?.currentTime() ?? 0);
    if (change) editor.dispatch(change);
    editor.focus();
  }
  const uid = $props.id();
  let view = $state<NoteView>(loadNoteView());
  const views: NoteView[] = ["edit", "preview"];
  function show(next: NoteView, focus = false) {
    view = next;
    saveNoteView(next);
    if (focus) queueMicrotask(() => root.querySelector<HTMLElement>(`#note-tab-${uid}-${next}`)?.focus());
  }
  // The arrow keys move between the two tabs, as the tab pattern asks.
  function tabKey(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    show(event.key === "ArrowLeft" || event.key === "Home" ? "edit" : "preview", true);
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
    unsaved.dirty = JSON.stringify([title, body, tags]) !== initial || draftNotes.size > 0;
  });
  $effect(() => () => {
    unsaved.dirty = false;
    unsaved.pending = null;
  });

  const mac = navigator.platform.startsWith("Mac");
  const saveKeys = mac ? "Cmd+S" : "Ctrl+S";
  const timeKeys = mac ? "Option+T" : "Alt+T";
  let root: HTMLElement;
  const cancel = () => leave(() => close(false));

  function onkey(event: KeyboardEvent) {
    // The webview's own "save page" never applies here.
    const chord = isSaveChord(event, mac);
    const inside = event.target instanceof Node && root.contains(event.target);
    if (has && !busy && (inside || event.target === document.body) && isInsertTimeChord(event) && !surroundings(event.target).overlay) {
      // Before the text editor sees it, which would type the Mac's character for this key.
      event.preventDefault();
      event.stopPropagation();
      insertTime();
      return;
    }
    const action = editorKey(event, { busy, mac }, { ...surroundings(event.target), inside });
    if (chord || action) event.preventDefault();
    if (action === "save") save();
    else if (action === "cancel") cancel();
  }

  async function save() {
    if (busy) return;
    busy = true;
    problem = null;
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
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      problem = failure(e);
    }
    busy = false;
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<article class="panel" bind:this={root}>
  <h3>{start ? t("note.edit") : t("note.new")}</h3>
  <label>{t("note.title")} <input class="field" type="text" dir="auto" bind:value={title} placeholder={noteTitle("", body, t("note.untitled"))} /></label>
  <!-- With a video, the player and transcript are beside the text in a wide window (app.css). -->
  <div class={has ? "split video-edit" : ""}>
  {#if start}<div class="video-column mt-3"><VideoPanel bind:this={panel} bind:has bind:ready layout="editor" noteTitle={title} text={body} itemId={start.id} /></div>{/if}
  <div class="min-w-0">
  <div class="mb-2 mt-3 flex flex-wrap items-center gap-1.5">
    <div class="flex gap-1.5" role="tablist" aria-label={t("note.views")}>
      {#each views as id}
        <button
          class="btn"
          class:active={view === id}
          role="tab"
          id="note-tab-{uid}-{id}"
          aria-selected={view === id}
          aria-controls="note-panel-{uid}-{id}"
          tabindex={view === id ? 0 : -1}
          onclick={() => show(id)}
          onkeydown={tabKey}
        >{id === "edit" ? t("common.edit") : t("note.preview")}</button>
      {/each}
    </div>
    <div class="flex flex-wrap gap-1.5" class:hidden={view !== "edit"} role="toolbar" aria-label={t("note.formatting")}>
      {#each formats as { id }}
        {@const Icon = icons[id]}
        {@const label = t(`toolbar.${id}` as Key)}
        <button class="tool-btn" aria-label={label} title={label} onclick={() => apply(id)}>
          {#if Icon}<Icon size={16} />{:else}<strong>B</strong>{/if}
        </button>
      {/each}
      {#if has}
        <button class="tool-btn" type="button" aria-label={t("video.insertTime")} title="{t("video.insertTime")} ({timeKeys})" aria-keyshortcuts="Alt+T" onclick={insertTime}><Clock size={16} /></button>
      {/if}
      <select class="select-field" aria-label={t("note.insertCode")} onchange={insertBlock}>
        <option value="" disabled selected>{t("note.codeBlock")}</option>
        {#each codeLanguages as { name, tag }}
          <option value={tag}>{name}</option>
        {/each}
      </select>
    </div>
  </div>
  <!-- The editor stays mounted while hidden, so its text, cursor and undo history survive a switch. -->
  <div id="note-panel-{uid}-edit" role="tabpanel" aria-labelledby="note-tab-{uid}-edit" class:hidden={view !== "edit"}>
    <CodeEditor bind:value={body} bind:view={editor} label={t("note.body")} />
  </div>
  <div
    id="note-panel-{uid}-preview"
    role="tabpanel"
    aria-labelledby="note-tab-{uid}-preview"
    class:hidden={view !== "preview"}
    tabindex="0"
    class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3"
  >{#if view === "preview"}<NoteHighlights itemId={start?.id} source={body} change={changeBody} {draftNotes} onNotes={holdNotes} seek={has ? seek : undefined} />{/if}</div>
  <div>{t("editor.tags")} <TagInput bind:tags /></div>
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
  <p class="text-muted text-[.8rem]">{t("note.keys", { keys: saveKeys })}{#if has}{" "}{t("note.keys.video", { keys: timeKeys })}{/if}</p>
</article>
