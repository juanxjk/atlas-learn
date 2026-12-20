<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { failure, type VideoNote } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import { outside } from "./outside.svelte";
  import Transcript from "./Transcript.svelte";
  import VideoPlayer from "./VideoPlayer.svelte";

  /** The video of a note: its title, the player and the transcript. A note with no video shows nothing. */
  let { itemId, ready = $bindable(false), has = $bindable(false) }: { itemId: number; ready?: boolean; has?: boolean } = $props();

  const api = useApi();
  let video = $state<VideoNote | null>(null);
  let error = $state("");
  let player = $state<VideoPlayer>();
  /** The time the player last reported, which marks the line of the transcript being said. */
  let now = $state<number | null>(null);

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
    const now = outside.count;
    if (now === seen) return;
    seen = now;
    untrack(() => void load());
  });

  $effect(() => {
    has = video !== null;
  });

  export const seek = (seconds: number) => player?.seek(seconds) ?? false;
  export const currentTime = () => player?.currentTime() ?? null;
</script>

{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
{#if video}
  <section class="mb-3" aria-label={t("video.panel")}>
    <p class="mb-2 mt-0"><strong>{video.title}</strong></p>
    <VideoPlayer bind:this={player} {itemId} videoId={video.video_id} bind:ready ontime={(seconds) => (now = seconds)} />
    <Transcript lines={video.transcript} {now} seek={seek} />
  </section>
{/if}
