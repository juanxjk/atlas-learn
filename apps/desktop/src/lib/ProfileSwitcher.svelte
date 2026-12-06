<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
  import Pencil from "@lucide/svelte/icons/pencil";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import UserRound from "@lucide/svelte/icons/user-round";
  import NameInput from "./NameInput.svelte";
  import { createProfile, profiles, renameProfile, switchProfile } from "./profiles.svelte";
  import { closeTreeUi } from "./tree-ui.svelte";

  let menu = $state(false);
  let input = $state<"create" | "rename" | null>(null);
  let active = $derived(profiles.list?.profiles.find((p) => p.id === profiles.list?.active));

  function toggle() {
    closeTreeUi();
    input = null;
    menu = !menu;
  }

  function start(kind: "create" | "rename") {
    menu = false;
    input = kind;
  }

  function choose(id: string) {
    menu = false;
    switchProfile(id);
  }

  async function create(name: string) {
    await createProfile(name);
    input = null;
  }

  async function rename(name: string) {
    await renameProfile(active!.id, name);
    input = null;
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (menu = false)} />

{#if active}
  {#if input === "rename"}
    <div><NameInput label="Profile name" value={active.name} save={rename} cancel={() => (input = null)} /></div>
  {:else}
    <button class="profile" title="Switch, create or rename profiles" aria-expanded={menu} onclick={toggle}>
      <UserRound size={16} />
      <span><span class="sr-only">Profile: </span>{active.name}</span>
      <ChevronsUpDown size={15} />
    </button>
  {/if}
  {#if input === "create"}
    <div><NameInput label="New profile name" save={create} cancel={() => (input = null)} /></div>
  {/if}
  {#if menu}
    <div class="menu profile-menu">
      {#each profiles.list!.profiles as profile (profile.id)}
        <button aria-current={profile.id === active.id} onclick={() => choose(profile.id)}>
          {#if profile.id === active.id}<Check size={15} />{:else}<i class="no-icon"></i>{/if}
          <span>{profile.name}</span>
        </button>
      {/each}
      <hr />
      <button onclick={() => start("create")}><UserPlus size={15} /> New profile…</button>
      <button onclick={() => start("rename")}><Pencil size={15} /> Rename this profile…</button>
      <p class="muted small">Profiles keep studies apart. They have no password: anyone using this computer account can open them.</p>
    </div>
  {/if}
{/if}
