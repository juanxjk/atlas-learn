<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Circle from "@lucide/svelte/icons/circle";
  import { t } from "./i18n.svelte";

  /** The learned toggle for the top-right corner of a card. The parent must be `relative`. */
  let { learned, toggle }: { learned: boolean; toggle: () => void } = $props();
  const label = $derived(learned ? t("browse.unlearn") : t("browse.learn"));
</script>

<button
  class="btn group absolute top-2 right-2 !p-1.5"
  class:text-good={learned}
  aria-label={label}
  aria-pressed={learned}
  onclick={toggle}
>
  {#if learned}<Check size={16} />{:else}<Circle size={16} />{/if}
  <span
    role="tooltip"
    class="pointer-events-none absolute top-full right-0 z-10 mt-1.5 rounded-md bg-ink px-2.5 py-1 text-xs font-medium whitespace-nowrap text-bg opacity-0 shadow-lg transition-opacity delay-150 group-hover:opacity-100 group-focus-visible:opacity-100"
  >
    {label}
  </span>
</button>
