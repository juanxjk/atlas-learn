<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import type { Snippet } from "svelte";
  import type { Language } from "../api";
  import { runLanguage } from "./codeDraft";
  import { MAX_RUN_BYTES, MAX_SAVE_BYTES, type EditorStatus } from "./codeStatus";
  import { editorPrefs, setWrap } from "./editorPrefs.svelte";
  import ExamplePicker from "./ExamplePicker.svelte";
  import { formatNumber, t } from "../i18n.svelte";
  import type { createRunSession } from "./runSession.svelte";
  import ScriptEditor from "./ScriptEditor.svelte";

  let {
    initial,
    language = "",
    filename = "",
    label,
    change,
    active = true,
    session,
    run,
    runLabel,
    runTitle,
    runBlocked = "",
    primary = true,
    compact = false,
    saved = false,
    examples,
    lead,
    before,
    after,
    ready,
  }: {
    initial: string;
    language?: string;
    filename?: string;
    label?: string;
    change: (text: string) => void;
    active?: boolean;
    session: ReturnType<typeof createRunSession>;
    /** What the Run button and Mod-Enter do. Nothing runs unless the user presses one of them. */
    run: () => void;
    runLabel?: string;
    runTitle?: string;
    /** Why Run is off, in words for the reader: the code is not allowed to run yet, or this file cannot. */
    runBlocked?: string;
    primary?: boolean;
    compact?: boolean;
    /** True for text that will be saved as a file, so the saved size limit is shown too. */
    saved?: boolean;
    /** Shows the Examples picker, after `lead`. `starter` is the text the screen begins with, which may be replaced without asking. Omitted, as on the challenge page, there is none. */
    examples?: { starter?: string; replaced?: (text: string) => void };
    /** The toolbar's left side, and what goes before and after the Stop and Run buttons. */
    lead?: Snippet;
    before?: Snippet;
    after?: Snippet;
    /** Told once, when the editor is there. */
    ready?: () => void;
  } = $props();

  const names: Record<Language, string> = { lua: "Lua", javascript: "JavaScript" };

  let status = $state<EditorStatus | null>(null);
  let editor: ScriptEditor | undefined = $state();
  let language_ = $derived(
    filename ? runLanguage(filename) : language === "lua" || language === "javascript" ? language : null,
  );
  let languageName = $derived(language_ ? names[language_] : t("status.plain"));
  let tooBigToRun = $derived((status?.bytes ?? 0) > MAX_RUN_BYTES);
  let tooBigToSave = $derived(saved && (status?.bytes ?? 0) > MAX_SAVE_BYTES);
  let blocked = $derived(
    runBlocked || (tooBigToRun ? t("status.tooBigToRun", { limit: formatNumber(MAX_RUN_BYTES) }) : ""),
  );
  let canRun = $derived(!session.running && !blocked);

  export function focus() {
    editor?.focus();
  }

  /** The editor's text, with its own line breaks; empty before the editor is there. */
  export function getText(): string {
    return editor?.getText() ?? "";
  }

  /** Puts `text` in place of everything, as one undoable change. False when there is no editor yet or the file is locked. */
  export function replaceText(text: string): boolean {
    return editor?.replaceText(text) ?? false;
  }
</script>

<div class="workbench flex min-h-0 flex-1 flex-col">
  <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2">
    <div class="flex flex-wrap items-center gap-2">
      {@render lead?.()}
      {#if examples}
        <ExamplePicker
          language={language_}
          starter={examples.starter}
          getText={() => editor?.getText() ?? ""}
          replace={(text) => {
            const done = editor?.replaceText(text) ?? false;
            if (done) examples.replaced?.(text);
            return done;
          }}
          busy={session.slow}
          locked={status?.lineBreak === "mixed"}
          inactive={!active}
          {compact}
        />
      {/if}
    </div>
    <div class="flex flex-wrap items-center justify-end gap-2">
      {@render before?.()}
      <button class={compact ? "btn-sm" : "btn"} onclick={() => session.stop()} disabled={!session.slow}>
        <Square size={15} />
        {t("scratch.stop")}
      </button>
      <button
        class={primary ? "btn-primary" : compact ? "btn-sm" : "btn"}
        onclick={run}
        disabled={!!blocked || session.slow}
        title={runTitle ?? t("scratch.runTitle")}
      >
        <Play size={15} />
        {session.slow ? t("scratch.running") : (runLabel ?? t("scratch.run"))}
      </button>
      {@render after?.()}
    </div>
  </div>
  {#if blocked}<p class="mt-0 mb-2 text-muted text-[.85rem]" role="note">{blocked}</p>{/if}
  <ScriptEditor
    bind:this={editor}
    {initial}
    {language}
    {filename}
    {label}
    {change}
    {active}
    wrap={editorPrefs.wrap}
    status={(next) => (status = next)}
    run={canRun ? run : undefined}
    {ready}
  >
    {#snippet below()}
      <div class="statusbar" role="group" aria-label={t("status.region")}>
        <span>{languageName}</span>
        {#if status}
          <span>{t("status.line", { line: formatNumber(status.line), column: formatNumber(status.column) })}</span>
          <span>{status.lineBreak === "mixed" ? t("status.mixed") : status.lineBreak}</span>
          <span class={tooBigToRun || tooBigToSave ? "text-bad" : ""}>
            {t("status.size", { bytes: formatNumber(status.bytes) })}
          </span>
          {#if tooBigToSave}<span class="text-bad">
              {t("status.tooBigToSave", { limit: formatNumber(MAX_SAVE_BYTES) })}
            </span>{/if}
        {/if}
        <label class="ml-auto inline-flex items-center gap-1.5">
          <input
            type="checkbox"
            checked={editorPrefs.wrap}
            onchange={(event) => setWrap(event.currentTarget.checked)}
          />
          {t("status.wrap")}
        </label>
      </div>
    {/snippet}
  </ScriptEditor>
</div>
