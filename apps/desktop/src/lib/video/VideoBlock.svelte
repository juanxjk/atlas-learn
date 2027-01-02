<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Info from "@lucide/svelte/icons/info";
  import WifiOff from "@lucide/svelte/icons/wifi-off";
  import { type Api, failure, type TranscriptLine, type VideoPreview } from "../api";
  import { i18n, t } from "../i18n.svelte";
  import Transcript from "./Transcript.svelte";
  import VideoPlayer from "./VideoPlayer.svelte";
  import { spotOf } from "./videoPosition";
  import { type Site } from "./videoSites";
  import Play from "@lucide/svelte/icons/play";
  import { tick } from "svelte";
  import { previewOf, previewPrefs } from "./videoPreviews.svelte";

  /**
   * A video link alone on a line of a note, as a video: the player (nothing is loaded until it is asked for) and, for a
   * YouTube video in a saved note, one Transcript button. The transcript is not asked of YouTube until that button is
   * pressed, and then it is kept with the note. The other sites have no transcript here.
   */
  // `api` is given because a block is mounted by the page, below none of its context.
  let {
    videoId,
    itemId,
    api,
    site = "youtube",
    hash,
    page = false,
  }: { videoId: string; itemId?: number; api?: Api; site?: Site; hash?: string; page?: boolean } = $props();
  const transcribable = $derived(site === "youtube");

  // A Rumble link to a video's page names an id that is not the player's: Rumble says the player's id when asked, which
  // happens by itself with the preview, or when the person presses the video.
  // Dailymotion does not let a page embed its player without a Player ID of the page's own, so its video is a card
  // that opens the video in the browser.
  const card_only = $derived(site === "dailymotion");
  let openProblem = $state("");
  async function openIt() {
    openProblem = "";
    try {
      await api?.openVideo(site, videoId);
    } catch (e) {
      openProblem = failure(e).message;
    }
  }
  const lookup = $derived(site === "rumble" && page);
  let embed = $state<string | null>(null);
  let resolving = $state(false);
  let lookupProblem = $state("");
  const playId = $derived(lookup ? embed : videoId);

  let player = $state<VideoPlayer>();
  let now = $state<number | null>(null);
  let lines = $state.raw<TranscriptLine[] | null>(null);
  let open = $state(false);
  let busy = $state(false);
  let preview = $state.raw<VideoPreview | null>(null);
  /** `none`: this video has no transcript to get, so the button stays off. `retry`: it may work later, so it stays on. */
  let problem = $state.raw<{ kind: "none" | "retry"; text: string } | null>(null);
  const TRANSIENT = new Set(["video_offline", "video_timeout", "video_insecure", "video_busy", "video_rate_limited"]);
  const uid = $props.id();
  const drawer = `video-transcript-${uid}`;

  async function toggle() {
    problem = null;
    if (open) {
      open = false;
      return;
    }
    open = true;
    if (lines || busy || itemId === undefined || !api || !transcribable) return;
    busy = true;
    problem = null;
    try {
      lines = (await api.videoTranscript(itemId, videoId, i18n.locale)).transcript;
    } catch (e) {
      const code = (e as { code?: unknown } | null)?.code;
      open = false;
      problem = TRANSIENT.has(String(code))
        ? { kind: "retry", text: failure(e).message }
        : { kind: "none", text: t("video.transcript.none") };
    }
    busy = false;
  }

  // Asked for only once the block is near the screen (a long note of videos does not ask for all of them at once).
  let card = $state<HTMLElement>();
  let near = $state(typeof IntersectionObserver === "undefined");
  $effect(() => {
    if (near || !card) return;
    const watch = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) near = true;
      },
      { rootMargin: "300px" },
    );
    watch.observe(card);
    return () => watch.disconnect();
  });

  // The title and picture come from the video's site, so they are asked for only while Settings allow it.
  $effect(() => {
    if (!previewPrefs.on || !near || !api?.videoPreview) return;
    let stale = false;
    const ask = api.videoPreview;
    void previewOf(`${site}:${videoId}:${hash ?? ""}`, () => ask(site, videoId, hash)).then((found) => {
      if (stale) return;
      preview = found;
      if (found?.embed) embed = found.embed;
    });
    return () => (stale = true);
  });

  /** Asks Rumble for the player of a page link, because the video was pressed, and starts the player. */
  async function resolve() {
    if (resolving || !api?.videoPreview) return;
    resolving = true;
    lookupProblem = "";
    try {
      const found = await api.videoPreview(site, videoId, hash);
      preview = found;
      embed = found.embed ?? null;
      if (!embed) lookupProblem = t("error.video_captions");
      else {
        await tick();
        player?.request();
      }
    } catch (e) {
      lookupProblem = failure(e).message;
    }
    resolving = false;
  }

  /** Moves the video to `seconds`; false when the time is not one. */
  export const seek = (seconds: number) => player?.seek(seconds) ?? false;
</script>

<div class="video-card my-3" bind:this={card}>
  {#if card_only}
    <button class="video-poster" type="button" onclick={openIt}>
      {#if previewPrefs.on && preview?.thumbnail}<img src={preview.thumbnail} alt="" draggable="false" />{/if}
      <span class="video-poster-play"><ExternalLink size={26} /></span>
      <span class="video-poster-title" dir="auto">
        {previewPrefs.on && preview?.title ? preview.title : ""}<span
          class={previewPrefs.on && preview?.title ? "sr-only" : ""}
        >
          {t("video.openOn", { site: "Dailymotion" })}
        </span>
      </span>
    </button>
    <button class="video-bar" type="button" onclick={openIt}>
      <ExternalLink size={16} />
      <span>{t("video.openOn", { site: "Dailymotion" })}</span>
    </button>
    {#if openProblem}<p class="video-notice" data-kind="retry" role="status">
        <Info size={16} /><span>{openProblem}</span>
      </p>{/if}
  {:else if lookup && !embed}
    <button class="video-poster" type="button" disabled={resolving} onclick={resolve}>
      {#if previewPrefs.on && preview?.thumbnail}<img src={preview.thumbnail} alt="" draggable="false" />{/if}
      <span class="video-poster-play"><Play size={28} /></span>
      <span class="video-poster-title" dir="auto">
        {previewPrefs.on && preview?.title ? preview.title : ""}<span
          class={previewPrefs.on && preview?.title ? "sr-only" : ""}
        >
          {t("video.player.load")}
        </span>
      </span>
    </button>
    {#if lookupProblem}
      <p class="video-notice" data-kind="retry" role="status"><WifiOff size={16} /><span>{lookupProblem}</span></p>
    {/if}
  {:else}
    <VideoPlayer
      bind:this={player}
      spot={spotOf(itemId, `${site}:${playId}`)}
      {site}
      {hash}
      videoId={playId ?? videoId}
      title={previewPrefs.on ? (preview?.title ?? "") : ""}
      poster={previewPrefs.on ? (preview?.thumbnail ?? null) : null}
      ontime={(seconds) => (now = seconds)}
    />
  {/if}
  {#if itemId !== undefined && api && transcribable}
    <button
      class="video-bar"
      type="button"
      aria-expanded={open}
      aria-controls={drawer}
      disabled={busy || problem?.kind === "none"}
      onclick={toggle}
    >
      <ChevronDown size={16} class="video-chevron" />
      <span>{t("video.transcript")}</span>
      {#if busy}<span class="video-spinner" role="status" aria-label={t("video.getting")}></span>{/if}
    </button>
    {#if problem}
      <p class="video-notice" data-kind={problem.kind} role="status">
        {#if problem.kind === "retry"}<WifiOff size={16} />{:else}<Info size={16} />{/if}
        <span>{problem.text}</span>
      </p>
    {/if}
    <!-- Opens by growing from nothing; closed, it is also out of the tab order and the reading order. -->
    <div class="video-drawer" class:open id={drawer} inert={!open}>
      <div class="video-drawer-inner">
        {#if lines}
          <Transcript {lines} {now} seek={(seconds) => void player?.seek(seconds)} />
        {/if}
      </div>
    </div>
  {/if}
</div>
