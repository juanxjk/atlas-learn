<script lang="ts">
  import FileUp from "@lucide/svelte/icons/file-up";
  import { onDestroy, tick } from "svelte";
  import { failure, type Failure, type ImportCheck as Check, type ImportReport, type Topic } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import type { Key } from "../i18n/en";
  import FixRequest from "./FixRequest.svelte";
  import ImportCheck from "./ImportCheck.svelte";
  import { readImportFile } from "./importFile";
  import ImportPrompt from "./ImportPrompt.svelte";
  import { shownText } from "../ui/shownText";
  import { unsaved } from "../unsaved.svelte";

  const api = useApi();

  let {
    done,
    openTopic,
    topic = null,
    topics = [],
    scope = null,
  }: {
    done: () => void;
    openTopic: (id: number) => void;
    topic?: number | null;
    topics?: Topic[];
    scope?: "challenges" | null;
  } = $props();

  let json = $state("");
  /** The check on show, and the exact text it is of. */
  let checked = $state<{ check: Check; text: string; round: number } | null>(null);
  let report = $state<ImportReport | null>(null);
  let problem = $state<(Failure & { fix?: string | null }) | null>(null);
  /** Said when an import was refused because the data had changed. */
  let changed = $state("");
  let chosen = $state<string[] | null>(null);
  let busy = $state(false);
  let fileProblem = $state<Key | null>(null);
  /** Counts what was put in the box, so a late answer or a slow file never replaces something newer. */
  let input = 0;
  /** Counts file reads, so of two the later choice wins. */
  let reads = 0;
  let rounds = 0;
  /** The screen was left: a late answer must not touch what belongs to the next one. */
  let gone = false;
  let box: HTMLTextAreaElement;
  let picker: HTMLInputElement;

  // Asks before the pasted text is lost. A discard that left the screen open makes this raise the flag again.
  $effect(() => {
    void unsaved.discards;
    unsaved.pasted = json.trim() !== "";
  });
  onDestroy(() => {
    gone = true;
    unsaved.importing = false;
    unsaved.pasted = false;
    unsaved.pending = null;
  });

  /** Drops whatever was said about the text that was in the box. */
  function replaced() {
    input++;
    checked = null;
    report = null;
    problem = null;
    changed = "";
    fileProblem = null;
  }

  async function load(event: Event) {
    const field = event.target as HTMLInputElement;
    const file = field.files?.[0];
    // Cleared, so choosing the same file again (after fixing it) reads it again.
    field.value = "";
    if (!file) return;
    const mine = ++reads;
    const at = input;
    fileProblem = null;
    const read = await readImportFile(file);
    // A refused file leaves the text as it was, so only an accepted one drops what was said about it.
    if (mine !== reads || at !== input) return;
    if ("text" in read) {
      replaced();
      json = read.text;
    } else fileProblem = read.problem;
  }

  async function check() {
    if (busy || !json.trim()) return;
    replaced();
    const mine = input;
    const text = json;
    busy = true;
    try {
      const found = await api.importCheck(text);
      if (mine === input) checked = { check: found, text, round: ++rounds };
    } catch (e) {
      if (mine === input) problem = failure(e);
    }
    busy = false;
  }

  async function confirm(replace: boolean) {
    if (busy || !checked) return;
    const { check: found, text } = checked;
    const mine = input;
    busy = true;
    problem = null;
    changed = "";
    unsaved.importing = true;
    try {
      const result = await api.importContent(
        text,
        found.levels.some((level) => level.new),
        replace,
        found.seal,
      );
      // The topics still changed, so the workspace is told.
      if (gone) return done();
      unsaved.importing = false;
      // Text put in the box meanwhile is not what was imported, so it stays.
      if (json === text) json = "";
      checked = null;
      report = result;
      // A question about losing the paste, left open, has nothing left to ask.
      if (!json.trim()) unsaved.pending = null;
      done();
    } catch (e) {
      busy = false;
      if (gone) return;
      unsaved.importing = false;
      // An emptied box leaves a question about leaving with nothing to ask.
      if (!json.trim()) unsaved.pending = null;
      const refusal = failure(e);
      const stale = (e as { code?: unknown }).code === "changed_since_check";
      // The text was edited meanwhile: nothing about the old one is shown, only that it was not imported.
      if (mine !== input) changed = stale ? t("import.notImported") : `${t("import.notImported")} ${refusal.message}`;
      else if (stale) {
        await check();
        changed = checked ? refusal.message : t("import.notImported");
      } else problem = refusal;
      return;
    }
    busy = false;
  }

  async function edit() {
    replaced();
    await tick();
    box.focus();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    // A held key, a composition and a panel already open ask for nothing more. It never imports.
    if (event.repeat || event.isComposing || checked?.text === json) return;
    void check();
  }

  const focus = (node: HTMLElement) => node.focus();
</script>

<header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("workspace.import")}</h2></header>

<ImportPrompt {topic} {topics} {scope} bind:chosen />

<article class="panel flex flex-col gap-3">
  <h3 class="m-0">{t("import.step2")}</h3>
  <label class="m-0">
    {t("import.reply")}
    <textarea
      class="field font-mono text-[.85rem]"
      bind:this={box}
      bind:value={json}
      oninput={replaced}
      {onkeydown}
      rows="10"
      spellcheck="false"
      placeholder={t("import.paste")}
      aria-describedby="import-paste-hint"></textarea>
  </label>
  <p class="m-0 text-muted" id="import-paste-hint">{t("import.pasteHint")}</p>
  <input
    class="sr-only"
    type="file"
    accept=".json,application/json"
    tabindex="-1"
    aria-hidden="true"
    bind:this={picker}
    onchange={load}
  />
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button type="button" class="btn" onclick={() => picker.click()}>
      <FileUp size={16} aria-hidden="true" />
      {t("import.chooseFile")}
    </button>
    <button
      type="button"
      class="btn-primary"
      disabled={busy || !json.trim() || checked?.text === json}
      title={t("import.checkKeys")}
      aria-keyshortcuts="Meta+Enter Control+Enter"
      onclick={check}
    >
      {t("import.check")}
    </button>
  </div>
  {#if fileProblem}<p class="m-0 text-bad" role="alert">{t(fileProblem)}</p>{/if}
  {#if changed}<p class="m-0 text-bad" role="alert">{changed}</p>{/if}
  {#if problem}
    <div class="text-bad [overflow-wrap:anywhere]" role="alert">
      <p class="m-0">{problem.message}</p>
      <ul class="m-0">
        {#each problem.details as line}<li><bdi>{shownText(line, 300)}</bdi></li>{/each}
      </ul>
    </div>
    {#if problem.fix}{#key problem}<FixRequest text={problem.fix} />{/key}{/if}
    <div class="actions m-0"><button type="button" class="btn" onclick={edit}>{t("import.edit")}</button></div>
  {/if}
  {#if checked}
    {#key checked.round}
      <ImportCheck check={checked.check} {chosen} {busy} back={edit} {confirm} />
    {/key}
  {/if}
  {#if report}
    <section class="rounded-lg border border-line p-4">
      <h4 class="m-0 text-base" tabindex="-1" use:focus>{t("import.done")}</h4>
      <p class="m-0 text-good">
        {t("import.report", { added: report.added, updated: report.updated, unchanged: report.unchanged })}
        {#if report.duplicates}{t("import.duplicates", { count: report.duplicates })}{/if}
      </p>
      <div class="actions">
        <button type="button" class="btn" onclick={edit}>{t("import.another")}</button>
        <button type="button" class="btn-primary" onclick={() => openTopic(report!.topic_id)}>
          {t("import.openTopic")}
        </button>
      </div>
    </section>
  {/if}
</article>
