<script lang="ts">
  import Play from "@lucide/svelte/icons/play";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import { t } from "./i18n.svelte";
  import { giveConsent, hasConsent } from "./videoConsent";
  import { embedSrc, isReady, isVideoId, listeningMessage, PLAYER_ORIGIN, seekMessage, timeFrom } from "./videoPlayer";

  /**
   * The video of a note. Nothing is loaded, and nothing is sent to anyone, until the user presses the button and
   * agrees (the agreement is kept for this note until the app closes). The address is built from the stored id,
   * checked again here, and no script from YouTube is loaded: seeking and the time use the player's messages.
   */
  let {
    itemId,
    videoId,
    ready = $bindable(false),
    ontime,
  }: { itemId: number; videoId: string; ready?: boolean; ontime?: (seconds: number) => void } = $props();

  let asking = $state(false);
  let loaded = $state(false);
  let frame = $state<HTMLIFrameElement>();
  let last: number | null = null;

  const valid = $derived(isVideoId(videoId));
  const src = $derived(loaded ? embedSrc(videoId, window.location.origin) : null);

  // Another note: the player goes away and has to be asked for again.
  // svelte-ignore state_referenced_locally
  let shown = `${itemId}:${videoId}`;
  $effect.pre(() => {
    const now = `${itemId}:${videoId}`;
    if (now === shown) return;
    shown = now;
    loaded = false;
    asking = false;
    last = null;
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
      if (isReady(incoming, own.contentWindow)) talk(listeningMessage());
      const time = timeFrom(incoming, own.contentWindow);
      if (time === null) return;
      last = time;
      ontime?.(time);
    };
    window.addEventListener("message", on);
    return () => window.removeEventListener("message", on);
  });

  function ask() {
    if (!valid) return;
    if (hasConsent("player", itemId)) loaded = true;
    else asking = true;
  }

  function agree() {
    giveConsent("player", itemId);
    asking = false;
    loaded = true;
  }

  /** Moves the video to `seconds`. False when the player is not loaded or the time is not one. */
  export function seek(seconds: number): boolean {
    const message = seekMessage(seconds);
    if (!message || !frame) return false;
    talk(message);
    last = seconds;
    ontime?.(seconds);
    return true;
  }

  /** The last time the player reported, in seconds, or `null` when it has not. */
  export function currentTime(): number | null {
    return src === null ? null : last;
  }
</script>

{#if !valid}
  <p class="text-bad" role="alert">{t("video.player.badId")}</p>
{:else if src}
  <div class="aspect-video w-full overflow-hidden rounded-lg border border-line">
    <iframe
      bind:this={frame}
      {src}
      title={t("video.player.frame")}
      sandbox="allow-scripts allow-same-origin allow-presentation"
      allow="fullscreen"
      referrerpolicy="strict-origin-when-cross-origin"
      class="h-full w-full border-0"
      onload={() => talk(listeningMessage())}
    ></iframe>
  </div>
{:else}
  <div class="flex aspect-video w-full items-center justify-center rounded-lg border border-dashed border-line">
    <button class="btn-primary" type="button" onclick={ask}><Play size={16} /> {t("video.player.load")}</button>
  </div>
  <p class="text-muted text-[.8rem]">{t("video.player.notLoaded")}</p>
{/if}
{#if asking}
  <ConfirmDialog heading={t("video.player.consentTitle")} ok={t("video.player.load")} confirm={agree} cancel={() => (asking = false)}>
    <p class="mt-0">{t("video.player.consentBody")}</p>
  </ConfirmDialog>
{/if}
