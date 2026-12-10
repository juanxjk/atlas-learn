<script lang="ts">
  import { onMount } from "svelte";
  import { useApi } from "./context";
  import { previewSvg } from "./excalidraw/preview";

  const api = useApi();
  let { id, title }: { id: number; title: string } = $props();
  let svg = $state("");
  let failed = $state(false);

  // The scene is not in the list, so it is fetched when this card appears.
  onMount(() => {
    let gone = false;
    api
      .drawing(id)
      .then((d) => previewSvg(d.scene))
      .then(
        (html) => {
          if (!gone) svg = html;
        },
        () => {
          if (!gone) failed = true;
        },
      );
    return () => {
      gone = true;
    };
  });
</script>

{#if svg}
  <div
    class="drawing-preview max-h-[28rem] overflow-auto rounded-md border border-dashed border-line bg-white p-1 [&_svg]:h-auto [&_svg]:max-w-full"
    role="img"
    aria-label={`Drawing: ${title}`}
  >
    <!-- Sanitized by `sanitizeSvg`: scripts, handlers, styles and outside references are gone. -->
    {@html svg}
  </div>
{:else if failed}
  <p class="text-muted">This drawing cannot be shown. Open it with Edit.</p>
{:else}
  <p class="text-muted">Loading the drawing…</p>
{/if}
