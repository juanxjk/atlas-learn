<script lang="ts">
    import { chooseLocale, i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES, parseLocale } from "./locale";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let { manage }: { manage: () => void } = $props();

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

  {#if profiles.list}
    <article class="panel flex flex-col gap-3">
      <h3 class="m-0">{t("profile.title")}</h3>
      <p class="m-0 text-muted">{t("profile.intro")}</p>
      <label>
        {t("profile.current")}
        <select
          class="field"
          value={profiles.list.active ?? ""}
          onchange={(e) => {
            const select = e.currentTarget;
            switchProfile(select.value);
            // Stays on the open profile unless the switch goes ahead.
            select.value = profiles.list?.active ?? "";
          }}
        >
          {#each profiles.list.profiles as profile (profile.id)}
            <option value={profile.id}>{profile.name}</option>
          {/each}
        </select>
      </label>
      <div><button class="btn" onclick={manage}>{t("profile.manage")}</button></div>
    </article>
  {/if}
</section>
