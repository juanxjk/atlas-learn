<script lang="ts">
  import { onMount, tick } from "svelte";
  import { backupsApi, failure, type BackupForm, type BackupPreview, type ImportedStudy } from "../api";
  import { formatDate, t } from "../i18n.svelte";
  import { lastStudied } from "./profile-figures";
  import { loadProfiles, switchProfile } from "./profiles.svelte";

  let { close, restored }: { close: () => void; restored: () => void } = $props();

  let preview = $state<BackupPreview | null>(null);
  let made = $state<ImportedStudy | null>(null);
  let error = $state("");
  /** What is being waited for, or "". */
  let working = $state<"" | "checking" | "restoring">("");
  let dialog: HTMLDialogElement;
  let zip: HTMLButtonElement | undefined = $state();
  let heading: HTMLHeadingElement | undefined = $state();
  let done: HTMLParagraphElement | undefined = $state();
  let gone = false;

  onMount(() => {
    dialog.showModal();
    zip?.focus();
    return () => (gone = true);
  });

  async function choose(form: BackupForm) {
    if (working) return;
    working = "checking";
    preview = null;
    error = "";
    try {
      const found = await backupsApi.restorePreview(form, t(form === "zip" ? "restore.pickZip" : "restore.pickFolder"));
      if (gone) return;
      preview = found;
      // Focus goes to what was found, never to the button that restores it.
      await tick();
      heading?.focus();
    } catch (e) {
      error = failure(e).message;
    }
    working = "";
  }

  async function restore() {
    if (working || !preview) return;
    working = "restoring";
    error = "";
    try {
      made = await backupsApi.restore(preview.token);
      preview = null;
      await loadProfiles();
      restored();
      await tick();
      done?.focus();
    } catch (e) {
      // The copy that was checked is gone with the failure: it has to be chosen again.
      preview = null;
      error = failure(e).message;
    }
    working = "";
  }

  /** Closing drops the checked copy, also one that is still being made. */
  function leave() {
    gone = true;
    if (!made) void backupsApi.cancel().catch(() => {});
    close();
  }

  function switchToIt() {
    if (!made) return;
    switchProfile(made.id);
    dialog.close();
  }

  const kinds = $derived(
    preview?.figures
      ? (
          [
            ["github.notes", preview.figures.notes],
            ["github.cards", preview.figures.cards],
            ["github.questions", preview.figures.questions],
            ["github.challenges", preview.figures.challenges],
            ["github.codeFiles", preview.figures.code],
            ["github.drawings", preview.figures.drawings],
          ] as const
        ).filter(([, count]) => count > 0)
      : [],
  );
</script>

<!-- A restore cannot be stopped half way, so Escape waits for it. A check can be left. -->
<dialog
  class="w-[min(34rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={leave}
  oncancel={(e) => working === "restoring" && e.preventDefault()}
  aria-labelledby="restore-title"
>
  <h3 class="mt-0" id="restore-title">{t("restore.title")}</h3>

  <p class="m-0 text-muted text-[.85rem]" role="status">
    {working === "checking" ? t("restore.checking") : working === "restoring" ? t("restore.restoring") : ""}
  </p>

  {#if made}
    <p class="[overflow-wrap:anywhere]" tabindex="-1" bind:this={done}>{t("restore.done", { name: made.name })}</p>
    <div class="actions">
      <button class="btn" type="button" onclick={() => dialog.close()}>{t("github.close")}</button>
      <button class="btn-primary" type="button" onclick={switchToIt}>{t("github.switch")}</button>
    </div>
  {:else}
    <div class="flex flex-wrap gap-2">
      <button class="btn" type="button" bind:this={zip} disabled={!!working} onclick={() => choose("zip")}>
        {t("restore.chooseZip")}
      </button>
      <button class="btn" type="button" disabled={!!working} onclick={() => choose("folder")}>
        {t("restore.chooseFolder")}
      </button>
    </div>
    {#if preview}
      <section aria-labelledby="restore-found">
        <h4 class="mb-1 [overflow-wrap:anywhere]" id="restore-found" tabindex="-1" bind:this={heading}>
          {preview.name}
        </h4>
        {#if preview.made_at !== null}
          <p class="m-0">
            {t("restore.madeAt", {
              date: formatDate(preview.made_at * 1000, { dateStyle: "medium", timeStyle: "short" }),
            })}
          </p>
        {/if}
        {#if preview.app}<p class="m-0 text-muted text-[.85rem]">
            {t("restore.madeWith", { version: preview.app })}
          </p>{/if}
        {#if preview.figures}
          <p class="mb-1">{t("count.topics", { count: preview.figures.topics })}</p>
          <ul class="mt-0">
            {#each kinds as [key, count] (key)}<li>{t(key, { count })}</li>{/each}
          </ul>
          <p class="m-0 text-muted text-[.85rem]">{lastStudied(preview.figures.last_studied)}</p>
        {:else}
          <p>{t("restore.notCounted")}</p>
        {/if}
        {#if preview.files_missing}<p class="text-bad">{t("restore.filesMissing")}</p>{/if}
        {#if preview.broken_references}<p class="text-bad">{t("restore.brokenReferences")}</p>{/if}
        <p>{t("restore.isNew")}</p>
        <p class="rounded-lg border border-line p-2 text-[.85rem]" role="note">{t("restore.codeWarning")}</p>
        <p class="text-muted text-[.85rem]">{t("restore.agents")}</p>
      </section>
    {/if}
    {#if error}<p class="text-bad [overflow-wrap:anywhere]" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" disabled={working === "restoring"} onclick={() => dialog.close()}>
        {t("common.cancel")}
      </button>
      {#if preview}<button class="btn-primary" type="button" disabled={!!working} onclick={restore}>
          {t("restore.restore")}
        </button>{/if}
    </div>
  {/if}
</dialog>
