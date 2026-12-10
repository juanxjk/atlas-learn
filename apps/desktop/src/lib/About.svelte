<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { onMount } from "svelte";
  import { appApi, appVersion, failure } from "./api";
  import { t } from "./i18n.svelte";
  import { LINKS, type LinkName } from "./links";

  import { filter, groups } from "./licenses";

  const all = groups();
  const total = all.reduce((n, g) => n + g.entries.length, 0);
  let search = $state("");
  const shown = $derived(filter(all, search));
  /** Groups the reader opened. Their entries are only drawn while open. */
  let open = $state<Record<string, boolean>>({});

  let version = $state("");
  let unavailable = $state(false);
  let busy = $state(false);
  let error = $state("");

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
  <span class="mt-1 flex flex-wrap items-center gap-2">
    <code class="select-all [overflow-wrap:anywhere]">{LINKS[link]}</code>
    <button class="btn-sm" aria-label={label} disabled={busy} onclick={() => openLink(link)}>
      <ExternalLink size={14} /> {t("about.open")}
    </button>
  </span>
{/snippet}

<div>
  <header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("workspace.about")}</h2></header>
  <article class="panel">
    <h3>Atlas Learn</h3>
    <p>{t("about.tagline")}</p>
    <p class="text-muted">{t("workspace.version", { version: unavailable ? t("about.unavailable") : version })}</p>
  </article>

  <article class="panel">
    <p>
      <strong>{t("about.alphaTitle")}</strong> {t("about.alpha")}
    </p>
    <p>
      <strong>{t("about.vibeTitle")}</strong> {t("about.vibe")}
    </p>
  </article>

  <article class="panel">
    <dl class="[&_dd]:mx-0 [&_dd]:mb-3.5 [&_dd]:mt-0.5 [&_dt]:text-xs [&_dt]:uppercase [&_dt]:tracking-wider [&_dt]:text-muted">
      <dt>{t("about.author")}</dt>
      <dd>Juan Carlos {@render address("author", t("about.openAuthor"))}</dd>
      <dt>{t("about.source")}</dt>
      <dd>{@render address("repository", t("about.openRepo"))}</dd>
      <dt>{t("about.license")}</dt>
      <dd>{t("about.noLicense")}</dd>
    </dl>
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
  </article>

  <article class="panel">
    <h3>Open-source licenses</h3>
    <p class="text-muted">
      Atlas Learn is built on {total} packages, crates and fonts by other people, grouped here by license. Fonts marked
      "not verified" still need their license confirmed from the font's own project.
    </p>
    <label>Search by name or license <input class="field" type="search" bind:value={search} /></label>
    {#each shown as group (group.license)}
      <details
        ontoggle={(e) => (open[group.license] = (e.currentTarget as HTMLDetailsElement).open)}
        open={open[group.license] || (search.trim() !== "" && shown.length <= 5)}
      >
        <summary><strong>{group.license}</strong> <span class="text-muted">({group.entries.length})</span></summary>
        {#if open[group.license] || (search.trim() !== "" && shown.length <= 5)}
          <ul class="m-0 columns-[16rem] list-none p-0 text-[.85rem]">
            {#each group.entries as entry (entry.kind + entry.name + entry.version)}
              <li class="[overflow-wrap:anywhere]">
                {entry.name} <span class="text-muted">{entry.version}</span>
                {#if !entry.verified}<em class="text-bad" title={entry.note}> not verified</em>{/if}
              </li>
            {/each}
          </ul>
        {/if}
      </details>
    {:else}
      <p>No match.</p>
    {/each}
  </article>
</div>
