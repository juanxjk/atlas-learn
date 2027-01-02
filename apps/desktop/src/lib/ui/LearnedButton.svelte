<script lang="ts">
  import Circle from "@lucide/svelte/icons/circle";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import { t } from "../i18n.svelte";

  /** The learned toggle for the top-right corner of a card. The parent must be `relative`. */
  let { learned, toggle }: { learned: boolean; toggle: () => void } = $props();
  const label = $derived(learned ? t("browse.unlearn") : t("browse.learn"));
</script>

<button
  class="group absolute top-3 right-3 flex size-8 cursor-pointer items-center justify-center p-0 rounded-full border border-transparent bg-transparent hover:border-line hover:bg-bg"
  class:text-muted={!learned}
  class:text-good={learned}
  aria-label={label}
  aria-pressed={learned}
  onclick={toggle}
>
  {#if learned}<CircleCheck size={20} />{:else}<Circle size={18} />{/if}
  <span
    role="tooltip"
    class="pointer-events-none absolute top-full right-0 z-10 mt-1.5 rounded-md bg-ink px-2.5 py-1 text-xs font-medium whitespace-nowrap text-bg opacity-0 shadow-lg transition-opacity delay-150 group-hover:opacity-100 group-focus-visible:opacity-100"
  >
    {label}
  </span>
</button>
