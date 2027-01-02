<script lang="ts">
  import { mount, unmount, untrack } from "svelte";
  import { useApi } from "../context";
  import { highlightBlocks } from "./highlight";
  import { render } from "./markdown";
  import VideoBlock from "../video/VideoBlock.svelte";
  import { isSite } from "../video/videoSites";
  import { activateTimes } from "../video/videoTokens";

  // `videos` is given where a link alone on a line can be a video (a note): each one becomes a player, and a time written
  // in the note, `[1:30]`, is a button that moves the nearest video above it. `itemId` is the saved note whose
  // transcripts the videos keep.
  let {
    source,
    after,
    videos = false,
    itemId,
  }: {
    source: string;
    /** Runs after each new rendering, with the element that holds it; what it returns runs before the next one. */
    after?: (root: HTMLElement) => () => void;
    videos?: boolean;
    itemId?: number;
  } = $props();
  // Read now, while the page is being made: the videos are mounted later, below no context.
  // svelte-ignore state_referenced_locally
  const api = videos ? useApi() : undefined;
  let box: HTMLDivElement;
  let html = $derived(render(source));

  // Runs after each new rendering, since highlighting replaces the plain code. A rendering replaces everything in the
  // box, so what `after` added is taken away first and added again.
  $effect(() => {
    if (!html) return;
    void highlightBlocks(box);
    const attach = after;
    return attach && untrack(() => attach(box));
  });

  $effect(() => {
    if (!html || !box || !videos) return;
    const blocks: { place: HTMLElement; seek: (seconds: number) => boolean }[] = [];
    const handles: Record<string, unknown>[] = [];
    for (const place of box.querySelectorAll<HTMLElement>("div.md-video[data-video]")) {
      const videoId = place.dataset.video ?? "";
      const site = place.dataset.site;
      // Only what `render` wrote is here, but a mark that is not a known site is left as the text it holds.
      if (!isSite(site)) continue;
      const hash = place.dataset.hash || undefined;
      const page = place.dataset.page === "1";
      place.replaceChildren();
      const handle = untrack(() =>
        mount(VideoBlock, { target: place, props: { videoId, site, hash, page, itemId, api } }),
      );
      handles.push(handle);
      blocks.push({ place, seek: handle.seek });
    }
    if (blocks.length) {
      activateTimes(box, (seconds, from) => {
        // The nearest video above the time that a time can move, or else the first one that can (a player that only
        // plays, such as Dailymotion's, is skipped).
        const above = blocks.filter(
          (b) => !!(b.place.compareDocumentPosition(from) & Node.DOCUMENT_POSITION_FOLLOWING),
        );
        const rest = blocks.filter((b) => !above.includes(b));
        for (const block of [...above.reverse(), ...rest]) if (block.seek(seconds)) return;
      });
    }
    return () => {
      for (const handle of handles) void unmount(handle);
    };
  });
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- `render` passes the page through DOMPurify -->
<div class="md" bind:this={box}>{@html html}</div>
