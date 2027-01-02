<script lang="ts">
  import Save from "@lucide/svelte/icons/save";
  import X from "@lucide/svelte/icons/x";
  import { onDestroy, onMount } from "svelte";
  import { failure, type Drawing, type Failure } from "../api";
  import { useApi } from "../context";
  import { i18n, t } from "../i18n.svelte";
  import { type EditorHandle, mountEditor } from "./excalidraw/mount";
  import { isDark, sceneProblem, sceneSignature, sceneText } from "./excalidraw/scene";
  import { keepFocus } from "../keepFocus";
  import { lateWrite } from "../outside.svelte";
  import { isSaveChord } from "../shortcuts";
  import { leave, unsaved } from "../unsaved.svelte";

  const api = useApi();

  let {
    topic,
    drawing = null,
    close,
  }: { topic: number; drawing?: Drawing | null; close: (saved: boolean) => void } = $props();

  // The editor works on a copy taken when it opens.
  // svelte-ignore state_referenced_locally
  const start = drawing;
  let title = $state(start?.title ?? "");
  let problem = $state<Failure | null>(null);
  let busy = $state(false);
  /** Until the stored scene is in the editor, which is after `mountEditor` resolves. */
  let loading = $state(true);
  /** The stored scene cannot be opened, or the editor stopped: saving would put an empty canvas over it. */
  let broken = $state(false);
  /** How long the editor may take before the reader is told. It can still load after that. */
  const SLOW_MS = 20_000;
  let host: HTMLElement;
  let handle: EditorHandle | null = null;
  /** What the canvas held once it had loaded; `null` until then. */
  let baseline: string | null = null;
  let changed = $state(false);

  // svelte-ignore state_referenced_locally
  const firstTitle = title;
  $effect(() => {
    void unsaved.discards;
    unsaved.dirty = changed || title !== firstTitle;
  });

  onMount(() => {
    let gone = false;
    let initial: { elements?: unknown[]; viewBackgroundColor?: string; gridSize?: number | null } | undefined;
    if (start) {
      try {
        const parsed = JSON.parse(start.scene);
        if (!Array.isArray(parsed.elements)) throw new Error("no elements");
        initial = {
          elements: parsed.elements,
          viewBackgroundColor: parsed.appState?.viewBackgroundColor,
          gridSize: parsed.appState?.gridSize,
        };
      } catch {
        problem = { message: t("drawing.unreadable"), details: [] };
        broken = true;
        loading = false;
      }
    }
    // Excalidraw says nothing when it cannot load a scene: it stays loading. Nothing is saved meanwhile.
    const slow = setTimeout(() => {
      if (loading && !broken)
        problem = { message: t(start ? "drawing.unreadable" : "drawing.startFailed"), details: [] };
    }, SLOW_MS);
    const opening = broken
      ? null
      : mountEditor(host, {
          initial,
          theme: isDark() ? "dark" : "light",
          langCode: i18n.locale === "en" ? "en" : i18n.locale === "pt-BR" ? "pt-BR" : "es-ES",
          onChange: () => {
            if (!handle) return;
            if (loading) {
              loading = false;
              // What was said about a slow load no longer holds.
              problem = null;
            }
            const now = sceneSignature(handle.scene());
            // The first change is the editor loading, not the reader editing.
            if (baseline === null) baseline = now;
            else changed = now !== baseline;
          },
          onFail: (why) => {
            broken = true;
            loading = false;
            problem = { message: t("drawing.crashed"), details: [why] };
          },
        });
    opening?.then(
      (h) => {
        if (gone) h.unmount();
        else handle = h;
      },
      (e) => {
        broken = true;
        loading = false;
        problem = { message: t("drawing.startFailed"), details: [String(e)] };
      },
    );
    return () => {
      gone = true;
      clearTimeout(slow);
      handle?.unmount();
      unsaved.dirty = false;
      unsaved.pending = null;
    };
  });

  const mac = navigator.platform.startsWith("Mac");
  const cancel = () => leave(() => close(false));

  function onkey(event: KeyboardEvent) {
    if (!isSaveChord(event, mac)) return;
    event.preventDefault();
    void save();
  }

  // A save can finish after the editor was left: a newer editor may then be open, so it closes nothing
  // and marks nothing saved.
  let left = false;
  onDestroy(() => (left = true));

  async function save() {
    // While it loads the page already says so, or says what went wrong: an early Cmd+S changes neither.
    if (busy || broken || loading || !handle) return;
    problem = null;
    let scene;
    try {
      scene = handle.scene();
    } catch (e) {
      // The details keep what was thrown.
      problem = { message: t("drawing.loading"), details: [String(e)] };
      return;
    }
    const unsupported = sceneProblem(scene);
    if (unsupported) {
      problem = { message: unsupported, details: [] };
      return;
    }
    const refocus = keepFocus();
    busy = true;
    try {
      if (start) await api.updateDrawing(start.id, start.revision, title, sceneText(scene));
      else await api.createDrawing(topic, title, sceneText(scene));
      if (left) return lateWrite();
      unsaved.dirty = false;
      close(true);
    } catch (e) {
      problem = failure(e);
    }
    busy = false;
    await refocus();
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<article class="panel" inert={busy}>
  <h3>{start ? t("drawing.edit") : t("browse.newDrawing")}</h3>
  <label>{t("note.title")} <input class="field" type="text" bind:value={title} /></label>
  <div
    class="drawing-host mt-3 h-[70vh] min-h-96 overflow-hidden rounded-md border border-line"
    bind:this={host}
    aria-label={t("drawing.canvas")}
  ></div>
  {#if loading}<p class="text-muted">{t("drawing.loading")}</p>{/if}
  {#if problem}
    <p class="text-bad" role="alert">{problem.message}</p>
    <ul>
      {#each problem.details as line}<li>{line}</li>{/each}
    </ul>
  {/if}
  <div class="actions">
    <button class="btn" onclick={cancel}><X size={16} /> {t("common.cancel")}</button>
    <button
      class="btn-primary"
      onclick={save}
      disabled={busy || loading || broken}
      aria-keyshortcuts={mac ? "Meta+S" : "Control+S"}
    >
      <Save size={16} />
      {t("common.save")}
    </button>
  </div>
  <p class="text-muted text-[.8rem]">
    {t("drawing.keys", { keys: mac ? "Cmd+S" : "Ctrl+S" })}
  </p>
</article>
