<script lang="ts">
  import About from "./About.svelte";
  import Agents from "./Agents.svelte";
  import { chooseLocale, i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES, parseLocale } from "./locale";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { previewPrefs, setPreviews } from "./videoPreviews.svelte";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  type Tab = "general" | "agents" | "about";
  const tabs: Tab[] = ["general", "agents", "about"];
  const labels: Record<Tab, Key> = { general: "settings.general", agents: "workspace.agents", about: "workspace.about" };

  let { manage, tab = "general" }: { manage: () => void; tab?: Tab } = $props();

  // svelte-ignore state_referenced_locally
  let current = $state<Tab>(tab);

  /** Arrow keys, Home and End move between the tabs. */
  function tabKey(e: KeyboardEvent) {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    const next = e.key === "Home" ? 0 : e.key === "End" ? tabs.length - 1 : (tabs.indexOf(current) + step + tabs.length) % tabs.length;
    if (!step && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    current = tabs[next];
    document.getElementById(`settings-tab-${current}`)?.focus();
  }

  let theme = $state(currentTheme());
  // "" is the system choice.
  let locale = $state<string>(i18n.choice ?? "");
</script>

<section class="flex flex-col gap-4" class:max-w-xl={current !== "about"}>
  <h2 class="m-0">{t("settings.title")}</h2>

  <div class="flex gap-1.5" role="tablist" aria-label={t("settings.tabs")}>
    {#each tabs as id (id)}
      <button
        class="btn"
        class:active={current === id}
        role="tab"
        id="settings-tab-{id}"
        aria-selected={current === id}
        aria-controls="settings-panel-{id}"
        tabindex={current === id ? 0 : -1}
        onclick={() => (current = id)}
        onkeydown={tabKey}
      >{t(labels[id])}</button>
    {/each}
  </div>

  {#if current === "agents"}
    <div role="tabpanel" id="settings-panel-agents" aria-labelledby="settings-tab-agents"><Agents /></div>
  {:else if current === "about"}
    <div role="tabpanel" id="settings-panel-about" aria-labelledby="settings-tab-about"><About /></div>
  {:else}
  <div class="flex max-w-xl flex-col gap-4" role="tabpanel" id="settings-panel-general" aria-labelledby="settings-tab-general">

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.appearance")}</h3>
    <label>
      {t("theme.label")}
      <select class="field" id="setting-theme" bind:value={theme} onchange={() => chooseTheme(parseTheme(theme))}>
        {#each THEMES as option (option.id)}
          <option value={option.id}>{t(`theme.${option.id}` as Key)}</option>
        {/each}
      </select>
    </label>
  </article>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.privacy")}</h3>
    <label class="flex items-start gap-2">
      <input class="mt-1" type="checkbox" id="setting-video-previews" checked={previewPrefs.on} onchange={(e) => setPreviews(e.currentTarget.checked)} />
      <span>
        {t("settings.videoPreviews")}
        <span class="block text-muted text-[.85rem]">{t("settings.videoPreviews.hint")}</span>
      </span>
    </label>
    <p class="m-0 text-muted text-[.85rem]">{t("settings.videoPlayer")}</p>
  </article>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.language")}</h3>
    <label>
      {t("language.label")}
      <select class="field" id="setting-language" bind:value={locale} onchange={() => chooseLocale(parseLocale(locale))}>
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
  </div>
  {/if}
</section>
