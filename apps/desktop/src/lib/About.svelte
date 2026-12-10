<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { onMount } from "svelte";
  import { appApi, appVersion, failure } from "./api";
  import { t } from "./i18n.svelte";
  import { LINKS, type LinkName } from "./links";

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
</div>
