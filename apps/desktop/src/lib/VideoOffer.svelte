<script module lang="ts">
  import { SvelteSet } from "svelte/reactivity";

  /** The notes whose offer was dismissed, until the app closes. */
  const dismissed = new SvelteSet<string>();
  /** Forgets everything, for tests. */
  export const forgetDismissed = () => dismissed.clear();
</script>

<script lang="ts">
  import Video from "@lucide/svelte/icons/video";
  import X from "@lucide/svelte/icons/x";
  import { failure } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import { profiles } from "./profiles.svelte";
  import { videoAddress } from "./videoPlayer";

  /**
   * The offer to add a video to a note whose text links to one. Showing it sends nothing, and it says what adding
   * sends: the video is attached here first, then its captions are asked for.
   */
  let { itemId, links, added }: { itemId: number; links: string[]; added: () => void } = $props();

  const api = useApi();
  const uid = $props.id();
  let picked = $state("");
  let busy = $state(false);
  let problem = $state("");

  const key = $derived(`${profiles.list?.active ?? ""}:${itemId}`);
  const chosen = $derived(links.includes(picked) ? picked : links[0]);

  async function add() {
    if (busy) return;
    busy = true;
    problem = "";
    try {
      await api.attachVideo(itemId, `https://${videoAddress(chosen)}`);
      added();
    } catch (e) {
      problem = failure(e).message;
    }
    busy = false;
  }
</script>

{#if !dismissed.has(key)}
  <div class="mb-3 rounded-lg border border-line px-3 py-2" role="group" aria-labelledby="offer-{uid}">
    <div class="flex flex-wrap items-center gap-2">
      <span id="offer-{uid}">{t("video.offer.found")}</span>
      <button class="btn" type="button" disabled={busy} aria-describedby="privacy-{uid}" onclick={add}><Video size={16} /> {t("video.offer.add")}</button>
      <button class="tool-btn" type="button" aria-label={t("video.offer.dismiss")} title={t("video.offer.dismiss")} onclick={() => dismissed.add(key)}><X size={16} /></button>
    </div>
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
    <p class="m-0 text-muted text-[.8rem]" id="privacy-{uid}">{t("video.offer.privacy")}</p>
    {#if problem}<p class="text-bad" role="alert">{problem}</p>{/if}
  </div>
{/if}
