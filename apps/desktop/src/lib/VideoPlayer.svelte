<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import { tick } from "svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import { t } from "./i18n.svelte";
  import { giveConsent, hasConsent } from "./videoConsent";
  import { positionOf, rememberPosition } from "./videoPosition";
  import { embedSrc, isReady, isVideoId, listeningMessage, PLAYER_ORIGIN, seekMessage, timeFrom } from "./videoPlayer";

  /**
   * A video in a note. Nothing is loaded, and nothing is sent to anyone, until the user presses the button and
   * agrees (asked once for the profile and kept until the app closes). The address is built from the stored id,
   * checked again here, and no script from YouTube is loaded: seeking and the time use the player's messages.
   * A time asked for while there is no player asks for one and starts it there; otherwise a player starts at the
   * last time it reported for this video in this session.
   */
  let {
    spot,
    videoId,
    ready = $bindable(false),
    ontime,
    title = "",
    poster = null,
    compact = false,
  }: {
    /** Where the video is (see `spotOf`), so a player that is made again starts where it was. */
    spot: string;
    videoId: string;
    ready?: boolean;
    ontime?: (seconds: number) => void;
    /** The video's title, to name the frame. */
    title?: string;
    /** The video's picture (a `data:` URL), shown with its title until the player is asked for. */
    poster?: string | null;
    /** In a list of notes: a line instead of the box while there is no player. */
    compact?: boolean;
  } = $props();

  let asking = $state(false);
  let loaded = $state(false);
  let frame = $state<HTMLIFrameElement>();
  let box = $state<HTMLElement>();
  let last: number | null = null;
  /** The time the player was loaded at, written in its address. */
  let startAt = $state<number | null>(null);
  /** The time asked for while there was no player, until the player is ready to be told. */
  let pending: number | null = null;
  /** Whether the player has reported a time past the beginning since it was loaded. */
  let moved = false;
  /** Whether the frame has finished loading once, so a later load is the frame starting over. */
  let arrived = false;
  /** The player was asked for with its own button, so focus goes to it once it is there. */
  let fromButton = false;

  const valid = $derived(isVideoId(videoId));
  const src = $derived(loaded ? embedSrc(videoId, window.location.origin, startAt) : null);

  // Another note: the player goes away and has to be asked for again.
  // svelte-ignore state_referenced_locally
  let shown = `${spot}:${videoId}`;
  $effect.pre(() => {
    const now = `${spot}:${videoId}`;
    if (now === shown) return;
    shown = now;
    loaded = false;
    asking = false;
    last = null;
    pending = null;
  });

  $effect(() => {
    ready = src !== null;
  });

  const talk = (message: string) => frame?.contentWindow?.postMessage(message, PLAYER_ORIGIN);

  // Only the player's own window, from its own origin, is believed.
  $effect(() => {
    const own = frame;
    if (!own) return;
    const on = (event: MessageEvent) => {
      const incoming = { origin: event.origin, source: event.source, data: event.data };
      if (isReady(incoming, own.contentWindow)) {
        talk(listeningMessage());
        // The address already starts there; this also starts playing, as a seek does.
        const message = pending === null ? null : seekMessage(pending);
        pending = null;
        if (message) talk(message);
      }
      const time = timeFrom(incoming, own.contentWindow);
      // A player that has not started yet says 0, which must not replace the time it was asked to start at.
      if (time === null || (time === 0 && !moved && (startAt ?? 0) > 0)) return;
      moved ||= time > 0;
      reached(time);
    };
    window.addEventListener("message", on);
    return () => window.removeEventListener("message", on);
  });

  function reached(seconds: number) {
    last = seconds;
    rememberPosition(spot, seconds);
    ontime?.(seconds);
  }

  function load() {
    startAt = pending ?? positionOf(spot);
    moved = false;
    arrived = false;
    loaded = true;
    if (startAt !== null) reached(startAt);
    if (fromButton) void tick().then(() => box?.focus({ preventScroll: true }));
    fromButton = false;
  }

  // A frame that is moved in the page (a list put in another order) starts over, from the time in its address: the
  // address is changed to where the video was.
  function framed() {
    talk(listeningMessage());
    if (arrived && last !== null) {
      startAt = last;
      moved = false;
    }
    arrived = true;
  }

  function ask() {
    if (!valid) return;
    if (hasConsent()) load();
    else asking = true;
  }

  function agree() {
    giveConsent();
    asking = false;
    load();
  }

  function refuse() {
    asking = false;
    pending = null;
  }

  function reveal() {
    const still = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    box?.scrollIntoView?.({ block: "nearest", behavior: still ? "instant" : "smooth" });
  }

  /**
   * Moves the video to `seconds` and brings the player into view. With no player yet, one is asked for (with the
   * consent dialog when it was not agreed to) and it starts there. False when the time is not one.
   */
  export function seek(seconds: number): boolean {
    const message = seekMessage(seconds);
    if (!message || !valid) return false;
    reveal();
    if (frame) {
      talk(message);
      moved = true;
      reached(seconds);
      return true;
    }
    pending = seconds;
    fromButton = false;
    ask();
    return true;
  }

  /** Asks for the player, as its button does, and brings it into view. */
  export function request() {
    if (!valid || frame) return;
    reveal();
    pending = null;
    fromButton = false;
    ask();
  }

  /** The last time the player reported, in seconds, or `null` when it has not. */
  export function currentTime(): number | null {
    return src === null ? null : last;
  }
</script>

<div class="video-box" bind:this={box} tabindex="-1">
  {#if !valid}
    <p class="text-bad" role="alert">{t("video.player.badId")}</p>
  {:else if src}
    <div class="aspect-video w-full overflow-hidden rounded-lg border border-line">
      <iframe
        bind:this={frame}
        {src}
        title={title ? t("video.panelNamed", { title }) : t("video.player.frame")}
        sandbox="allow-scripts allow-same-origin allow-presentation"
        allow="fullscreen"
        referrerpolicy="strict-origin-when-cross-origin"
        class="h-full w-full border-0"
        onload={framed}
      ></iframe>
    </div>
  {:else if poster || title}
    <button class="video-poster" type="button" onclick={() => { pending = null; fromButton = true; ask(); }}>
      {#if poster}<img src={poster} alt="" draggable="false" />{/if}
      <span class="video-poster-play"><Play size={28} /></span>
      <span class="video-poster-title" dir="auto">{title}<span class="sr-only"> {t("video.player.load")}</span></span>
    </button>
  {:else}
    <div class={compact ? "flex flex-wrap items-center gap-2" : "flex aspect-video w-full items-center justify-center rounded-lg border border-dashed border-line"}>
      <button class={compact ? "btn" : "btn-primary"} type="button" onclick={() => { pending = null; fromButton = true; ask(); }}><Play size={16} /> {t("video.player.load")}</button>
      {#if compact}<span class="text-muted text-[.8rem]">{t("video.player.notLoaded")}</span>{/if}
    </div>
    {#if !compact}<p class="text-muted text-[.8rem]">{t("video.player.notLoaded")}</p>{/if}
  {/if}
</div>
{#if asking}
  <ConfirmDialog heading={t("video.player.consentTitle")} ok={t("video.player.load")} confirm={agree} cancel={refuse}>
    <p class="mt-0">{t("video.player.consentBody")}</p>
  </ConfirmDialog>
{/if}
