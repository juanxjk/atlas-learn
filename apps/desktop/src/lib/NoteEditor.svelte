<script lang="ts">
  import type { EditorView } from "@codemirror/view";
  import Heading from "@lucide/svelte/icons/heading-2";
  import Italic from "@lucide/svelte/icons/italic";
  import List from "@lucide/svelte/icons/list";
  import Save from "@lucide/svelte/icons/save";
  import Sigma from "@lucide/svelte/icons/sigma";
  import SquareCode from "@lucide/svelte/icons/square-code";
  import X from "@lucide/svelte/icons/x";
  import { failure, type Failure } from "./api";
  import { useApi } from "./context";
  import CodeEditor from "./CodeEditor.svelte";
  import Markdown from "./Markdown.svelte";
  import { editorKey, isSaveChord, surroundings } from "./shortcuts";
  import { codeLanguages } from "./languages";
  import { type Change, type Format, codeBlock, format, formats } from "./toolbar";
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
  let tags = $state(start?.tags.join(", ") ?? "");
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  let editor = $state<EditorView>();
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
    unsaved.dirty = JSON.stringify([title, body, tags]) !== initial;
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

  async function save() {
    if (busy) return;
    busy = true;
    problem = null;
    const list = tags.split(",").map((t) => t.trim()).filter(Boolean);
    try {
      if (start) await api.updateNote(start.id, start.revision, title, body, list);
      else await api.createNote(topic, title, body, list);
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
  <h3>{start ? "Edit note" : "New note"}</h3>
  <label>Title <input class="field" type="text" bind:value={title} /></label>
  <div class="mb-2 mt-3 flex flex-wrap gap-1.5" role="toolbar" aria-label="Formatting">
    {#each formats as { id, label }}
      {@const Icon = icons[id]}
      <button class="tool-btn" aria-label={label} title={label} onclick={() => apply(id)}>
        {#if Icon}<Icon size={16} />{:else}<strong>B</strong>{/if}
      </button>
    {/each}
    <select class="select-field" aria-label="Insert code block in a language" onchange={insertBlock}>
      <option value="" disabled selected>Code block…</option>
      {#each codeLanguages as { name, tag }}
        <option value={tag}>{name}</option>
      {/each}
    </select>
  </div>
  <div class="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-stretch gap-3 *:min-w-0 split">
    <CodeEditor bind:value={body} bind:view={editor} label="Note body" />
    <section class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3" aria-label="Preview"><Markdown source={body} /></section>
  </div>
  <label>Tags, separated by commas <input class="field" type="text" bind:value={tags} /></label>
  {#if problem}
    <p class="text-bad">{problem.message}</p>
    <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
  {/if}
  <div class="actions">
    <button class="btn" onclick={cancel} aria-keyshortcuts="Escape"><X size={16} /> Cancel</button>
    <button class="btn-primary" onclick={save} disabled={busy} aria-keyshortcuts={mac ? "Meta+S" : "Control+S"}>
      <Save size={16} /> Save
    </button>
  </div>
  <p class="text-muted text-[.8rem]">Keys: {saveKeys} saves. Esc cancels when you are not typing in a field.</p>
</article>
