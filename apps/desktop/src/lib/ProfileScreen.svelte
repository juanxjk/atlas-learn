<script lang="ts">
  import ArrowRightLeft from "@lucide/svelte/icons/arrow-right-left";
  import Check from "@lucide/svelte/icons/check";
  import Pencil from "@lucide/svelte/icons/pencil";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import UserRound from "@lucide/svelte/icons/user-round";
  import { onMount } from "svelte";
  import { failure, profilesApi, type ProfileStats } from "./api";
  import NameInput from "./NameInput.svelte";
  import { counts, lastStudied } from "./profile-figures";
  import { createProfile, profiles, renameProfile, switchProfile } from "./profiles.svelte";

  let stats = $state<ProfileStats[] | null>(null);
  let error = $state("");
  /** The id being renamed, or "new" while naming a new profile. */
  let editing = $state<string | null>(null);
  /** The button to focus again when its name input closes. */
  let refocus = "";

  onMount(async () => {
    try {
      stats = await profilesApi.stats();
    } catch (e) {
      stats = [];
      error = failure(e).message;
    }
  });

  const focusIf = (id: string) => (node: HTMLButtonElement) => {
    if (refocus !== id) return;
    refocus = "";
    node.focus();
  };

  function close() {
    refocus = editing ?? "";
    editing = null;
  }

  async function rename(id: string, name: string) {
    await renameProfile(id, name);
    close();
  }

  async function create(name: string) {
    await createProfile(name);
    close();
  }
</script>

<div class="profiles-page">
  <header><h2>Profiles</h2></header>
  <p class="text-muted">
    Each profile has its own topics and progress. Profiles have no password: anyone using this computer account can
    open them.
  </p>
  {#if error}<p class="text-bad" role="alert">{error}</p>{/if}

  <ul class="profile-grid">
    {#each profiles.list?.profiles ?? [] as profile (profile.id)}
      {@const open = profile.id === profiles.list?.active}
      {@const figures = stats?.find((s) => s.id === profile.id)?.figures}
      <li class="panel profile-card" class:current={open}>
        {#if editing === profile.id}
          <NameInput label="Profile name" value={profile.name} save={(name) => rename(profile.id, name)} cancel={close} />
        {:else}
          <div class="profile-name">
            <UserRound size={20} />
            <h3>{profile.name}</h3>
            <button
              class="icon"
              aria-label="Rename {profile.name}"
              title="Rename"
              {@attach focusIf(profile.id)}
              onclick={() => (editing = profile.id)}><Pencil size={15} /></button
            >
          </div>
        {/if}

        {#if figures}
          <dl class="figures">
            {#each counts(figures) as count (count.label)}
              <div>
                <dt>{count.label}</dt>
                <dd>{count.value}</dd>
              </div>
            {/each}
          </dl>
          <p class="text-muted text-[.8rem]">{lastStudied(figures.last_studied)}</p>
        {:else if stats === null}
          <p class="text-muted text-[.8rem]">Counting…</p>
        {:else if !error}
          <p class="text-bad text-[.8rem]">Could not read this profile's data.</p>
        {/if}

        <div class="profile-foot">
          {#if open}
            <span class="open-now"><Check size={16} /> Open now</span>
          {:else}
            <button class="btn" aria-label="Switch to {profile.name}" onclick={() => switchProfile(profile.id)}>
              <ArrowRightLeft size={15} /> Switch
            </button>
          {/if}
        </div>
      </li>
    {/each}

    <li class="new-profile">
      {#if editing === "new"}
        <div class="panel profile-card">
          <NameInput label="New profile name" save={create} cancel={close} />
          <p class="text-muted text-[.8rem]">It starts empty and opens right away.</p>
        </div>
      {:else}
        <button class="btn" {@attach focusIf("new")} onclick={() => (editing = "new")}><UserPlus size={22} /> New profile</button>
      {/if}
    </li>
  </ul>
</div>
