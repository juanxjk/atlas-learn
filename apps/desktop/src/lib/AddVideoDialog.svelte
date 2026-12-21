<script lang="ts">
  import { onMount, tick } from "svelte";
  import { failure, type AddedVideo } from "./api";
  import { useApi } from "./context";
  import { i18n, t } from "./i18n.svelte";

  /**
   * Adds a video note from a YouTube link. The dialog itself says what fetching sends, so pressing "Fetch" is the
   * consent; "Add without fetching" sends nothing. A failed fetch keeps the dialog open and offers the other way.
   * Closing while a fetch runs gives up on it: nothing is written, and its late answer is ignored.
   */
  let { topic, close }: { topic: number; close: (added: AddedVideo | null) => void } = $props();

  const api = useApi();
  let link = $state("");
  let error = $state("");
  let failedFetch = $state(false);
  let busy = $state(false);
  let fetching = $state(false);
  /** The dialog was closed while the fetch was running. */
  let dismissed = false;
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
    fetching = fetch;
    error = "";
    failedFetch = false;
    try {
      const result = await api.addVideoNote(topic, link.trim(), fetch, i18n.locale, t("video.add.placeholderTitle"));
      if (dismissed) {
        // It was written before the cancel arrived, so it is shown after all.
        if (result) close(result);
        return;
      }
      added = result;
      busy = false;
      dialog.close();
    } catch (e) {
      if (dismissed) return;
      error = failure(e).message;
      const code = (e as { code?: unknown } | null)?.code;
      // A bad link is put right in the field: adding without fetching would not help with it.
      failedFetch = fetch && !(typeof code === "string" && code.startsWith("video_link_"));
      busy = false;
      await tick();
      field?.focus();
      field?.select();
    }
    busy = false;
  }

  function closed() {
    if (busy && fetching) {
      dismissed = true;
      void api.cancelVideoAdd().catch(() => {});
    }
    close(added);
  }
</script>

<dialog
  class="w-[min(34rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={closed}
  oncancel={(event) => busy && !fetching && event.preventDefault()}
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
      <button class="btn" type="button" disabled={busy && !fetching} onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class={failedFetch ? "btn-primary" : "btn"} type="button" disabled={busy || !link.trim()} onclick={() => add(false)}>{t("video.add.without")}</button>
      <button class={failedFetch ? "btn" : "btn-primary"} disabled={busy || !link.trim()}>{busy ? t("video.add.fetching") : t("video.add.fetch")}</button>
    </div>
  </form>
</dialog>
