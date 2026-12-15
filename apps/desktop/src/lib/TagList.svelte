<script lang="ts">
  import { t } from "./i18n.svelte";
  import Tag from "./Tag.svelte";

  let { tags }: { tags: readonly string[] } = $props();
</script>

{#if tags.length}
  <span class="inline-flex flex-wrap items-center gap-1" role="group" aria-label={t("tags.label")}>
    {#each tags as tag (tag)}<Tag label={tag} />{/each}
  </span>
{/if}
