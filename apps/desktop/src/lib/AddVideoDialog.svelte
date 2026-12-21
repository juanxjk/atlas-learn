<script lang="ts">
  import { onMount } from "svelte";
  import { failure, type AddedVideo } from "./api";
  import { useApi } from "./context";
  import { i18n, t } from "./i18n.svelte";

  /**
   * Adds a video note from a YouTube link. The dialog itself says what fetching sends, so pressing "Fetch" is the
   * consent; "Add without fetching" sends nothing. A failed fetch keeps the dialog open and offers the other way.
   */
  let { topic, close }: { topic: number; close: (added: AddedVideo | null) => void } = $props();

  const api = useApi();
  let link = $state("");
  let error = $state("");
  let failedFetch = $state(false);
  let busy = $state(false);
  let dialog: HTMLDialogElement;
  let field: HTMLInputElement | undefined = $state();
  let added: AddedVideo | null = null;

  onMount(() => {
    dialog.showModal();
    field?.focus();
  });

  async function add(fetch: boolean) {
    if (busy || !link.trim()) return;
    busy = true;
    error = "";
    failedFetch = false;
    try {
      added = await api.addVideoNote(topic, link.trim(), fetch, i18n.locale, t("video.add.placeholderTitle"));
      dialog.close();
    } catch (e) {
      error = failure(e).message;
      failedFetch = fetch;
    }
    busy = false;
  }
</script>

<dialog
  class="w-[min(34rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={() => close(added)}
  oncancel={(event) => busy && event.preventDefault()}
  aria-labelledby="add-video-title"
>
  <h3 class="mt-0" id="add-video-title">{t("video.add.title")}</h3>
  <form
    onsubmit={(event) => {
      event.preventDefault();
      void add(true);
    }}
  >
    <p class="mt-0 text-muted text-[.9rem]">{t("video.add.intro")}</p>
    <label>
      {t("video.add.link")}
      <input
        class="field mt-1 block w-full"
        bind:this={field}
        bind:value={link}
        autocomplete="off"
        spellcheck="false"
        placeholder={t("video.add.linkPlaceholder")}
      />
    </label>
    <p class="text-muted text-[.8rem]">{t("video.add.privacy")}</p>
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    {#if failedFetch}<p class="text-[.85rem]">{t("video.add.failedHint")}</p>{/if}
    <div class="actions flex flex-wrap gap-2">
      <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class="btn" type="button" disabled={busy || !link.trim()} onclick={() => add(false)}>{t("video.add.without")}</button>
      <button class="btn-primary" disabled={busy || !link.trim()}>{busy ? t("video.add.fetching") : t("video.add.fetch")}</button>
    </div>
  </form>
</dialog>
