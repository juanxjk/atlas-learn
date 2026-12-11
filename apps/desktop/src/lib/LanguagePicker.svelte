<script lang="ts">
  import Languages from "@lucide/svelte/icons/languages";
  import { chooseLocale, i18n, t } from "./i18n.svelte";
  import { LOCALES, parseLocale } from "./locale";

  // "" is the system choice.
  let value = $state<string>(i18n.choice ?? "");
</script>

<label class="m-0 flex min-w-0 items-center gap-1.5 text-muted" title={t("language.label")}>
  <Languages size={14} aria-hidden="true" class="flex-none" />
  <select class="min-w-0 rounded-md border border-line bg-panel px-2 py-0.5 text-[.85rem] text-ink" aria-label={t("language.label")} bind:value onchange={() => chooseLocale(parseLocale(value))}>
    <option value="">{t("language.system")}</option>
    {#each LOCALES as option (option.id)}
      <option value={option.id}>{option.name}</option>
    {/each}
  </select>
</label>
