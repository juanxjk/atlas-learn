<script lang="ts">
  import { chooseLocale, i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES, parseLocale } from "./locale";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let theme = $state(currentTheme());
  // "" is the system choice.
  let locale = $state<string>(i18n.choice ?? "");
</script>

<section class="flex max-w-xl flex-col gap-4">
  <h2 class="m-0">{t("settings.title")}</h2>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.appearance")}</h3>
    <label>
      {t("theme.label")}
      <select class="field" bind:value={theme} onchange={() => chooseTheme(parseTheme(theme))}>
        {#each THEMES as option (option.id)}
          <option value={option.id}>{t(`theme.${option.id}` as Key)}</option>
        {/each}
      </select>
    </label>
  </article>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.language")}</h3>
    <label>
      {t("language.label")}
      <select class="field" bind:value={locale} onchange={() => chooseLocale(parseLocale(locale))}>
        <option value="">{t("language.system")}</option>
        {#each LOCALES as option (option.id)}
          <option value={option.id}>{option.name}</option>
        {/each}
      </select>
    </label>
  </article>
</section>
