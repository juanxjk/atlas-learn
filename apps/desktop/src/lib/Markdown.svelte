<script lang="ts">
  import { untrack } from "svelte";
  import { highlightBlocks } from "./highlight";
  import { render } from "./markdown";

  let {
    source,
    after,
  }: {
    source: string;
    /** Runs after each new rendering, with the element that holds it; what it returns runs before the next one. */
    after?: (root: HTMLElement) => () => void;
  } = $props();
  let box: HTMLDivElement;
  let html = $derived(render(source));

  // Runs after each new rendering, since highlighting replaces the plain code. A rendering replaces everything in the
  // box, so what `after` added is taken away first and added again.
  $effect(() => {
    if (!html) return;
    highlightBlocks(box);
    const attach = after;
    return attach && untrack(() => attach(box));
  });
</script>

<div class="md" bind:this={box}>{@html html}</div>
