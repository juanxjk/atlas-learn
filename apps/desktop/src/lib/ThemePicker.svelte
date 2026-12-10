<script lang="ts">
  import Palette from "@lucide/svelte/icons/palette";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let theme = $state(currentTheme());
</script>

<label class="m-0 flex min-w-0 items-center gap-1.5 text-muted" title="Color theme">
  <Palette size={14} aria-hidden="true" class="flex-none" />
  <select class="min-w-0 rounded-md border border-line bg-panel px-2 py-0.5 text-[.85rem] text-ink" aria-label="Color theme" bind:value={theme} onchange={() => chooseTheme(parseTheme(theme))}>
    {#each THEMES as option (option.id)}
      <option value={option.id}>{option.name}</option>
    {/each}
  </select>
</label>
