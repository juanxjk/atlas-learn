<script lang="ts">
  import LayoutGrid from "@lucide/svelte/icons/layout-grid";
  import Search from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import type { Snippet } from "svelte";
  import { formatNumber, t } from "../i18n.svelte";
  import { ITEM_ICONS } from "./itemIcons";
  import type { ItemType } from "./topicFilter";

  let {
    query = $bindable(),
    type = $bindable(),
    present,
    counts,
    shown,
    children,
  }: {
    query: string;
    type: ItemType | "all";
    /** The types the topic has, whatever the text says, so no chip comes and goes while typing. */
    present: ItemType[];
    /** How many items each chip would list with the current text. */
    counts: Record<ItemType | "all", number>;
    /** How many items are listed, said to screen readers; null while nothing is filtered. */
    shown: number | null;
    /** What else changes the list, at the end of the search row. */
    children?: Snippet;
  } = $props();

  let input: HTMLInputElement;
  function clear() {
    query = "";
    input.focus();
  }
</script>

<div class="relative my-4 flex flex-col gap-2.5" role="search">
  <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
    <div class="relative min-w-0 flex-[1_1_12rem]">
      <Search
        size={16}
        class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted"
        aria-hidden="true"
      />
      <!-- The browser's own clear button is hidden: ours looks the same everywhere and has a name. -->
      <input
        class="field appearance-none !bg-panel !px-9 [&::-webkit-search-cancel-button]:hidden [&::-webkit-search-decoration]:hidden"
        type="search"
        bind:this={input}
        bind:value={query}
        placeholder={t("browse.filter")}
        aria-label={t("browse.filter")}
      />
      {#if query}
        <button
          class="icon-btn absolute right-1 top-1/2 -translate-y-1/2"
          type="button"
          aria-label={t("browse.clearText")}
          title={t("browse.clearText")}
          onclick={clear}
        >
          <X size={15} aria-hidden="true" />
        </button>
      {/if}
    </div>
    {@render children?.()}
  </div>
  {#if present.length > 1}
    <div class="flex flex-wrap gap-1.5" role="group" aria-label={t("browse.filterType")}>
      {#each ["all", ...present] as const as one (one)}
        {@const Icon = one === "all" ? LayoutGrid : ITEM_ICONS[one]}
        <button
          class="chip"
          class:empty={!counts[one]}
          type="button"
          data-type={one}
          aria-pressed={type === one}
          onclick={() => (type = one)}
        >
          <Icon size={14} aria-hidden="true" />
          {t(`browse.types.${one}`)}
          <span class="chip-count">{formatNumber(counts[one])}</span>
        </button>
      {/each}
    </div>
  {/if}
  <!-- Always in the page, so that screen readers hear the count when it changes. The chips show it to the eye; without
       them this line does. -->
  <span class={present.length > 1 || shown === null ? "sr-only" : "text-[.85rem] text-muted"} role="status">
    {shown === null ? "" : t("browse.shownCount", { count: shown })}
  </span>
</div>
