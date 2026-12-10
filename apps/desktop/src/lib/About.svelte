<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { onMount } from "svelte";
  import { appApi, appVersion, failure } from "./api";
  import { LINKS, type LinkName } from "./links";

  let version = $state("");
  let busy = $state(false);
  let error = $state("");

  onMount(async () => {
    try {
      version = await appVersion();
    } catch {
      version = "unavailable";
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
      <ExternalLink size={14} /> Open
    </button>
  </span>
{/snippet}

<div>
  <header class="flex flex-wrap items-center justify-between gap-4"><h2>About</h2></header>
  <article class="panel">
    <h3>Atlas Learn</h3>
    <p>An open-source desktop app for studying with notes, quick cards and multiple-choice questions.</p>
    <p class="text-muted">Version {version}</p>
  </article>

  <article class="panel">
    <p>
      <strong>Alpha stage.</strong> Atlas Learn is unfinished. Expect bugs and breaking changes, including to your
      saved data, and don't rely on it for anything you can't lose.
    </p>
    <p>
      <strong>Vibe-coded app.</strong> The code is written mostly by an AI coding agent, directed by a person. It has
      had no independent code review or security audit. Use it at your own risk.
    </p>
  </article>

  <article class="panel">
    <dl class="[&_dd]:mx-0 [&_dd]:mb-3.5 [&_dd]:mt-0.5 [&_dt]:text-xs [&_dt]:uppercase [&_dt]:tracking-wider [&_dt]:text-muted">
      <dt>Author</dt>
      <dd>Juan Carlos {@render address("author", "Open the author's GitHub page")}</dd>
      <dt>Source code</dt>
      <dd>{@render address("repository", "Open the project repository")}</dd>
      <dt>License</dt>
      <dd>No license has been chosen yet.</dd>
    </dl>
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
  </article>
</div>
