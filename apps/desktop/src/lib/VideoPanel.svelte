<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { failure, type VideoNote } from "./api";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import { useApi } from "./context";
  import { i18n, t } from "./i18n.svelte";
  import { outside } from "./outside.svelte";
  import Transcript from "./Transcript.svelte";
  import VideoOffer from "./VideoOffer.svelte";
  import VideoPlayer from "./VideoPlayer.svelte";
  import { captionsJob, type CaptionsJob, forgetCaptions, getCaptions } from "./videoFetch.svelte";
  import { forgetPosition } from "./videoPosition";
  import { isVideoId, videoAddress } from "./videoPlayer";

  /**
   * The video of a note: its title, the player and the transcript, which is being got, could not be got or is
   * there. A note with no video whose text links to one shows an offer to add it; other notes show nothing.
   */
  let {
    itemId,
    ready = $bindable(false),
    has = $bindable(false),
    layout = "list",
    noteTitle = "",
    text = "",
  }: {
    itemId: number;
    ready?: boolean;
    has?: boolean;
    /** In the list of notes the panel is small and the transcript closed; the editor shows it beside the text. */
    layout?: "list" | "editor";
    /** The note's title, so the video's is not said twice. */
    noteTitle?: string;
    /** The note's text, looked through for video links while it has no video. */
    text?: string;
  } = $props();

  const api = useApi();
  let video = $state.raw<VideoNote | null>(null);
  /** Whether the note was read, so "no video" is known and not just not yet told. */
  let known = $state(false);
  let links = $state.raw<string[]>([]);
  let askRemove = $state(false);
  let error = $state("");
  let player = $state<VideoPlayer>();
  /** The time the player last reported, which marks the line of the transcript being said. */
  let now = $state<number | null>(null);
  let busy = $state(false);
  let problem = $state("");
  // The pasted text lives here, not in the data, so a refresh after an outside write never clears it.
  let pasted = $state("");
  /** Set when a transcript has just arrived, to say so to a screen reader. */
  let said = $state(false);
  let root = $state<HTMLElement>();
  /** The last finished request whose result was read from the note. */
  let read = $state.raw<CaptionsJob>();
  /** Whether this panel saw the request running, so its end is news here. */
  let waiting = false;

  const hasText = $derived((video?.transcript.length ?? 0) > 0);
  const job = $derived(captionsJob(itemId));
  // Until what a request brought has been read, the captions are still being got.
  const getting = $derived(!!video && !hasText && !!job && (job.busy || job !== read));
  const failed = $derived(!!video && !hasText && !getting);
  const reason = $derived(job?.error ? failure(job.error).message : t("error.video_captions"));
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
  async function load() {
    try {
      video = await api.videoOf(itemId);
      known = true;
      error = "";
    } catch (e) {
      video = null;
      known = false;
      error = failure(e).message;
    }
  }

  onMount(() => void load());

  $effect(() => {
    const current = job;
    if (!current) return;
    if (current.busy) {
      waiting = true;
      said = false;
      return;
    }
    untrack(async () => {
      if (current === read) return;
      await load();
      read = current;
      if (waiting) said = !current.error;
      waiting = false;
    });
  });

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

  // Only a note with no video, whose text could hold a link, is looked through (a little after typing stops).
  $effect(() => {
    const source = text;
    if (!known || video || !/youtu/i.test(source)) {
      links = [];
      return;
    }
    let stale = false;
    const timer = setTimeout(
      async () => {
        try {
          const found = await api.findVideoLinks(source);
          if (!stale) links = found.filter(isVideoId);
        } catch {
          if (!stale) links = [];
        }
      },
      layout === "editor" ? 300 : 0,
    );
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });

  const fetchCaptions = () => getCaptions(itemId, () => api.fetchVideo(itemId, i18n.locale));

  async function attached() {
    // Before the note is read again, so the panel never shows a failure that has not happened.
    fetchCaptions();
    await load();
    await tick();
    root?.focus();
  }

  async function remove() {
    askRemove = false;
    if (busy) return;
    busy = true;
    problem = "";
    try {
      await api.removeVideo(itemId);
      forgetPosition(itemId);
      forgetCaptions(itemId);
      said = false;
      pasted = "";
      now = null;
      await load();
    } catch (e) {
      problem = failure(e).message;
    }
    busy = false;
  }

  async function save() {
    if (busy || !pasted.trim()) return;
    busy = true;
    problem = "";
    try {
      await api.setVideoTranscript(itemId, pasted);
      pasted = "";
      await load();
      said = true;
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

{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
{#if video}
  <section class="mb-3" bind:this={root} tabindex="-1" aria-label={video.title ? t("video.panelNamed", { title: video.title }) : t("video.panel")}>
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
    {#if failed}
      <div class="mt-2">
        <p class="text-bad m-0" role="alert">{reason}</p>
        <button class="btn mt-2" type="button" onclick={fetchCaptions}>{t("video.retry")}</button>
        <p class="m-0 text-muted text-[.8rem]">{t("video.offer.privacy")}</p>
        <label class="mt-3">
          {t("video.paste.label")}
          <textarea class="field mt-1 block min-h-32 w-full" dir="auto" bind:value={pasted} spellcheck="false"></textarea>
        </label>
        <p class="m-0 text-muted text-[.8rem]">{t("video.paste.help")}</p>
        <button class="btn-primary mt-2" type="button" disabled={busy || !pasted.trim()} onclick={save}>{t("common.save")}</button>
      </div>
    {/if}
    {#if problem}<p class="text-bad" role="alert">{problem}</p>{/if}
    <p class={getting ? "text-muted" : "sr-only"} role="status">{getting ? t("video.getting") : said ? t("video.ready") : ""}</p>
    {#if hasText}
      <details class="mt-2" bind:open={transcriptOpen}>
        <summary>{t("video.transcript")}</summary>
        <!-- Drawn only when open, so a list of many video notes stays light. -->
        {#if transcriptOpen}<Transcript lines={video.transcript} {now} {seek} />{/if}
      </details>
    {/if}
    <button class="btn mt-2" type="button" disabled={busy} onclick={() => (askRemove = true)}>{t("video.remove")}</button>
  </section>
{:else if links.length}
  <VideoOffer {itemId} {links} added={attached} />
{/if}
{#if askRemove}
  <ConfirmDialog heading={t("video.removeTitle")} ok={t("video.remove")} confirm={() => void remove()} cancel={() => (askRemove = false)}>
    <p class="mt-0">{t("video.removeBody")}</p>
  </ConfirmDialog>
{/if}
