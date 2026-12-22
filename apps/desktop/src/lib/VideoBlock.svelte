<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { type Api, failure, type TranscriptLine } from "./api";
  import { i18n, t } from "./i18n.svelte";
  import Transcript from "./Transcript.svelte";
  import VideoPlayer from "./VideoPlayer.svelte";
  import { spotOf } from "./videoPosition";

  /**
   * A YouTube link alone on a line of a note, as a video: the player (nothing is loaded until it is asked for) and, in
   * a saved note, one Transcript button. The transcript is not asked of YouTube until that button is pressed, and then
   * it is kept with the note.
   */
  // `api` is given because a block is mounted by the page, below none of its context.
  let { videoId, itemId, api }: { videoId: string; itemId?: number; api?: Api } = $props();

  let player = $state<VideoPlayer>();
  let now = $state<number | null>(null);
  let lines = $state.raw<TranscriptLine[] | null>(null);
  let open = $state(false);
  let busy = $state(false);
  let problem = $state("");
  const uid = $props.id();
  const drawer = `video-transcript-${uid}`;

  async function toggle() {
    if (open) {
      open = false;
      return;
    }
    open = true;
    if (lines || busy || itemId === undefined || !api) return;
    busy = true;
    problem = "";
    try {
      lines = (await api.videoTranscript(itemId, videoId, i18n.locale)).transcript;
    } catch (e) {
      problem = failure(e).message;
    }
    busy = false;
  }

  /** Moves the video to `seconds`; false when the time is not one. */
  export const seek = (seconds: number) => player?.seek(seconds) ?? false;
</script>

<div class="video-card my-3">
  <VideoPlayer bind:this={player} spot={spotOf(itemId, videoId)} {videoId} ontime={(seconds) => (now = seconds)} />
  {#if itemId !== undefined && api}
    <button class="video-bar" type="button" aria-expanded={open} aria-controls={drawer} disabled={busy} onclick={toggle}>
      <ChevronDown size={16} class="video-chevron" />
      <span>{t("video.transcript")}</span>
      {#if busy}<span class="video-spinner" role="status" aria-label={t("video.getting")}></span>{/if}
    </button>
    <!-- Opens by growing from nothing; closed, it is also out of the tab order and the reading order. -->
    <div class="video-drawer" class:open id={drawer} inert={!open}>
      <div class="video-drawer-inner">
        {#if problem}
          <p class="m-0 text-bad" role="alert">{problem}</p>
        {:else if lines}
          <Transcript {lines} {now} seek={(seconds) => void player?.seek(seconds)} />
        {/if}
      </div>
    </div>
  {/if}
</div>
