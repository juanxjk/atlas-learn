<script lang="ts">
  import { onMount } from "svelte";
  import { appApi, failure, type ImportedStudy, type StudyPreview } from "../api";
  import { t } from "../i18n.svelte";
  import { loadProfiles, switchProfile } from "./profiles.svelte";

  let { close, imported }: { close: () => void; imported: () => void } = $props();

  let link = $state("");
  let preview = $state<StudyPreview | null>(null);
  let made = $state<ImportedStudy | null>(null);
  let error = $state("");
  /** Lines that say what is wrong with a study that does not follow the format. */
  let details = $state<string[]>([]);
  let busy = $state(false);
  let dialog: HTMLDialogElement;
  let field: HTMLInputElement | undefined = $state();

  onMount(() => {
    dialog.showModal();
    field?.focus();
  });

  function fail(e: unknown) {
    const problem = failure(e);
    error = problem.message;
    details = problem.details;
  }

  async function check(event: Event) {
    event.preventDefault();
    if (busy || !link.trim()) return;
    busy = true;
    error = "";
    details = [];
    try {
      preview = await appApi.githubPreview(link.trim());
    } catch (e) {
      fail(e);
    }
    busy = false;
  }

  async function importIt() {
    if (busy || !preview) return;
    busy = true;
    error = "";
    details = [];
    try {
      made = await appApi.githubImport(preview.token);
      preview = null;
      await loadProfiles();
      imported();
    } catch (e) {
      fail(e);
    }
    busy = false;
  }

  /** Closing with a preview open drops it, so the downloaded study does not wait in memory. */
  function leave() {
    if (preview) void appApi.githubCancel().catch(() => {});
    close();
  }

  function switchToIt() {
    if (!made) return;
    switchProfile(made.id);
    dialog.close();
  }

  const counts = $derived(
    preview
      ? (
          [
            ["github.notes", preview.notes],
            ["github.cards", preview.cards],
            ["github.questions", preview.questions],
            ["github.challenges", preview.challenges],
            ["github.codeFiles", preview.code_files],
            ["github.drawings", preview.drawings],
          ] as const
        ).filter(([, count]) => count > 0)
      : [],
  );
</script>

<dialog
  class="w-[min(34rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={leave}
  oncancel={(e) => busy && e.preventDefault()}
  aria-labelledby="github-import-title"
>
  <h3 class="mt-0" id="github-import-title">{t("github.title")}</h3>

  {#if made}
    <p>{t("github.done", { name: made.name })}</p>
    <div class="actions">
      <button class="btn" type="button" onclick={() => dialog.close()}>{t("github.close")}</button>
      <button class="btn-primary" type="button" onclick={switchToIt}>{t("github.switch")}</button>
    </div>
  {:else if preview}
    <section aria-labelledby="github-found">
      <h4 class="mb-1" id="github-found">{t("github.found")}</h4>
      <p class="m-0 text-muted text-[.85rem]">{t("github.from", { repo: preview.repo })}</p>
      <p class="mb-1"><strong>{preview.name}</strong></p>
      {#if preview.description}<p class="mt-0 whitespace-pre-line">{preview.description}</p>{/if}
      <p class="m-0 text-[.85rem]">{t("github.willBecome", { name: preview.name })}</p>
      {#if preview.language}<p class="m-0 text-muted text-[.85rem]">
          {t("github.language", { language: preview.language })}
        </p>{/if}
      <p class="mb-1">{t("github.total", { items: preview.items, files: preview.files })}</p>
      <ul class="mt-0">
        {#each counts as [key, count]}<li>{t(key, { count })}</li>{/each}
      </ul>
      <p class="mb-1">{t("github.topics", { count: preview.topics_total })}</p>
      <ul class="mt-0 max-h-40 overflow-auto text-[.85rem]">
        {#each preview.topics as topic}<li>{topic}</li>{/each}
        {#if preview.topics_total > preview.topics.length}
          <li class="text-muted">{t("github.moreTopics", { count: preview.topics_total - preview.topics.length })}</li>
        {/if}
      </ul>
      {#if preview.challenges + preview.code_files > 0}
        <p class="rounded-lg border border-line p-2 text-[.85rem]" role="note">{t("github.codeWarning")}</p>
      {/if}
    </section>
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class="btn-primary" type="button" disabled={busy} onclick={importIt}>
        {busy ? t("github.importing") : t("github.import")}
      </button>
    </div>
  {:else}
    <form onsubmit={check}>
      <p class="mt-0 text-muted text-[.9rem]">{t("github.intro")}</p>
      <label>
        {t("github.link")}
        <input
          class="field mt-1 block w-full"
          bind:this={field}
          bind:value={link}
          autocomplete="off"
          spellcheck="false"
          placeholder={t("github.linkPlaceholder")}
        />
      </label>
      <p class="text-muted text-[.8rem]">{t("github.privacy")}</p>
      {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
      {#if details.length}<ul class="text-bad text-[.85rem]">
          {#each details as line}<li>{line}</li>{/each}
        </ul>{/if}
      <div class="actions">
        <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>{t("common.cancel")}</button>
        <button class="btn-primary" disabled={busy || !link.trim()}>
          {busy ? t("github.checking") : t("github.check")}
        </button>
      </div>
    </form>
  {/if}
</dialog>
