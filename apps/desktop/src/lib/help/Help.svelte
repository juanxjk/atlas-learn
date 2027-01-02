<script lang="ts">
  import Markdown from "../markdown/Markdown.svelte";
  import type { Key } from "../i18n/en";
  import { t, i18n } from "../i18n.svelte";
  import { article, FILES, HELP, titleKey } from "./articles";

  let slug = $state(HELP[0]?.slug ?? "");
  const entry = $derived(HELP.find((one) => one.slug === slug));
  const source = $derived(entry ? article(FILES, entry.slug, i18n.locale) : null);
  const title = (name: string) => t(titleKey(name) as Key);
</script>

<div>
  <header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("workspace.help")}</h2></header>
  {#if HELP.length === 0}
    <p class="text-muted">{t("help.empty")}</p>
  {:else}
    <div class="flex flex-wrap gap-6">
      <nav class="flex min-w-40 flex-col gap-1" aria-label={t("help.topics")}>
        {#each HELP as one (one.slug)}
          <button class="nav-item" aria-current={one.slug === slug} onclick={() => (slug = one.slug)}>
            {title(one.slug)}
          </button>
        {/each}
      </nav>
      <article class="panel min-w-0 flex-1">
        <h3>{title(slug)}</h3>
        {#if source}
          <Markdown {source} />
        {:else}
          <p class="text-muted">{t("help.missing")}</p>
        {/if}
        {#if entry && entry.seeAlso.length > 0}
          <p class="mt-4 text-muted">{t("help.seeAlso")}</p>
          <div class="flex flex-wrap gap-2">
            {#each entry.seeAlso as other (other)}
              <button class="btn-sm" onclick={() => (slug = other)}>{title(other)}</button>
            {/each}
          </div>
        {/if}
      </article>
    </div>
  {/if}
</div>
