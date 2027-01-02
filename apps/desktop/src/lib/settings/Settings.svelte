<script lang="ts">
  import Bot from "@lucide/svelte/icons/bot";
  import Info from "@lucide/svelte/icons/info";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import About from "./About.svelte";
  import Agents from "./Agents.svelte";
  import { chooseLocale, i18n, t } from "../i18n.svelte";
  import type { Key } from "../i18n/en";
  import { LOCALES, parseLocale } from "../locale";
  import { profiles, switchProfile } from "../profiles/profiles.svelte";
  import { previewPrefs, setPreviews } from "../video/videoPreviews.svelte";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "../theme";

  type Tab = "general" | "agents" | "about";
  const tabs: Tab[] = ["general", "agents", "about"];
  const labels: Record<Tab, Key> = {
    general: "settings.general",
    agents: "workspace.agents",
    about: "workspace.about",
  };

  const icons = { general: SlidersHorizontal, agents: Bot, about: Info };

  let { manage, tab = "general" }: { manage: () => void; tab?: Tab } = $props();

  // svelte-ignore state_referenced_locally
  let current = $state<Tab>(tab);

  /** Arrow keys, Home and End move between the tabs. */
  function tabKey(e: KeyboardEvent) {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    const next =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? tabs.length - 1
          : (tabs.indexOf(current) + step + tabs.length) % tabs.length;
    if (!step && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    current = tabs[next];
    document.getElementById(`settings-tab-${current}`)?.focus();
  }

  let theme = $state(currentTheme());
  // "" is the system choice.
  let locale = $state<string>(i18n.choice ?? "");
</script>

<section class="flex w-full max-w-3xl flex-col gap-6">
  <header class="flex flex-col gap-3">
    <h2 class="m-0 text-2xl font-semibold">{t("settings.title")}</h2>

    <div class="flex flex-wrap gap-x-1 border-b border-line" role="tablist" aria-label={t("settings.tabs")}>
      {#each tabs as id (id)}
        {@const Icon = icons[id]}
        <button
          class="-mb-px inline-flex cursor-pointer items-center gap-2 rounded-t-md border-0 border-b-2 border-transparent bg-transparent px-3 py-2 font-medium text-muted transition-colors hover:text-ink focus-visible:-outline-offset-2 aria-selected:border-accent aria-selected:text-ink"
          role="tab"
          id="settings-tab-{id}"
          aria-selected={current === id}
          aria-controls="settings-panel-{id}"
          tabindex={current === id ? 0 : -1}
          onclick={() => (current = id)}
          onkeydown={tabKey}
        >
          <Icon size={16} class="flex-none" />
          {t(labels[id])}
        </button>
      {/each}
    </div>
  </header>

  {#if current === "agents"}
    <div class="min-w-0" role="tabpanel" id="settings-panel-agents" aria-labelledby="settings-tab-agents">
      <Agents />
    </div>
  {:else if current === "about"}
    <div class="min-w-0" role="tabpanel" id="settings-panel-about" aria-labelledby="settings-tab-about"><About /></div>
  {:else}
    <div class="flex flex-col gap-7" role="tabpanel" id="settings-panel-general" aria-labelledby="settings-tab-general">
      <div>
        <h3 class="settings-heading">{t("settings.appearance")}</h3>
        <div class="panel settings-card">
          <div class="settings-row">
            <label class="m-0 min-w-0 flex-[1_1_14rem]" for="setting-theme">{t("theme.label")}</label>
            <select
              class="field w-52 max-w-full"
              id="setting-theme"
              bind:value={theme}
              onchange={() => chooseTheme(parseTheme(theme))}
            >
              {#each THEMES as option (option.id)}
                <option value={option.id}>{t(`theme.${option.id}` as Key)}</option>
              {/each}
            </select>
          </div>
          <div class="settings-row">
            <label class="m-0 min-w-0 flex-[1_1_14rem]" for="setting-language">{t("language.label")}</label>
            <select
              class="field w-52 max-w-full"
              id="setting-language"
              bind:value={locale}
              onchange={() => chooseLocale(parseLocale(locale))}
            >
              <option value="">{t("language.system")}</option>
              {#each LOCALES as option (option.id)}
                <option value={option.id}>{option.name}</option>
              {/each}
            </select>
          </div>
        </div>
      </div>

      {#if profiles.list}
        <div>
          <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
            <h3 class="m-0 text-base font-semibold">{t("profile.title")}</h3>
            <button class="btn-sm" onclick={manage}>{t("profile.manage")}</button>
          </div>
          <div class="panel settings-card">
            <div class="settings-row">
              <div class="min-w-0 flex-[1_1_14rem]">
                <label class="m-0" for="setting-profile">{t("settings.currentProfile")}</label>
                <p class="settings-hint" id="setting-profile-hint">{t("profile.intro")}</p>
              </div>
              <select
                class="field w-52 max-w-full"
                id="setting-profile"
                aria-describedby="setting-profile-hint"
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
            </div>
          </div>
        </div>
      {/if}

      <div>
        <h3 class="settings-heading">{t("settings.privacy")}</h3>
        <div class="panel settings-card">
          <div class="settings-row flex-nowrap! items-start!">
            <div class="min-w-0 flex-1">
              <label class="m-0 cursor-pointer" for="setting-video-previews">{t("settings.videoPreviews")}</label>
              <p class="settings-hint" id="setting-video-previews-hint">{t("settings.videoPreviews.hint")}</p>
            </div>
            <input
              class="switch mt-0.5"
              type="checkbox"
              role="switch"
              id="setting-video-previews"
              aria-describedby="setting-video-previews-hint"
              checked={previewPrefs.on}
              onchange={(e) => setPreviews(e.currentTarget.checked)}
            />
          </div>
          <p class="settings-hint mt-0! px-5 py-3.5">{t("settings.videoPlayer")}</p>
        </div>
      </div>
    </div>
  {/if}
</section>
