<script lang="ts">
  import ArrowRightLeft from "@lucide/svelte/icons/arrow-right-left";
  import Check from "@lucide/svelte/icons/check";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Star from "@lucide/svelte/icons/star";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import UserRound from "@lucide/svelte/icons/user-round";
  import { onMount } from "svelte";
  import { failure, foldersApi, profilesApi, type ProfileStats } from "./api";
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
  /** Where the new profile will live; `null` is the app's own place. */
  let newFolder = $state<string | null>(null);
  let busy = $state(false);

  onMount(async () => {
    oldFolder = await foldersApi.oldDataFolder().catch(() => null);
    try {
      stats = await profilesApi.stats();
    } catch (e) {
      stats = [];
      error = failure(e).message;
    }
  });

  async function reload() {
    await loadProfiles();
    stats = await profilesApi.stats().catch(() => stats);
  }

  async function guarded(work: () => Promise<void>) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      await work();
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  const pickNewLocation = () =>
    guarded(async () => {
      const folder = await foldersApi.pick(t("profile.pickNewTitle"));
      if (folder) newFolder = folder;
    });

  const openFolder = () =>
    guarded(async () => {
      const folder = await foldersApi.pick(t("profile.pickOpenTitle"));
      if (!folder) return;
      await profilesApi.addFolder(folder);
      await reload();
    });

  const makeDefault = (id: string) =>
    guarded(async () => {
      await profilesApi.setDefault(id);
      await reload();
    });

  const remove = (id: string) =>
    guarded(async () => {
      await profilesApi.forget(id);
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
    newFolder = null;
  }

  async function rename(id: string, name: string) {
    await renameProfile(id, name);
    close();
  }

  async function create(name: string) {
    await createProfile(name, newFolder);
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

  <ul class="my-4 grid list-none grid-cols-[repeat(auto-fit,minmax(min(18rem,100%),1fr))] gap-4 p-0">
    {#each profiles.list?.profiles ?? [] as profile (profile.id)}
      {@const open = profile.id === profiles.list?.active}
      {@const isDefault = profile.id === profiles.list?.default}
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
        {:else if available && !error}
          <p class="m-0 text-bad text-[.8rem]">{t("profile.unreadable")}</p>
        {/if}

        <div class="flex flex-col gap-0.5">
          <span class="text-xs text-muted">{t("profile.folder")}</span>
          <code class="text-[.8rem] [overflow-wrap:anywhere]">{profile.location}</code>
          {#if !available}<p class="m-0 text-bad text-[.8rem]" role="alert">{t("profile.unavailable")}</p>{/if}
        </div>

        <div class="mt-auto flex flex-wrap items-center justify-between gap-2">
          {#if isDefault}
            <span class="inline-flex items-center gap-1.5 text-[.85rem] text-muted"><Star size={14} /> {t("profile.opensAtStart")}</span>
          {:else}
            <button class="btn" disabled={busy} aria-label={t("profile.setDefaultFor", { name: profile.name })} onclick={() => makeDefault(profile.id)}>
              <Star size={15} /> {t("profile.setDefault")}
            </button>
          {/if}
          {#if open}
            <span class="inline-flex items-center gap-1.5 font-semibold text-accent"><Check size={16} /> {t("profile.openNow")}</span>
          {:else if available}
            <button class="btn" disabled={busy} aria-label={t("profile.switchTo", { name: profile.name })} onclick={() => switchProfile(profile.id)}>
              <ArrowRightLeft size={15} /> {t("profile.switch")}
            </button>
          {/if}
        </div>
        {#if !open}
          <button class="btn self-start text-[.8rem]" disabled={busy} title={t("profile.removeHint")} aria-label={t("profile.removeFor", { name: profile.name })} onclick={() => remove(profile.id)}>
            {t("profile.remove")}
          </button>
        {/if}
      </li>
    {/each}

    <li class="flex flex-col *:flex-1">
      {#if editing === "new"}
        <div class="panel m-0 flex flex-col gap-3">
          <NameInput label={t("profile.newName")} save={create} cancel={close} />
          <div class="flex flex-col gap-1">
            <span class="text-xs text-muted">{t("profile.newLocation")}</span>
            <code class="text-[.8rem] [overflow-wrap:anywhere]">{newFolder ?? t("profile.defaultPlace")}</code>
            <div class="flex flex-wrap gap-2">
              <button class="btn" disabled={busy} onclick={pickNewLocation}>{t("profile.chooseWhere")}</button>
              {#if newFolder}<button class="btn" disabled={busy} onclick={() => (newFolder = null)}>{t("profile.useDefaultPlace")}</button>{/if}
            </div>
            {#if newFolder}<p class="m-0 text-muted text-[.8rem]">{t("profile.syncWarning")}</p>{/if}
          </div>
          <p class="m-0 text-muted text-[.8rem]">{t("profile.startsEmpty")}</p>
        </div>
      {:else}
        <button
          class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
          {@attach focusIf("new")} onclick={() => (editing = "new")}><UserPlus size={22} /> {t("profile.new")}</button>
      {/if}
    </li>

    <li class="flex flex-col *:flex-1">
      <button
        class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
        disabled={busy} onclick={openFolder}><FolderOpen size={22} /> {t("profile.openFolder")}</button>
    </li>
  </ul>
</div>
