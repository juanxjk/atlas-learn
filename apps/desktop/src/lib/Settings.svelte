<script lang="ts">
  import { appApi, failure, type AgentSetup } from "./api";
  import { chooseLocale, i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES, parseLocale } from "./locale";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let { manage }: { manage: () => void } = $props();

  let theme = $state(currentTheme());
  // "" is the system choice.
  let locale = $state<string>(i18n.choice ?? "");

  /** How to connect an AI agent to the open profile. Read again when the profile changes. */
  let setup = $state<AgentSetup | null>(null);
  let setupError = $state("");
  $effect(() => {
    const active = profiles.list?.active;
    setup = null;
    setupError = "";
    if (!active) return;
    // A reply for a profile that is no longer the open one is dropped.
    const current = () => profiles.list?.active === active;
    appApi.agentSetup(active).then(
      (found) => current() && (setup = found),
      (e) => current() && (setupError = failure(e).message || t("agents.failed")),
    );
  });

  /** The text last copied, so its button can say so. */
  let copied = $state("");
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = text;
    } catch {
      copied = "";
      setupError = t("import.copyFailed");
    }
  }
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

  {#if setup || setupError}
    <article class="panel flex flex-col gap-3">
      <h3 class="m-0">{t("settings.agents")}</h3>
      <p class="m-0 text-muted">{t("agents.intro")}</p>
      {#if setupError}<p class="text-bad m-0" role="alert">{setupError}</p>{/if}
      {#if setup}
        <p class="m-0"><strong>{t("agents.writesTo", { name: setup.profile })}</strong></p>
        <p class="m-0 text-muted">{t("agents.warning")}</p>
        <p class="m-0">{t("agents.claude")}</p>
        <pre class="field m-0 overflow-x-auto whitespace-pre-wrap break-all">{setup.claude}</pre>
        <div>
          <button class="btn" onclick={() => copy(setup!.claude)}>
            {copied === setup.claude ? t("import.copied") : t("import.copy")}
          </button>
        </div>
        <p class="m-0">{t("agents.config")}</p>
        <pre class="field m-0 overflow-x-auto">{setup.config}</pre>
        <div>
          <button class="btn" onclick={() => copy(setup!.config)}>
            {copied === setup.config ? t("import.copied") : t("import.copy")}
          </button>
        </div>
        <p class="m-0 text-muted">{t("agents.moved")}</p>
      {/if}
    </article>
  {/if}
</section>
