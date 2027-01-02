<script lang="ts">
  import CloseDialog from "./lib/shell/CloseDialog.svelte";
  import { watchClose } from "./lib/closeGuard.svelte";
  import { warningText } from "./lib/errors";
  import { t } from "./lib/i18n.svelte";
  import { loadProfiles, profiles } from "./lib/profiles/profiles.svelte";
  import ProfileScreen from "./lib/profiles/ProfileScreen.svelte";
  import Workspace from "./lib/shell/Workspace.svelte";

  void loadProfiles();
  watchClose();
</script>

<CloseDialog />

{#if profiles.switching}
  <p class="text-muted" role="status">{t("app.opening")}</p>
{:else if profiles.list}
  {#if profiles.list.active}
    {#key profiles.list.active}
      <Workspace profile={profiles.list.active} />
    {/key}
  {:else}
    <!-- Nothing could be opened, for example a profile on a drive that is not connected. -->
    <main class="mx-auto max-w-4xl px-4 pb-12 pt-6">
      <h1 class="m-0 text-[1.2rem]">{t("profile.noneOpen")}</h1>
      {#if profiles.list.warning}<p class="text-bad" role="alert">{warningText(profiles.list.warning)}</p>{/if}
      <p class="text-muted">{t("profile.noneOpenHint")}</p>
      <ProfileScreen />
    </main>
  {/if}
{:else if profiles.error}
  <p class="text-bad">{profiles.error}</p>
{/if}
