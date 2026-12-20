<script lang="ts">
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import Save from "@lucide/svelte/icons/save";
  import Trash from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import { onDestroy, onMount, tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { failure, type CodeItem, type Failure, type Outcome } from "./api";
  import { consentKey } from "./codeConsent";
  import { MAX_FILES, draftChanged, fileChanged, fromDraft, newFile, runLanguage, setFirstLanguage, toDraft, type DraftFile } from "./codeDraft";
  import CodeWorkbench from "./CodeWorkbench.svelte";
  import ConsentGate from "./ConsentGate.svelte";
  import { useApi } from "./context";
  import { drafts } from "./drafts.svelte";
  import { t } from "./i18n.svelte";
  import Markdown from "./Markdown.svelte";
  import { profiles } from "./profiles.svelte";
  import RunOutput from "./RunOutput.svelte";
  import { createRunSession } from "./runSession.svelte";
  import TagInput from "./TagInput.svelte";
  import { editorKey, isSaveChord, surroundings } from "./shortcuts";
  import { leave, unsaved } from "./unsaved.svelte";

  const api = useApi();

  let { topic, item = null, close }: { topic: number; item?: CodeItem | null; close: (saved: boolean) => void } =
    $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = item;
  let draft = $state(toDraft(start?.content));
  const opened = toDraft(start?.content);
  // A new item starts with a title, so a quick snippet needs none typed. It is not an edit, and typing replaces it.
  if (!start) opened.title = draft.title = t("code.defaultTitle");
  let selected = $state(0);
  let file = $derived(draft.files.find((f) => f.id === selected) ?? draft.files[0]);
  /** Files whose editor has been opened. Each keeps its own cursor and undo history until the file is deleted. */
  const visited = new SvelteSet<number>([0]);
  let removing = $state(false);
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  let root: HTMLElement;
  let titleInput: HTMLInputElement;
  let nameInput: HTMLInputElement;

  /** The title, description and tags fold away to leave the room to the code. */
  let metaOpen = $state(true);

  // Running: only the file the user is looking at, only on Run or Mod-Enter, only through the runner.
  const session = createRunSession();
  let outcome = $state<Outcome | null>(null);
  /** The name the file had when the run started, so the output keeps saying whose it is after a rename. */
  let ranFile = $state("");
  // Code the user made here runs freely. Code that came in any other way (an import, a study from GitHub, an example) runs after they say they read it.
  const own = start === null || start.own === true;
  const consentId = start ? consentKey(profiles.list?.active ?? "", start.id, start.revision, start.content.files) : "";
  let ticked = $derived(own || drafts.accepted[consentId] === true);
  const blockedFor = (f: DraftFile) => (!runLanguage(f.name) ? t("run.notRunnable") : ticked ? "" : t("runner.mustTick"));

  async function runFile(f: DraftFile) {
    const language = runLanguage(f.name);
    if (!language || !ticked || session.running) return;
    ranFile = f.name;
    outcome = null;
    outcome = (await session.script(language, f.content)) ?? null;
  }

  // Leaving the editor does not leave a script behind.
  onDestroy(() => session.dispose());

  // The editor replaces the list, which may have been scrolled far down.
  onMount(() => {
    titleInput.focus();
    if (!start) titleInput.select();
  });

  let anyChanged = $derived(draftChanged(opened, draft));
  $effect(() => {
    unsaved.dirty = anyChanged;
  });
  $effect(() => () => {
    unsaved.dirty = false;
    unsaved.pending = null;
  });

  function select(id: number) {
    selected = id;
    visited.add(id);
    removing = false;
  }

  /** Moves to the file `step` places away, wrapping round, and focuses its tab when asked. */
  async function move(step: number, focus = false) {
    const at = draft.files.findIndex((f) => f.id === file.id);
    const next = draft.files[(at + step + draft.files.length) % draft.files.length];
    select(next.id);
    if (focus) {
      await tick();
      root.querySelector<HTMLElement>(`[data-file="${next.id}"]`)?.focus();
    }
  }

  async function add() {
    const added = newFile(draft.files);
    draft.files.push(added);
    select(added.id);
    await tick();
    nameInput.focus();
    nameInput.select();
  }

  function remove() {
    const at = draft.files.findIndex((f) => f.id === file.id);
    draft.files.splice(at, 1);
    select(draft.files[Math.min(at, draft.files.length - 1)].id);
  }

  /** First strong isolate and pop: a right-to-left or odd name cannot reorder the sentence around it. */
  const isolate = (name: string) => String.fromCharCode(0x2068) + name + String.fromCharCode(0x2069);

  const mac = navigator.platform.startsWith("Mac");
  const saveKeys = mac ? "Cmd+S" : "Ctrl+S";
  const cancel = () => leave(() => close(false));

  function onkey(event: KeyboardEvent) {
    // Ctrl-PageUp and Ctrl-PageDown switch file, as they switch tabs elsewhere.
    if (event.ctrlKey && !event.altKey && !event.metaKey && (event.key === "PageDown" || event.key === "PageUp")) {
      if (event.target instanceof Node && root.contains(event.target)) {
        event.preventDefault();
        move(event.key === "PageDown" ? 1 : -1);
      }
      return;
    }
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
    try {
      const content = fromDraft(draft);
      if (start) await api.updateItem(start.id, start.revision, content);
      else await api.createCode(topic, content);
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      problem = failure(e);
      // A complaint about the title, the description or the tags must not hide behind a folded header.
      if (problem.details.some((line) => !line.startsWith("file"))) metaOpen = true;
    }
    busy = false;
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<article class="panel code-page" class:folded={!metaOpen} bind:this={root}>
  <div class="flex items-center justify-between gap-2">
    <h3 class="m-0">{start ? t("code.edit") : t("code.new")}</h3>
    <button class="btn-sm" aria-expanded={metaOpen} aria-controls="code-details" onclick={() => (metaOpen = !metaOpen)}>
      {metaOpen ? t("code.hideDetails") : t("code.showDetails")}
    </button>
  </div>
  {#if !metaOpen}<p class="my-1 text-muted [overflow-wrap:anywhere]">{draft.title}</p>{/if}
  <div id="code-details" hidden={!metaOpen}>
    <p class="text-muted text-[.8rem]">{t("code.intro")}</p>
    <label>{t("code.title")} <input class="field" type="text" bind:value={draft.title} bind:this={titleInput} /></label>
    <label>{t("code.description")} <textarea class="field" rows="3" bind:value={draft.description}></textarea></label>
    {#if draft.description.trim()}
      <section class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3" aria-label={t("code.descriptionPreview")}><Markdown source={draft.description} /></section>
    {/if}
    <div>{t("editor.tags")} <TagInput bind:tags={draft.tags} /></div>
    {#if !start}
      <label class="inline-block">
        {t("code.language")}
        <select
          class="select-field ml-1.5"
          value={draft.files[0]?.name.toLowerCase().endsWith(".js") ? "javascript" : "lua"}
          onchange={(event) => setFirstLanguage(draft.files, event.currentTarget.value === "javascript" ? "javascript" : "lua")}
        >
          <option value="lua">Lua</option>
          <option value="javascript">JavaScript</option>
        </select>
      </label>
    {/if}
  </div>
  {#if !own}
    <ConsentGate
      heading={t("code.consentHeading")}
      body={t("code.consentBody")}
      label={t("code.accept")}
      accepted={ticked}
      accept={(v) => (drafts.accepted[consentId] = v)}
    />
  {/if}

  <div class="code-work">
    <div class="files">
      <ul role="tablist" aria-orientation="horizontal" aria-label={t("code.files")}>
        {#each draft.files as f (f.id)}
          <li role="presentation">
            <button
              class="file-tab"
              class:active={f.id === file.id}
              role="tab"
              id="file-tab-{f.id}"
              data-file={f.id}
              aria-selected={f.id === file.id}
              aria-controls="file-panel-{f.id}"
              tabindex={f.id === file.id ? 0 : -1}
              title={f.name}
              onclick={() => select(f.id)}
              onkeydown={(event) => {
                if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
                  event.preventDefault();
                  move(event.key === "ArrowRight" ? 1 : -1, true);
                }
              }}
            >
              <bdi class="truncate">{f.name || t("code.noName")}</bdi>
              {#if fileChanged(opened, f)}<span aria-hidden="true">●</span><span class="sr-only">{t("code.fileUnsaved")}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      <button class="file-add" onclick={add} disabled={draft.files.length >= MAX_FILES} title={t("code.addFile")}>
        <FilePlus size={15} /><span class="sr-only">{t("code.addFile")}</span>
      </button>
    </div>
  </div>
  <div class="code-split">
    <div class="file">
      <div class="file-bar">
        <label>{t("code.fileName")} <input class="field" type="text" bind:value={file.name} bind:this={nameInput} spellcheck="false" autocapitalize="off" autocorrect="off" /></label>
        <button class="btn" onclick={() => (removing = true)} disabled={draft.files.length < 2}><Trash size={15} /> {t("code.deleteFile")}</button>
      </div>
      {#if removing}
        <div class="confirm-file" role="alertdialog" aria-label={t("code.deleteFile")}>
          <span>{t("code.deleteAsk", { name: isolate(file.name) })}</span>
          <button class="btn" onclick={() => (removing = false)}>{t("code.keep")}</button>
          <button class="btn-primary" onclick={remove}>{t("common.delete")}</button>
        </div>
      {/if}
      <!-- Every file opened so far keeps its own editor, hidden while another file shows, so cursor and undo survive a switch. -->
      {#each draft.files as f (f.id)}
        {#if visited.has(f.id)}
          <div role="tabpanel" id="file-panel-{f.id}" aria-labelledby="file-tab-{f.id}" hidden={f.id !== file.id}>
            <CodeWorkbench
              initial={f.content}
              filename={f.name}
              label={t("code.fileContent")}
              active={f.id === file.id}
              change={(text) => (f.content = text)}
              {session}
              run={() => runFile(f)}
              runBlocked={blockedFor(f)}
              saved
            />
          </div>
        {/if}
      {/each}
    </div>
    <RunOutput {outcome} error={session.error} title={ranFile ? t("code.outputOf", { name: isolate(ranFile) }) : undefined} />
  </div>

  {#if problem}
    <div role="alert">
      <p class="text-bad">{problem.message}</p>
      <ul>{#each problem.details as line}<li>{line}</li>{/each}</ul>
    </div>
  {/if}
  <div class="actions">
    <button class="btn" onclick={cancel} aria-keyshortcuts="Escape"><X size={16} /> {t("common.cancel")}</button>
    <button class="btn-primary" onclick={save} disabled={busy} aria-keyshortcuts={mac ? "Meta+S" : "Control+S"}>
      <Save size={16} /> {t("common.save")}
    </button>
  </div>
  <p class="text-muted text-[.8rem]">{t("code.keys", { keys: saveKeys })}</p>
</article>
