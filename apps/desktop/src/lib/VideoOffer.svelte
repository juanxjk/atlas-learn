<script lang="ts">
  import Video from "@lucide/svelte/icons/video";
  import { tick } from "svelte";
  import { failure } from "./api";
  import { useApi } from "./context";
  import { i18n, t } from "./i18n.svelte";
  import { videoAddress } from "./videoPlayer";

  /**
   * The offer to add a video to a note whose text links to one. Showing it loads and sends nothing. Choosing it
   * says what fetching sends, and only the fetch button sends it; the video can also be added without fetching.
   */
  let { itemId, links, added }: { itemId: number; links: string[]; added: (captionsError: string | null) => void } = $props();

  const api = useApi();
  const uid = $props.id();
  let open = $state(false);
  let picked = $state("");
  let busy = $state(false);
  let problem = $state("");
  let start = $state<HTMLButtonElement>();
  let first = $state<HTMLButtonElement>();

  const chosen = $derived(links.includes(picked) ? picked : links[0]);

  async function choose() {
    open = true;
    await tick();
    first?.focus();
  }

  async function close() {
    open = false;
    problem = "";
    await tick();
    start?.focus();
  }

  async function attach(fetch: boolean) {
    if (busy) return;
    busy = true;
    problem = "";
    try {
      const done = await api.attachVideo(itemId, `https://${videoAddress(chosen)}`, fetch, i18n.locale);
      added(done.captions_error);
    } catch (e) {
      problem = failure(e).message;
    }
    busy = false;
  }
</script>

<div class="mb-3 rounded-lg border border-line px-3 py-2" role="group" aria-labelledby="offer-{uid}">
  <div class="flex flex-wrap items-center gap-2">
    <span id="offer-{uid}">{t("video.offer.found")}</span>
    <button class="btn" type="button" bind:this={start} aria-expanded={open} onclick={() => (open ? void close() : void choose())}><Video size={16} /> {t("video.offer.add")}</button>
  </div>
  {#if open}
    {#if links.length > 1}
      <fieldset class="m-0 mt-2 border-0 p-0">
        <legend class="p-0">{t("video.offer.which")}</legend>
        {#each links as id (id)}
          <label class="flex items-center gap-2">
            <input type="radio" name="video-{uid}" value={id} checked={id === chosen} disabled={busy} onchange={() => (picked = id)} />
            <span class="break-all" dir="ltr">{videoAddress(id)}</span>
          </label>
        {/each}
      </fieldset>
    {/if}
    <p class="mb-2 text-muted text-[.8rem]">{t("video.fetch.privacy")}</p>
    <div class="flex flex-wrap gap-2">
      <button class="btn-primary" type="button" bind:this={first} disabled={busy} onclick={() => attach(true)}>{busy ? t("video.fetching") : t("video.offer.fetch")}</button>
      <button class="btn" type="button" disabled={busy} onclick={() => attach(false)}>{t("video.offer.without")}</button>
      <button class="btn" type="button" disabled={busy} onclick={() => void close()}>{t("common.cancel")}</button>
    </div>
    {#if problem}<p class="text-bad" role="alert">{problem}</p>{/if}
  {/if}
</div>
