<script lang="ts">
  import ArrowRightLeft from "@lucide/svelte/icons/arrow-right-left";
  import Check from "@lucide/svelte/icons/check";
  import Pencil from "@lucide/svelte/icons/pencil";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import UserRound from "@lucide/svelte/icons/user-round";
  import { onMount } from "svelte";
  import { failure, foldersApi, type FolderCheck, profilesApi, type ProfileStats } from "./api";
  import { messageOf } from "./errors";
  import { t } from "./i18n.svelte";
  import NameInput from "./NameInput.svelte";
  import { counts, lastStudied } from "./profile-figures";
  import { createProfile, loadProfiles, profiles, renameProfile, switchProfile } from "./profiles.svelte";

  let stats = $state<ProfileStats[] | null>(null);
  let error = $state("");
  /** The folder an earlier build was set to use, told once. */
  let oldFolder = $state<string | null>(null);
  /** The id being renamed, or "new" while naming a new profile. */
  let editing = $state<string | null>(null);
  /** The button to focus again when its name input closes. */
  let refocus = "";

  onMount(async () => {
    oldFolder = await foldersApi.oldDataFolder().catch(() => null);
    try {
      stats = await profilesApi.stats();
    } catch (e) {
      stats = [];
      error = failure(e).message;
    }
  });

  /** What is being asked for a profile's folder: a folder just picked, or moving back. */
  let folderFlow = $state<{ id: string; check: FolderCheck | null } | null>(null);
  let busy = $state(false);
  /** A move that stood but left something to say, in the active language. */
  let notice = $state("");

  async function reload() {
    await loadProfiles();
    stats = await profilesApi.stats().catch(() => stats);
  }

  async function guarded(work: () => Promise<void>) {
    if (busy) return;
    busy = true;
    error = "";
    notice = "";
    try {
      await work();
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  const chooseFolder = (id: string) =>
    guarded(async () => {
      const folder = await foldersApi.pick(t("profile.pickTitle"));
      if (folder) folderFlow = { id, check: await foldersApi.check(folder) };
    });

  const applyFolder = (moveData: boolean) =>
    guarded(async () => {
      if (!folderFlow?.check) return;
      const warning = await foldersApi.setProfileFolder(folderFlow.id, folderFlow.check.folder, moveData);
      if (warning) notice = messageOf({ message: warning, code: "rejected" });
      folderFlow = null;
      await reload();
    });

  const moveBack = (id: string) =>
    guarded(async () => {
      const warning = await foldersApi.setProfileFolder(id, null, true);
      if (warning) notice = messageOf({ message: warning, code: "rejected" });
      folderFlow = null;
      await reload();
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
  <header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("profile.title")}</h2></header>
  <p class="-mt-2 text-muted">
    {t("profile.intro")}
  </p>
  {#if oldFolder}<p class="panel text-muted" role="status">{t("profile.oldFolder", { folder: oldFolder })}</p>{/if}
  {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
  {#if notice}<p class="text-bad" role="status">{notice}</p>{/if}

  <ul class="my-4 grid list-none grid-cols-[repeat(auto-fit,minmax(min(18rem,100%),1fr))] gap-4 p-0">
    {#each profiles.list?.profiles ?? [] as profile (profile.id)}
      {@const open = profile.id === profiles.list?.active}
      {@const figures = stats?.find((s) => s.id === profile.id)?.figures}
      {@const available = stats?.find((s) => s.id === profile.id)?.available ?? true}
      <li class={["panel m-0 flex flex-col gap-3", open && "border-accent"]}>
        {#if editing === profile.id}
          <NameInput label={t("profile.name")} value={profile.name} save={(name) => rename(profile.id, name)} cancel={close} />
        {:else}
          <div class="flex items-center gap-2">
            <UserRound size={20} class="flex-none text-muted" />
            <h3 class="m-0 min-w-0 text-[1.1rem] [overflow-wrap:anywhere]">{profile.name}</h3>
            <button
              class="tool-btn"
              aria-label={t("common.renameTarget", { name: profile.name })}
              title={t("common.rename")}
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
          <p class="m-0 text-muted text-[.8rem]">{t("profile.counting")}</p>
        {:else if !error}
          <p class="m-0 text-bad text-[.8rem]">{t("profile.unreadable")}</p>
        {/if}

        <div class="flex flex-col gap-0.5">
          <span class="text-xs text-muted">{t("profile.folder")}</span>
          <code class="text-[.8rem] [overflow-wrap:anywhere]">{profile.folder ?? t("profile.defaultPlace")}</code>
          {#if !available}<p class="m-0 text-bad text-[.8rem]" role="alert">{t("profile.unavailable")}</p>{/if}
        </div>

        {#if folderFlow?.id === profile.id}
          <div class="flex flex-col gap-2" role="group" aria-label={t("profile.folderOf", { name: profile.name })}>
            {#if folderFlow.check}
              <code class="text-[.8rem] [overflow-wrap:anywhere]">{folderFlow.check.folder}</code>
              <p class="m-0 text-[.85rem]">
                {#if folderFlow.check.holds_profile}
                  {folderFlow.check.name
                    ? t("profile.folderHolds", { name: folderFlow.check.name, profile: profile.name })
                    : t("profile.folderHoldsUnnamed", { profile: profile.name })}
                {:else}
                  {t("profile.folderEmpty", { profile: profile.name })}
                {/if}
              </p>
              <p class="m-0 text-muted text-[.8rem]">{t("profile.syncWarning")}</p>
              <div class="flex flex-wrap gap-2">
                {#if folderFlow.check.holds_profile}
                  <button class="btn-primary" disabled={busy} onclick={() => applyFolder(false)}>{t("profile.useIt")}</button>
                {:else}
                  <button class="btn-primary" disabled={busy} onclick={() => applyFolder(true)}>{t("profile.moveHere")}</button>
                {/if}
                <button class="btn" disabled={busy} onclick={() => (folderFlow = null)}>{t("common.cancel")}</button>
              </div>
            {:else}
              <p class="m-0 text-[.85rem]">{t("profile.moveBackText", { profile: profile.name })}</p>
              <div class="flex flex-wrap gap-2">
                <button class="btn-primary" disabled={busy} onclick={() => moveBack(profile.id)}>{t("profile.moveBack")}</button>
                <button class="btn" disabled={busy} onclick={() => (folderFlow = null)}>{t("common.cancel")}</button>
              </div>
            {/if}
          </div>
        {:else}
          <div class="flex flex-wrap gap-2">
            <button class="btn" disabled={busy} aria-label={t("profile.chooseFolderFor", { name: profile.name })} onclick={() => chooseFolder(profile.id)}>{t("profile.chooseFolder")}</button>
            {#if profile.folder}
              <button class="btn" disabled={busy} onclick={() => (folderFlow = { id: profile.id, check: null })}>{t("profile.useDefaultPlace")}</button>
            {/if}
          </div>
        {/if}

        <div class="mt-auto flex min-h-[2.2rem] items-center justify-end">
          {#if open}
            <span class="inline-flex items-center gap-1.5 font-semibold text-accent"><Check size={16} /> {t("profile.openNow")}</span>
          {:else if available}
            <button class="btn" disabled={busy} aria-label={t("profile.switchTo", { name: profile.name })} onclick={() => switchProfile(profile.id)}>
              <ArrowRightLeft size={15} /> {t("profile.switch")}
            </button>
          {/if}
        </div>
      </li>
    {/each}

    <li class="flex flex-col *:flex-1">
      {#if editing === "new"}
        <div class="panel m-0 flex flex-col gap-3">
          <NameInput label={t("profile.newName")} save={create} cancel={close} />
          <p class="m-0 text-muted text-[.8rem]">{t("profile.startsEmpty")}</p>
        </div>
      {:else}
        <button
          class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
          {@attach focusIf("new")} onclick={() => (editing = "new")}><UserPlus size={22} /> {t("profile.new")}</button>
      {/if}
    </li>
  </ul>
</div>
