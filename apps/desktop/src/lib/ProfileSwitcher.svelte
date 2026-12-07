<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
  import UserRound from "@lucide/svelte/icons/user-round";
  import UsersRound from "@lucide/svelte/icons/users-round";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { closeTreeUi } from "./tree-ui.svelte";

  let { manage, managing }: { manage: () => void; managing: boolean } = $props();

  let menu = $state(false);
  let active = $derived(profiles.list?.profiles.find((p) => p.id === profiles.list?.active));

  function toggle() {
    closeTreeUi();
    menu = !menu;
  }

  function choose(id: string) {
    menu = false;
    switchProfile(id);
  }

  function openScreen() {
    menu = false;
    manage();
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (menu = false)} />

{#if active}
  <button class="profile" class:active={managing} title="Switch or manage profiles" aria-expanded={menu} onclick={toggle}>
    <UserRound size={16} />
    <span><span class="sr-only">Profile: </span>{active.name}</span>
    <ChevronsUpDown size={15} />
  </button>
  {#if menu}
    <div class="menu profile-menu">
      {#each profiles.list!.profiles as profile (profile.id)}
        <button aria-current={profile.id === active.id} onclick={() => choose(profile.id)}>
          {#if profile.id === active.id}<Check size={15} />{:else}<i class="no-icon"></i>{/if}
          <span>{profile.name}</span>
        </button>
      {/each}
      <hr />
      <button onclick={openScreen}><UsersRound size={15} /> Manage profiles</button>
    </div>
  {/if}
{/if}
