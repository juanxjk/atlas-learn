<script lang="ts">
  import { t } from "./lib/i18n.svelte";
  import { loadProfiles, profiles } from "./lib/profiles.svelte";
  import Workspace from "./lib/Workspace.svelte";

  loadProfiles();
</script>

{#if profiles.switching}
  <p class="text-muted" role="status">{t("app.opening")}</p>
{:else if profiles.list}
  {#key profiles.list.active}
    <Workspace profile={profiles.list.active} />
  {/key}
{:else if profiles.error}
  <p class="text-bad">{profiles.error}</p>
{/if}
