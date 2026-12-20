<script lang="ts">
  import { highlightBlocks } from "./highlight";
  import { render } from "./markdown";
  import { activateTimes } from "./videoTokens";

  // `seek` is given only where a video player is on the page: then a time written in the note, `[1:30]`, is a button.
  let { source, seek }: { source: string; seek?: (seconds: number) => void } = $props();
  let box = $state<HTMLDivElement>();
  let html = $derived(render(source));

  // Runs after each new rendering, since highlighting replaces the plain code.
  $effect(() => {
    if (html && box) highlightBlocks(box);
  });
  $effect(() => {
    if (html && box && seek) activateTimes(box, seek);
  });
</script>

<!-- Remade when a player appears or goes, so a button never outlives it. -->
{#key !!seek}
  <div class="md" bind:this={box}>{@html html}</div>
{/key}
