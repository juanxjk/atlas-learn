<script lang="ts">
  import { failure, profilesApi, type ProfileList } from "./lib/api";
  import Workspace from "./lib/Workspace.svelte";

  let profiles = $state<ProfileList | null>(null);
  let error = $state("");

  profilesApi.list().then(
    (list) => (profiles = list),
    (e) => (error = failure(e).message),
  );
</script>

{#if error}<p class="bad">{error}</p>{/if}
{#if profiles}
  {#key profiles.active}
    <Workspace profile={profiles.active} />
  {/key}
{/if}
