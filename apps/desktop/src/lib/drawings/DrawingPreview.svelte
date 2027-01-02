<script lang="ts">
  import { onMount } from "svelte";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import { previewSvg } from "./excalidraw/preview";
  import { previewQueue, type Ticket } from "./excalidraw/queue";

  const api = useApi();
  let { id, title }: { id: number; title: string } = $props();
  let svg = $state("");
  let failed = $state(false);
  let box: HTMLElement;

  // The scene is not in the list. It is fetched and drawn only once this card comes near the
  // screen, and previews wait in one shared line so a long topic draws them one at a time.
  onMount(() => {
    let gone = false;
    let ticket: Ticket<string> | null = null;
    const start = () => {
      ticket = previewQueue(() => api.drawing(id).then((d) => previewSvg(d.scene)));
      ticket.done.then(
        (html) => {
          if (!gone) svg = html;
        },
        () => {
          if (!gone) failed = true;
        },
      );
    };
    let observer: IntersectionObserver | null = null;
    if (typeof IntersectionObserver === "undefined") start();
    else {
      observer = new IntersectionObserver(
        (entries) => {
          if (entries.some((e) => e.isIntersecting)) {
            observer?.disconnect();
            start();
          }
        },
        { rootMargin: "300px" },
      );
      observer.observe(box);
    }
    return () => {
      gone = true;
      observer?.disconnect();
      ticket?.cancel();
    };
  });
</script>

<div bind:this={box}>
  {#if svg}
    <div
      class="drawing-preview max-h-[28rem] overflow-auto rounded-md border border-dashed border-line bg-white p-1 [&_svg]:h-auto [&_svg]:max-w-full"
      role="img"
      aria-label={t("drawing.preview", { title })}
    >
      <!-- eslint-disable-next-line svelte/no-at-html-tags -- sanitized by `sanitizeSvg`: scripts, handlers, styles and outside references are gone -->
      {@html svg}
    </div>
  {:else if failed}
    <p class="text-muted">{t("drawing.cannotShow")}</p>
  {:else}
    <p class="text-muted">{t("drawing.loadingPreview")}</p>
  {/if}
</div>
