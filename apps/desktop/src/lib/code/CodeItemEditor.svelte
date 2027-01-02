<script lang="ts">
  import FilePlus from "@lucide/svelte/icons/file-plus";
  import Save from "@lucide/svelte/icons/save";
  import X from "@lucide/svelte/icons/x";
  import { onDestroy, onMount, tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { failure, type CodeContent, type CodeFile, type CodeItem, type Failure, type Outcome } from "../api";
  import { consentKey } from "./codeConsent";
  import {
    MAX_FILES,
    checkFileName,
    draftChanged,
    fileChanged,
    fromDraft,
    newFile,
    runLanguage,
    setFirstLanguage,
    toDraft,
    type DraftFile,
  } from "./codeDraft";
  import CodeWorkbench from "./CodeWorkbench.svelte";
  import ConsentGate from "./ConsentGate.svelte";
  import { useApi } from "../context";
  import { drafts } from "../drafts.svelte";
  import type { Key } from "../i18n/en";
  import { t } from "../i18n.svelte";
  import Markdown from "../markdown/Markdown.svelte";
  import { keepFocus } from "../keepFocus";
  import { lateWrite } from "../outside.svelte";
  import { profiles } from "../profiles/profiles.svelte";
  import RunOutput from "./RunOutput.svelte";
  import { createRunSession } from "./runSession.svelte";
  import TagInput from "../ui/TagInput.svelte";
  import { withTags } from "../ui/tags";
  import { editorKey, isSaveChord, surroundings } from "../shortcuts";
  import { leave, unsaved } from "../unsaved.svelte";

  const api = useApi();

  let {
    topic,
    item = null,
    files,
    close,
  }: {
    topic: number;
    item?: CodeItem | null;
    /** For a new item: the files it starts with (the code of a note's block), as if it had been opened with them. */
    files?: CodeFile[];
    close: (saved: boolean) => void;
  } = $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = item;
  // svelte-ignore state_referenced_locally
  const given: CodeContent | undefined =
    !start && files?.length
      ? { type: "code", title: "", description: "", tags: [], files: files.map((f) => ({ ...f })) }
      : undefined;
  let draft = $state(toDraft(start?.content ?? given));
  // What it was opened with: given files are not an edit, so Cancel asks nothing until they change.
  const opened = toDraft(start?.content ?? given);
  // A new item starts with a title, so a quick snippet needs none typed. It is not an edit, and typing replaces it.
  if (!start) opened.title = draft.title = t("code.defaultTitle");
  let typedTag = $state("");
  let selected = $state(0);
  let file = $derived(draft.files.find((f) => f.id === selected) ?? draft.files[0]);
  /** Files whose editor has been opened. Each keeps its own cursor and undo history until the file is deleted. */
  const visited = new SvelteSet<number>([0]);
  /** The editor of each file that has one. */
  const editors: Record<number, CodeWorkbench | undefined> = $state({});
  /** The file a close is being confirmed for. */
  let removing = $state<number | null>(null);
  /** The file whose name is being edited in its tab, the text so far, the name it had, and why the text is refused. */
  let renaming = $state<number | null>(null);
  let renameText = $state("");
  let renameWas = "";
  let renameError = $state<Key | null>(null);
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  let root: HTMLElement;
  let titleInput: HTMLInputElement;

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
  const blockedFor = (f: DraftFile) =>
    !runLanguage(f.name) ? t("run.notRunnable") : ticked ? "" : t("runner.mustTick");

  async function runFile(f: DraftFile) {
    const language = runLanguage(f.name);
    // Only the file on show runs: a key pressed while focus is still in a hidden editor must not run that one.
    if (!language || !ticked || session.running || f.id !== file.id) return;
    // The label changes with the output under it, never before.
    const name = f.name;
    const done = await session.script(language, f.content, () => {
      ranFile = name;
      outcome = null;
    });
    ranFile = name;
    outcome = done ?? null;
  }

  // Leaving the editor does not leave a script behind.
  onDestroy(() => session.dispose());

  // The editor replaces the list, which may have been scrolled far down.
  onMount(() => {
    titleInput.focus();
    if (!start) titleInput.select();
  });

  let anyChanged = $derived(draftChanged(opened, draft));
  /** A name typed in a tab and not yet given to its file is unsaved text too. */
  const halfNamed = () =>
    renaming !== null && renameText.normalize("NFC") !== draft.files.find((f) => f.id === renaming)?.name;
  $effect(() => {
    void unsaved.discards;
    unsaved.dirty = anyChanged || halfNamed() || withTags(draft.tags, typedTag).length !== draft.tags.length;
  });
  $effect(() => () => {
    unsaved.dirty = false;
    unsaved.pending = null;
  });

  function select(id: number) {
    selected = id;
    visited.add(id);
    removing = null;
  }

  const focusTab = async (id: number) => {
    await tick();
    root.querySelector<HTMLElement>(`[data-file="${id}"]`)?.focus();
  };

  /**
   * Moves to the file `step` places away, wrapping round. `focus` is what takes the focus there: its tab or its
   * editor, as what had it may be hidden or gone, and a key pressed next would reach nothing.
   */
  async function move(step: number, focus?: "tab" | "editor") {
    const at = draft.files.findIndex((f) => f.id === file.id);
    const next = draft.files[(at + step + draft.files.length) % draft.files.length];
    select(next.id);
    if (focus === "tab") void focusTab(next.id);
    else if (focus === "editor") {
      await tick();
      editors[next.id]?.focus();
    }
  }

  async function startRename(id: number, from?: string) {
    const target = draft.files.find((f) => f.id === id);
    if (!target) return;
    if (renaming !== null && renaming !== id && !commitRename()) return;
    select(id);
    renaming = id;
    renameWas = from ?? target.name;
    renameText = target.name;
    renameError = null;
    await tick();
    const input = root.querySelector<HTMLInputElement>(`input[data-rename="${id}"]`);
    input?.focus();
    input?.select();
  }

  /** Gives the file its new name when it is valid and ends the rename. False when it is refused, and the rename goes on. */
  function commitRename(): boolean {
    if (renaming === null) return true;
    const id = renaming;
    const why = checkFileName(renameText, draft.files, id);
    if (why) {
      renameError = why;
      return false;
    }
    const target = draft.files.find((f) => f.id === id);
    if (target) target.name = renameText.normalize("NFC");
    renaming = null;
    renameError = null;
    return true;
  }

  function revertRename() {
    if (renaming === null) return;
    const id = renaming;
    const target = draft.files.find((f) => f.id === id);
    if (target) target.name = renameWas;
    renaming = null;
    renameError = null;
  }

  async function add() {
    if (renaming !== null && !commitRename()) return;
    const added = newFile(draft.files);
    draft.files.push(added);
    await startRename(added.id);
  }

  function askClose(id: number) {
    if (draft.files.length < 2) return;
    if (renaming !== null && !commitRename()) return;
    removing = id;
    void tick().then(() => root.querySelector<HTMLElement>(".confirm-file .btn")?.focus());
  }

  function keepFile() {
    const id = removing;
    removing = null;
    if (id !== null) void focusTab(id);
  }

  function remove() {
    const id = removing;
    removing = null;
    const at = draft.files.findIndex((f) => f.id === id);
    if (at < 0 || draft.files.length < 2) return;
    const wasOpen = draft.files[at].id === file.id;
    draft.files.splice(at, 1);
    visited.delete(id!);
    const next = wasOpen ? draft.files[Math.min(at, draft.files.length - 1)] : file;
    select(next.id);
    void focusTab(next.id);
  }

  /** First strong isolate and pop: a right-to-left or odd name cannot reorder the sentence around it. */
  const isolate = (name: string) => String.fromCharCode(0x2068) + name + String.fromCharCode(0x2069);

  const mac = navigator.platform.startsWith("Mac");
  const saveKeys = mac ? "Cmd+S" : "Ctrl+S";
  const cancel = () => leave(() => close(false));

  function onkey(event: KeyboardEvent) {
    // Ctrl-PageUp and Ctrl-PageDown switch file, as they switch tabs elsewhere.
    if (event.ctrlKey && !event.altKey && !event.metaKey && (event.key === "PageDown" || event.key === "PageUp")) {
      if (event.target instanceof Element && root.contains(event.target)) {
        event.preventDefault();
        const from = event.target.closest('[role="tabpanel"]')
          ? "editor"
          : event.target.closest("[data-file], [data-rename]")
            ? "tab"
            : undefined;
        if (!commitRename()) return;
        void move(event.key === "PageDown" ? 1 : -1, from);
      }
      return;
    }
    // The webview's own "save page" never applies here.
    const chord = isSaveChord(event, mac);
    const inside = event.target instanceof Node && root.contains(event.target);
    const action = editorKey(event, { busy, mac }, { ...surroundings(event.target), inside });
    if (chord || action) event.preventDefault();
    if (action === "save") void save();
    else if (action === "cancel") cancel();
  }

  // A save can finish after the editor was left: a newer editor may then be open, so it closes nothing
  // and marks nothing saved.
  let left = false;
  onDestroy(() => (left = true));

  async function save() {
    if (busy) return;
    // A name still being typed is saved with the rest; a refused one holds the save, and stays to be corrected.
    if (!commitRename()) {
      root.querySelector<HTMLElement>(`input[data-rename="${renaming}"]`)?.focus();
      return;
    }
    const refocus = keepFocus();
    busy = true;
    problem = null;
    draft.tags = withTags(draft.tags, typedTag);
    typedTag = "";
    try {
      const content = fromDraft(draft);
      if (start) await api.updateItem(start.id, start.revision, content);
      else await api.createCode(topic, content);
      if (left) return lateWrite();
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      if (left) return;
      problem = failure(e);
      // A complaint about the title, the description or the tags must not hide behind a folded header.
      if (problem.details.some((line) => !line.startsWith("file"))) metaOpen = true;
    }
    busy = false;
    await refocus();
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<article class="panel code-page" class:folded={!metaOpen} bind:this={root} inert={busy}>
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
      <section
        class="max-h-[60vh] overflow-auto rounded-md border border-dashed border-line px-3"
        aria-label={t("code.descriptionPreview")}
      >
        <Markdown source={draft.description} />
      </section>
    {/if}
    <TagInput bind:tags={draft.tags} bind:pending={typedTag} readonly={busy} />
    {#if !start && !given}
      <label class="inline-block">
        {t("code.language")}
        <select
          class="select-field ml-1.5"
          value={draft.files[0]?.name.toLowerCase().endsWith(".js") ? "javascript" : "lua"}
          onchange={(event) =>
            setFirstLanguage(draft.files, event.currentTarget.value === "javascript" ? "javascript" : "lua")}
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
          <li role="presentation" class="file-item" class:active={f.id === file.id}>
            {#if renaming === f.id}
              <input
                class="file-rename"
                type="text"
                data-rename={f.id}
                aria-label={t("code.fileName")}
                aria-invalid={renameError ? "true" : undefined}
                aria-describedby={renameError ? "file-rename-error" : undefined}
                spellcheck="false"
                autocapitalize="off"
                autocorrect="off"
                bind:value={renameText}
                oninput={() => (renameError = null)}
                onblur={() => {
                  // A refused name stays to be corrected (Escape reverts it). With nothing typed there is nothing to keep.
                  if (renaming === f.id && !commitRename() && (!renameText || renameText === f.name)) revertRename();
                }}
                onkeydown={(event) => {
                  if (event.isComposing) return;
                  if (event.key === "Enter") {
                    event.preventDefault();
                    if (commitRename()) void focusTab(f.id);
                  } else if (event.key === "Escape") {
                    event.preventDefault();
                    event.stopPropagation();
                    revertRename();
                    void focusTab(f.id);
                  }
                }}
              />
            {:else}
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
                ondblclick={() => startRename(f.id)}
                onkeydown={(event) => {
                  if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
                    event.preventDefault();
                    void move(event.key === "ArrowRight" ? 1 : -1, "tab");
                  } else if (event.key === "F2") {
                    event.preventDefault();
                    void startRename(f.id);
                  } else if (event.key === "Delete") {
                    event.preventDefault();
                    askClose(f.id);
                  }
                }}
              >
                <bdi class="truncate">{f.name || t("code.noName")}</bdi>
                {#if fileChanged(opened, f)}<span aria-hidden="true">●</span><span class="sr-only">
                    {t("code.fileUnsaved")}
                  </span>{/if}
              </button>
            {/if}
            {#if draft.files.length > 1}
              <button
                class="file-close"
                aria-label={t("code.closeFile", { name: isolate(f.name) })}
                title={t("code.deleteFile")}
                onclick={() => askClose(f.id)}
              >
                <X size={13} />
              </button>
            {/if}
          </li>
        {/each}
      </ul>
      <button class="file-add" onclick={add} disabled={draft.files.length >= MAX_FILES} title={t("code.addFile")}>
        <FilePlus size={15} /><span class="sr-only">{t("code.addFile")}</span>
      </button>
    </div>
    {#if renameError}<p id="file-rename-error" class="text-bad my-1 text-[.85rem]" role="alert">
        {t(renameError)}
      </p>{/if}
  </div>
  <div class="code-split">
    <div class="file">
      {#if removing !== null}
        {@const doomed = draft.files.find((f) => f.id === removing)}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div
          class="confirm-file"
          role="alertdialog"
          aria-label={t("code.deleteFile")}
          tabindex="-1"
          onkeydown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              keepFile();
            }
          }}
        >
          <span>{t("code.deleteAsk", { name: isolate(doomed?.name ?? "") })}</span>
          <button class="btn" onclick={keepFile}>{t("code.keep")}</button>
          <button class="btn-primary" onclick={remove}>{t("common.delete")}</button>
        </div>
      {/if}
      <!-- Every file opened so far keeps its own editor, hidden while another file shows, so cursor and undo survive a switch. -->
      {#each draft.files as f (f.id)}
        {#if visited.has(f.id)}
          <div role="tabpanel" id="file-panel-{f.id}" aria-labelledby="file-tab-{f.id}" hidden={f.id !== file.id}>
            <CodeWorkbench
              bind:this={editors[f.id]}
              initial={f.content}
              filename={f.name}
              label={t("code.fileContent")}
              active={f.id === file.id}
              change={(text) => (f.content = text)}
              {session}
              run={() => runFile(f)}
              runBlocked={blockedFor(f)}
              saved
              examples={{}}
            />
          </div>
        {/if}
      {/each}
    </div>
    <RunOutput
      {outcome}
      error={session.error}
      title={ranFile ? t("code.outputOf", { name: isolate(ranFile) }) : undefined}
    />
  </div>

  {#if problem}
    <div role="alert">
      <p class="text-bad">{problem.message}</p>
      <ul>
        {#each problem.details as line}<li>{line}</li>{/each}
      </ul>
    </div>
  {/if}
  <div class="actions">
    <button class="btn" onclick={cancel} aria-keyshortcuts="Escape"><X size={16} /> {t("common.cancel")}</button>
    <button class="btn-primary" onclick={save} disabled={busy} aria-keyshortcuts={mac ? "Meta+S" : "Control+S"}>
      <Save size={16} />
      {t("common.save")}
    </button>
  </div>
  <p class="text-muted text-[.8rem]">{t("code.keys", { keys: saveKeys })}</p>
</article>
