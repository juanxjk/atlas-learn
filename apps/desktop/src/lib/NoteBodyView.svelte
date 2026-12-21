<script lang="ts">
  import NoteHighlights from "./NoteHighlights.svelte";
  import VideoPanel from "./VideoPanel.svelte";

  /**
   * A saved note as it is read: its video, if it has one, above its text. A time written in the text moves the video,
   * when the note has one.
   */
  let {
    itemId,
    source,
    change,
    captionsError = null,
    title = "",
  }: { itemId: number; source: string; change: (body: string) => Promise<void>; captionsError?: string | null; title?: string } = $props();

  let panel = $state<VideoPanel>();
  let has = $state(false);
  // One function for the life of the note, so the buttons made from the text never keep an old one.
  const seek = (seconds: number) => void panel?.seek(seconds);
</script>

<VideoPanel bind:this={panel} bind:has {itemId} {captionsError} noteTitle={title} text={source} />
<NoteHighlights {itemId} {source} {change} seek={has ? seek : undefined} />
