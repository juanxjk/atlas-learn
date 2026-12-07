<script lang="ts">
  import Palette from "@lucide/svelte/icons/palette";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let theme = $state(currentTheme());
</script>

<label class="theme-picker" title="Color theme">
  <Palette size={14} aria-hidden="true" />
  <select aria-label="Color theme" bind:value={theme} onchange={() => chooseTheme(parseTheme(theme))}>
    {#each THEMES as option (option.id)}
      <option value={option.id}>{option.name}</option>
    {/each}
  </select>
</label>
