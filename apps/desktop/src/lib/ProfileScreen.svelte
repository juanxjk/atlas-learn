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
  <header class="flex flex-wrap items-center justify-between gap-4"><h2>Profiles</h2></header>
  <p class="-mt-2 text-muted">
    Each profile has its own topics and progress. Profiles have no password: anyone using this computer account can
    open them.
  </p>
  {#if error}<p class="text-bad" role="alert">{error}</p>{/if}

  <ul class="my-4 grid list-none grid-cols-[repeat(auto-fit,minmax(min(18rem,100%),1fr))] gap-4 p-0">
    {#each profiles.list?.profiles ?? [] as profile (profile.id)}
      {@const open = profile.id === profiles.list?.active}
      {@const figures = stats?.find((s) => s.id === profile.id)?.figures}
      <li class={["panel m-0 flex flex-col gap-3", open && "border-accent"]}>
        {#if editing === profile.id}
          <NameInput label="Profile name" value={profile.name} save={(name) => rename(profile.id, name)} cancel={close} />
        {:else}
          <div class="flex items-center gap-2">
            <UserRound size={20} class="flex-none text-muted" />
            <h3 class="m-0 min-w-0 text-[1.1rem] [overflow-wrap:anywhere]">{profile.name}</h3>
            <button
              class="tool-btn"
              aria-label="Rename {profile.name}"
              title="Rename"
              {@attach focusIf(profile.id)}
              onclick={() => (editing = profile.id)}><Pencil size={15} /></button
            >
          </div>
        {/if}

        {#if figures}
          <dl class="m-0 flex flex-wrap justify-between gap-x-3 gap-y-2">
            {#each counts(figures) as count (count.label)}
              <div class="flex flex-col-reverse">
                <dt class="text-xs text-muted">{count.label}</dt>
                <dd class="m-0 text-[1.35rem] tabular-nums">{count.value}</dd>
              </div>
            {/each}
          </dl>
          <p class="m-0 text-muted text-[.8rem]">{lastStudied(figures.last_studied)}</p>
        {:else if stats === null}
          <p class="m-0 text-muted text-[.8rem]">Counting…</p>
        {:else if !error}
          <p class="m-0 text-bad text-[.8rem]">Could not read this profile's data.</p>
        {/if}

        <div class="mt-auto flex min-h-[2.2rem] items-center justify-end">
          {#if open}
            <span class="inline-flex items-center gap-1.5 font-semibold text-accent"><Check size={16} /> Open now</span>
          {:else}
            <button class="btn" aria-label="Switch to {profile.name}" onclick={() => switchProfile(profile.id)}>
              <ArrowRightLeft size={15} /> Switch
            </button>
          {/if}
        </div>
      </li>
    {/each}

    <li class="flex flex-col *:flex-1">
      {#if editing === "new"}
        <div class="panel m-0 flex flex-col gap-3">
          <NameInput label="New profile name" save={create} cancel={close} />
          <p class="m-0 text-muted text-[.8rem]">It starts empty and opens right away.</p>
        </div>
      {:else}
        <button
          class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
          {@attach focusIf("new")} onclick={() => (editing = "new")}><UserPlus size={22} /> New profile</button>
      {/if}
    </li>
  </ul>
</div>
