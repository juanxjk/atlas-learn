<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { onMount } from "svelte";
  import { appApi, appVersion, failure } from "../api";
  import { t } from "../i18n.svelte";
  import { LINKS, type LinkName } from "../links";

  import { filter, groups } from "./licenses";

  const all = groups();
  const total = all.reduce((n, g) => n + g.entries.length, 0);
  let search = $state("");
  const shown = $derived(filter(all, search));
  /** Groups the reader opened. Their entries are only drawn while open. */
  let open = $state<Record<string, boolean>>({});

  /** The full license texts are large, so they are loaded only when asked for. */
  let texts = $state("");
  let textsShown = $state(false);
  let textsFailed = $state(false);

  async function toggleTexts() {
    textsShown = !textsShown;
    if (!textsShown || texts) return;
    textsFailed = false;
    try {
      texts = (await import("./licenses.texts.generated.txt?raw")).default;
    } catch {
      textsFailed = true;
    }
  }

  let version = $state("");
  let unavailable = $state(false);
  let busy = $state(false);
  let error = $state("");
  /** A development build carries `+<commit>` and is alpha; a release is beta. Unknown until loaded. */
  const stage = $derived(version === "" ? null : version.includes("+") ? "alpha" : "beta");

  onMount(async () => {
    try {
      version = await appVersion();
    } catch {
      unavailable = true;
    }
  });

  async function openLink(link: LinkName) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      await appApi.openLink(link);
    } catch (e) {
      error = failure(e).message;
    } finally {
      busy = false;
    }
  }
</script>

{#snippet address(link: LinkName, label: string)}
  <span class="flex flex-wrap items-center justify-between gap-2">
    <code class="select-all [overflow-wrap:anywhere]">{LINKS[link]}</code>
    <button class="btn-sm" aria-label={label} disabled={busy} onclick={() => openLink(link)}>
      <ExternalLink size={14} />
      {t("about.open")}
    </button>
  </span>
{/snippet}

<div class="flex flex-col gap-7">
  <article class="panel settings-card">
    <div class="px-5 py-4">
      <div class="flex flex-wrap items-baseline justify-between gap-x-4">
        <h3 class="m-0 text-lg font-semibold">Atlas Learn</h3>
        <span class="text-[.85rem] text-muted">
          {t("workspace.version", { version: unavailable ? t("about.unavailable") : version })}
        </span>
      </div>
      <p class="m-0 mt-1 text-muted">{t("about.tagline")}</p>
    </div>
    <dl class="m-0 divide-y divide-line">
      <div class="flex flex-wrap items-baseline gap-x-6 gap-y-1 px-5 py-3">
        <dt class="w-28 flex-none text-muted">{t("about.author")}</dt>
        <dd class="m-0 min-w-0 flex-[1_1_16rem]">Juan Carlos {@render address("author", t("about.openAuthor"))}</dd>
      </div>
      <div class="flex flex-wrap items-baseline gap-x-6 gap-y-1 px-5 py-3">
        <dt class="w-28 flex-none text-muted">{t("about.source")}</dt>
        <dd class="m-0 min-w-0 flex-[1_1_16rem]">{@render address("repository", t("about.openRepo"))}</dd>
      </div>
      <div class="flex flex-wrap items-baseline gap-x-6 gap-y-1 px-5 py-3">
        <dt class="w-28 flex-none text-muted">{t("about.license")}</dt>
        <dd class="m-0 min-w-0 flex-[1_1_16rem]">{t("about.licenseName")}</dd>
      </div>
    </dl>
    {#if error}<p class="m-0 px-5 py-3 text-bad" role="alert">{error}</p>{/if}
  </article>

  {#if stage}
    <article class="panel settings-card">
      <p class="m-0 px-5 py-4">
        <strong class="block">{t(stage === "alpha" ? "about.alphaTitle" : "about.betaTitle")}</strong>
        {t(stage === "alpha" ? "about.alpha" : "about.beta")}
      </p>
    </article>
  {/if}

  <div>
    <h3 class="settings-heading mb-0!">{t("about.licensesTitle")}</h3>
    <p class="settings-hint mb-2">{t("about.licensesIntro", { count: total })}</p>
    <div class="panel settings-card">
      <label class="m-0 block px-5 py-4">
        <span class="mb-1 block">{t("about.licensesSearch")}</span>
        <input class="field" type="search" bind:value={search} />
      </label>
      {#each shown as group (group.license)}
        <details
          ontoggle={(e) => (open[group.license] = (e.currentTarget as HTMLDetailsElement).open)}
          open={open[group.license] || (search.trim() !== "" && shown.length <= 5)}
        >
          <summary class="cursor-pointer px-5 py-3 transition-colors hover:bg-accent/5 focus-visible:-outline-offset-2">
            <strong>{group.license}</strong> <span class="text-muted">({group.entries.length})</span>
          </summary>
          {#if open[group.license] || (search.trim() !== "" && shown.length <= 5)}
            <ul class="m-0 columns-[16rem] list-none px-5 pb-4 pt-1 text-[.85rem]">
              {#each group.entries as entry (entry.kind + entry.name + entry.version)}
                <li class="[overflow-wrap:anywhere]">
                  {entry.name} <span class="text-muted">{entry.version}</span>
                  {#if !entry.verified}<em class="text-bad" title={entry.note}> {t("about.notVerified")}</em>{/if}
                </li>
              {/each}
            </ul>
          {/if}
        </details>
      {:else}
        <p class="m-0 px-5 py-4 text-muted">{t("about.noMatch")}</p>
      {/each}
      <div class="px-5 py-4">
        <button class="btn-sm" aria-expanded={textsShown} onclick={toggleTexts}>
          {textsShown ? t("about.textsHide") : t("about.textsShow")}
        </button>
        {#if textsShown && textsFailed}
          <p class="m-0 mt-3 text-bad" role="alert">{t("about.textsFailed")}</p>
        {:else if textsShown && texts}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (so a keyboard can scroll it) -->
          <pre
            class="m-0 mt-3 max-h-96 overflow-auto whitespace-pre-wrap text-[.8rem] [overflow-wrap:anywhere]"
            tabindex="0"
            role="region"
            aria-label={t("about.textsLabel")}>{texts}</pre>
        {/if}
      </div>
    </div>
  </div>
</div>
