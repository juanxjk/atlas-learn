<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
  import UserRound from "@lucide/svelte/icons/user-round";
  import UsersRound from "@lucide/svelte/icons/users-round";
  import { t } from "../i18n.svelte";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { closeTreeUi } from "../topics/tree-ui.svelte";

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
  <button
    class={[
      "flex w-full cursor-pointer items-center gap-2 rounded-lg border bg-panel px-2.5 py-1.5 text-left",
      managing ? "border-accent text-accent" : "border-line text-ink",
    ]}
    title={t("profile.switchTitle")}
    aria-expanded={menu}
    onclick={toggle}
  >
    <UserRound size={16} class="flex-none" />
    <span class="min-w-0 flex-1 truncate"><span class="sr-only">{t("profile.current")} </span>{active.name}</span>
    <ChevronsUpDown size={15} class="flex-none" />
  </button>
  {#if menu}
    <div class="menu menu-box max-h-[50vh] flex-none overflow-auto">
      {#each profiles.list!.profiles as profile (profile.id)}
        <button class="menu-item" aria-current={profile.id === active.id} onclick={() => choose(profile.id)}>
          {#if profile.id === active.id}<Check size={15} class="flex-none" />{:else}<i class="w-[15px] flex-none"
            ></i>{/if}
          <span class="min-w-0 flex-1 truncate">{profile.name}</span>
        </button>
      {/each}
      <hr class="my-1 w-full border-0 border-t border-line" />
      <button class="menu-item" onclick={openScreen}><UsersRound size={15} /> {t("profile.manage")}</button>
    </div>
  {/if}
{/if}
