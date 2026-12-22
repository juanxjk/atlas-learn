<script lang="ts">
  import { mount, unmount, untrack } from "svelte";
  import { useApi } from "./context";
  import { highlightBlocks } from "./highlight";
  import { render } from "./markdown";
  import VideoBlock from "./VideoBlock.svelte";
  import { activateTimes } from "./videoTokens";

  // `videos` is given where a link alone on a line can be a video (a note): each one becomes a player, and a time written
  // in the note, `[1:30]`, is a button that moves the nearest video above it. `itemId` is the saved note whose
  // transcripts the videos keep.
  let { source, videos = false, itemId }: { source: string; videos?: boolean; itemId?: number } = $props();
  // Read now, while the page is being made: the videos are mounted later, below no context.
  // svelte-ignore state_referenced_locally
  const api = videos ? useApi() : undefined;
  let box = $state<HTMLDivElement>();
  let html = $derived(render(source));

  // Runs after each new rendering, since highlighting replaces the plain code.
  $effect(() => {
    if (html && box) highlightBlocks(box);
  });

  $effect(() => {
    if (!html || !box || !videos) return;
    const blocks: { place: HTMLElement; seek: (seconds: number) => boolean }[] = [];
    const handles: Record<string, unknown>[] = [];
    for (const place of box.querySelectorAll<HTMLElement>("div.md-video[data-video]")) {
      const videoId = place.dataset.video ?? "";
      place.replaceChildren();
      const handle = untrack(() => mount(VideoBlock, { target: place, props: { videoId, itemId, api } }));
      handles.push(handle);
      blocks.push({ place, seek: handle.seek });
    }
    if (blocks.length) {
      activateTimes(box, (seconds, from) => {
        // The nearest video above the time, or the first one when the time comes before every video.
        const above = blocks.filter((b) => !!(b.place.compareDocumentPosition(from) & Node.DOCUMENT_POSITION_FOLLOWING));
        (above.at(-1) ?? blocks[0]).seek(seconds);
      });
    }
    return () => {
      for (const handle of handles) void unmount(handle);
    };
  });
</script>

<div class="md" bind:this={box}>{@html html}</div>
