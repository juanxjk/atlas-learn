<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { failure, type VideoNote } from "./api";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import { useApi } from "./context";
  import { formatNumber, i18n, languageName, t } from "./i18n.svelte";
  import { outside } from "./outside.svelte";
  import Transcript from "./Transcript.svelte";
  import VideoPlayer from "./VideoPlayer.svelte";
  import { LIMITS, overLimit, pasteStats, tooBig } from "./videoPaste";
  import { isVideoId, videoAddress } from "./videoPlayer";

  /** The video of a note: its title, the player and the transcript. A note with no video shows nothing. */
  let {
    itemId,
    ready = $bindable(false),
    has = $bindable(false),
    captionsError = null,
    layout = "list",
    noteTitle = "",
  }: {
    itemId: number;
    ready?: boolean;
    has?: boolean;
    captionsError?: string | null;
    /** In the list of notes the panel is small and the transcript closed; the editor shows it beside the text. */
    layout?: "list" | "editor";
    /** The note's title, so the video's is not said twice. */
    noteTitle?: string;
  } = $props();

  const api = useApi();
  let video = $state.raw<VideoNote | null>(null);
  let error = $state("");
  let player = $state<VideoPlayer>();
  /** The time the player last reported, which marks the line of the transcript being said. */
  let now = $state<number | null>(null);
  let busy = $state(false);
  let problem = $state("");
  let askFetch = $state(false);
  let askReplace = $state(false);
  // The pasted text lives here, not in the data, so a refresh after an outside write never clears it.
  let pasteOpen = $state(false);
  let pasted = $state("");

  const hasText = $derived((video?.transcript.length ?? 0) > 0);
  // Open where there is a column for it.
  // svelte-ignore state_referenced_locally
  let transcriptOpen = $state(layout === "editor" && !!window.matchMedia?.("(min-width: 1100px)").matches);
  let copied = $state(false);
  let copyProblem = $state("");

  async function copyAddress(id: string) {
    copyProblem = "";
    try {
      await navigator.clipboard.writeText(`https://${videoAddress(id)}`);
      copied = true;
    } catch {
      copied = false;
      copyProblem = t("import.copyFailed");
    }
  }
  const stats = $derived(pasteStats(pasted));
  const big = $derived(tooBig(pasted));
  const over = $derived(overLimit(pasted));
  let replaceOpen = $state(false);
  /** What a save or a fetch just did, said aloud. */
  let saved = $state("");
  let root = $state<HTMLElement>();

  function announce() {
    if (!video) return;
    const count = video.transcript.length;
    const params = { count, n: formatNumber(count) };
    saved = video.lang ? t("video.savedIn", { ...params, language: languageName(video.lang) }) : t("video.saved", params);
  }

  async function load() {
    try {
      video = await api.videoOf(itemId);
      error = "";
    } catch (e) {
      video = null;
      error = failure(e).message;
    }
  }

  onMount(() => void load());

  // A change made by an agent shows up without a restart.
  let seen = outside.count;
  $effect(() => {
    const current = outside.count;
    if (current === seen) return;
    seen = current;
    untrack(() => void load());
  });

  $effect(() => {
    has = video !== null;
  });

  // The button says what it sends, so only replacing a transcript asks first.
  function fetchClick() {
    problem = "";
    if (hasText) askFetch = true;
    else void doFetch();
  }

  async function doFetch() {
    askFetch = false;
    if (busy) return;
    busy = true;
    problem = "";
    saved = "";
    try {
      await api.fetchVideo(itemId, i18n.locale);
      await load();
      replaceOpen = false;
      announce();
    } catch (e) {
      problem = failure(e).message;
    }
    busy = false;
  }

  function saveClick() {
    problem = "";
    if (hasText) askReplace = true;
    else void doSave();
  }

  async function doSave() {
    askReplace = false;
    if (busy) return;
    busy = true;
    problem = "";
    saved = "";
    try {
      await api.setVideoTranscript(itemId, pasted);
      pasted = "";
      pasteOpen = false;
      await load();
      replaceOpen = false;
      announce();
      // The paste box is gone: focus goes to the new transcript.
      transcriptOpen = true;
      await tick();
      root?.querySelector<HTMLElement>('input[type="text"]')?.focus();
    } catch (e) {
      problem = failure(e).message;
    }
    busy = false;
  }

  export const seek = (seconds: number) => player?.seek(seconds) ?? false;
  export const currentTime = () => player?.currentTime() ?? null;
  export const loadPlayer = () => player?.request();
</script>

{#snippet change()}
    <div class="actions">
      <button class="btn" type="button" disabled={busy} onclick={fetchClick}>{busy ? t("video.fetching") : hasText && video?.source === "fetched" ? t("video.fetchAgain") : t("video.fetch")}</button>
      <button class="btn" type="button" disabled={busy} aria-expanded={pasteOpen} onclick={() => (pasteOpen = !pasteOpen)}>{t("video.paste")}</button>
    </div>
    <p class="m-0 text-muted text-[.8rem]">{t("video.fetch.privacy")}</p>
    {#if layout === "editor"}<p class="m-0 text-muted text-[.8rem]">{t("video.savedAtOnce")}</p>{/if}
    {#if pasteOpen}
      <div class="mt-2">
        <label>
          {t("video.paste.label")}
          <textarea class="field mt-1 block min-h-32 w-full" dir="auto" bind:value={pasted} spellcheck="false"></textarea>
        </label>
        <p class="m-0 text-muted text-[.8rem]">{t("video.paste.help")}</p>
        <p class="m-0 text-muted text-[.8rem]">{t("video.paste.count", { chars: formatNumber(stats.chars), lines: formatNumber(stats.lines) })}</p>
        {#if over}
          <p class="text-bad text-[.85rem]">{t("video.paste.over", { chars: formatNumber(LIMITS.chars), lines: formatNumber(LIMITS.lines), line: formatNumber(LIMITS.line) })}</p>
        {/if}
        {#if big}<p class="text-bad text-[.85rem]">{t("video.paste.tooBig")}</p>{/if}
        <div class="actions">
          <button
            class="btn"
            type="button"
            onclick={() => {
              pasteOpen = false;
              pasted = "";
            }}>{t("common.cancel")}</button
          >
          <button class="btn-primary" type="button" disabled={busy || big || over} onclick={saveClick}>{t("video.paste.save")}</button>
        </div>
      </div>
    {/if}
{/snippet}
{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
{#if video}
  <section class="mb-3" bind:this={root} aria-label={video.title ? t("video.panelNamed", { title: video.title }) : t("video.panel")}>
    {#if video.title && video.title !== noteTitle}<p class="mb-2 mt-0 [overflow-wrap:anywhere]" dir="auto"><strong>{video.title}</strong></p>{/if}
    <VideoPlayer bind:this={player} {itemId} videoId={video.video_id} title={video.title} compact={layout === "list"} bind:ready ontime={(seconds) => (now = seconds)} />
    {#if isVideoId(video.video_id)}
      {@const id = video.video_id}
      <p class="m-0 mt-1 flex flex-wrap items-center gap-2 text-muted text-[.8rem]">
        <span class="break-all" dir="ltr">{videoAddress(id)}</span>
        <button class="btn !py-0.5" type="button" onclick={() => copyAddress(id)}>{copied ? t("video.address.copied") : t("video.address.copy")}</button>
      </p>
      {#if copyProblem}<p class="text-bad" role="alert">{copyProblem}</p>{/if}
    {/if}
    {#if hasText}
      <details class="mt-2" bind:open={replaceOpen}>
        <summary>{t("video.replaceMore")}</summary>
        {@render change()}
      </details>
    {:else}
      {@render change()}
    {/if}
    {#if problem}
      <p class="text-bad" role="alert">{problem}</p>
    {:else if captionsError && !hasText}
      <div role="alert">
        <p class="text-bad">{failure({ code: captionsError, message: captionsError }).message}</p>
        <p class="text-[.85rem]">{t("video.captionsFailed")}</p>
      </div>
    {/if}
    <p class="m-0 text-muted text-[.8rem]" role="status">{saved}</p>
    {#if hasText}
      <details class="mt-3" bind:open={transcriptOpen}>
        <summary>{t("video.transcript.summary", { count: video.transcript.length, n: formatNumber(video.transcript.length) })}</summary>
        <!-- Drawn only when open, so a list of many video notes stays light. -->
        {#if transcriptOpen}<Transcript lines={video.transcript} {now} {seek} />{/if}
      </details>
    {:else}
      <Transcript lines={video.transcript} {now} {seek} />
    {/if}
  </section>
{/if}
{#if askFetch}
  <ConfirmDialog
    heading={t("video.replaceTitle")}
    ok={t("video.fetch")}
    confirm={() => void doFetch()}
    cancel={() => (askFetch = false)}
  >
    <p class="mt-0">{t("video.replaceBody")}</p>
  </ConfirmDialog>
{/if}
{#if askReplace}
  <ConfirmDialog heading={t("video.replaceTitle")} ok={t("video.replaceOk")} confirm={() => void doSave()} cancel={() => (askReplace = false)}>
    <p class="mt-0">{t("video.replaceBody")}</p>
  </ConfirmDialog>
{/if}
