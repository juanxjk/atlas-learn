<script lang="ts">
  import { highlightBlocks } from "./highlight";
  import { render } from "./markdown";

  let { source }: { source: string } = $props();
  let box: HTMLDivElement;
  let html = $derived(render(source));

  // Runs after each new rendering, since highlighting replaces the plain code.
  $effect(() => {
    if (html) highlightBlocks(box);
  });
</script>

<div class="md" bind:this={box}>{@html html}</div>
