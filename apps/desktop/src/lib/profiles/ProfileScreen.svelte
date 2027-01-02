<script lang="ts">
  import Archive from "@lucide/svelte/icons/archive";
  import ArchiveRestore from "@lucide/svelte/icons/archive-restore";
  import ArrowRightLeft from "@lucide/svelte/icons/arrow-right-left";
  import Check from "@lucide/svelte/icons/check";
  import CloudDownload from "@lucide/svelte/icons/cloud-download";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Share2 from "@lucide/svelte/icons/share-2";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Star from "@lucide/svelte/icons/star";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import UserRound from "@lucide/svelte/icons/user-round";
  import { onMount, tick } from "svelte";
  import AddFolderDialog from "./AddFolderDialog.svelte";
  import { apiFor, failure, foldersApi, profilesApi, type ProfileStats } from "../api";
  import BackupDialog from "./BackupDialog.svelte";
  import { backups, cancelBackUp } from "./backups.svelte";
  import RestoreDialog from "./RestoreDialog.svelte";
  import { t } from "../i18n.svelte";
  import NameInput from "../ui/NameInput.svelte";
  import GithubImportDialog from "./GithubImportDialog.svelte";
  import NewProfileDialog from "./NewProfileDialog.svelte";
  import { counts, lastStudied } from "./profile-figures";
  import { loadProfiles, profiles, renameProfile, switchProfile } from "./profiles.svelte";

  let stats = $state<ProfileStats[] | null>(null);
  let error = $state("");
  /** The id being renamed. */
  let editing = $state<string | null>(null);
  /** The profile being asked about before it is taken off the list. */
  let removing = $state<string | null>(null);
  /** The dialog for a new profile is open. */
  let creating = $state(false);
  /** The dialog that imports a study from GitHub is open. */
  let fromGithub = $state(false);
  /** The profile whose backup is being asked about. */
  let backingUp = $state<{ id: string; name: string } | null>(null);
  /** The dialog that restores a backup is open. */
  let restoring = $state(false);
  /** The folder being asked about before it is added as a profile. */
  let adding = $state<string | null>(null);
  /** The button that asked for the folder, focused again when its dialog closes. */
  let opener: HTMLButtonElement | undefined;
  /** The button to focus again when its name input closes. */
  let refocus = "";
  let busy = $state(false);
  /** What saving the open profile as a study folder said, or null before it was asked. */
  let shared = $state<string | null>(null);
  /** The folder is being saved. */
  let sharing = $state(false);

  onMount(async () => {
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

  /** Saves the open profile's own content as a repository folder, in a folder the user picks. */
  async function share() {
    const open = profiles.list?.active;
    if (!open) return;
    await guarded(async () => {
      shared = null;
      sharing = true;
      const done = await apiFor(open)
        .exportStudy(t("export.pickTitle"))
        .finally(() => (sharing = false));
      if (done) shared = t("export.done", { items: done.items, files: done.files, folder: done.folder });
    });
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

  /** Only picks: the folder is added from the dialog, after its warning. */
  const openFolder = () =>
    guarded(async () => {
      adding = await foldersApi.pick(t("profile.pickOpenTitle"));
    });

  async function closeFolder() {
    adding = null;
    await tick();
    opener?.focus();
  }

  const makeDefault = (id: string) =>
    guarded(async () => {
      await profilesApi.setDefault(id);
      await reload();
    });

  const remove = (id: string) =>
    guarded(async () => {
      await profilesApi.forget(id);
      removing = null;
      await reload();
    });

  const focusIf = (id: string) => (node: HTMLButtonElement) => {
    if (refocus !== id) return;
    refocus = "";
    node.focus();
  };

  /** Counts the name boxes opened and closed, so a slow rename does not close one opened after it. */
  let boxes = 0;
  function close() {
    boxes += 1;
    refocus = editing ?? "";
    editing = null;
  }

  async function rename(id: string, name: string) {
    const before = boxes;
    await renameProfile(id, name);
    if (boxes === before) close();
  }
</script>

<div class="profiles-page">
  <header class="flex flex-wrap items-center justify-between gap-4"><h2>{t("profile.title")}</h2></header>
  <p class="-mt-2 text-muted">
    {t("profile.intro")}
  </p>
  {#if error}<p class="text-bad" role="alert">{error}</p>{/if}

  <ul class="my-4 grid list-none grid-cols-[repeat(auto-fit,minmax(min(18rem,100%),1fr))] gap-4 p-0">
    {#each profiles.list?.profiles ?? [] as profile (profile.id)}
      {@const open = profile.id === profiles.list?.active}
      {@const isDefault = profile.id === profiles.list?.default}
      {@const figures = stats?.find((s) => s.id === profile.id)?.figures}
      {@const newer = stats?.find((s) => s.id === profile.id)?.newer}
      {@const development = stats?.find((s) => s.id === profile.id)?.development}
      {@const available = stats?.find((s) => s.id === profile.id)?.available ?? true}
      <li class={["panel m-0 flex flex-col gap-3", open && "border-accent"]}>
        {#if editing === profile.id}
          <NameInput
            label={t("profile.name")}
            value={profile.name}
            save={(name) => rename(profile.id, name)}
            cancel={close}
          />
        {:else}
          <div class="flex items-center gap-2">
            <UserRound size={20} class="flex-none text-muted" />
            <h3 class="m-0 min-w-0 text-[1.1rem] [overflow-wrap:anywhere]">{profile.name}</h3>
            <button
              class="tool-btn"
              aria-label={t("common.renameTarget", { name: profile.name })}
              title={t("common.rename")}
              {@attach focusIf(profile.id)}
              onclick={() => ((boxes += 1), (editing = profile.id))}
            >
              <Pencil size={15} />
            </button>
            <!-- Which profile opens at start: a filled star for it, a button on the others. -->
            {#if isDefault}
              <span
                class="ml-auto inline-flex flex-none text-accent"
                role="img"
                title={t("profile.opensAtStart")}
                aria-label={t("profile.opensAtStart")}
              >
                <Star size={18} fill="currentColor" />
              </span>
            {:else}
              <button
                class="tool-btn ml-auto"
                disabled={busy}
                title={t("profile.setDefault")}
                aria-label={t("profile.setDefaultFor", { name: profile.name })}
                onclick={() => makeDefault(profile.id)}
              >
                <Star size={18} />
              </button>
            {/if}
          </div>
        {/if}

        {#if newer}
          <p class="m-0 text-bad text-[.8rem]">{t("rejected.profileNewer")}</p>
        {:else if development}
          <p class="m-0 text-bad text-[.8rem]">{t("rejected.profileDevelopment")}</p>
        {:else if figures}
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

        <div class="mt-auto flex min-h-[2.2rem] items-center justify-end">
          {#if open}
            <span class="inline-flex items-center gap-1.5 font-semibold text-accent">
              <Check size={16} />
              {t("profile.openNow")}
            </span>
          {:else if available}
            <button
              class="btn"
              disabled={busy}
              aria-label={t("profile.switchTo", { name: profile.name })}
              onclick={() => switchProfile(profile.id)}
            >
              <ArrowRightLeft size={15} />
              {t("profile.switch")}
            </button>
          {/if}
        </div>
        <!-- A backup that is running or just ended stays, also if its drive has gone. -->
        {#if available || backups.of[profile.id]}
          {@const backup = backups.of[profile.id]}
          <div class="flex flex-wrap gap-2">
            <button
              class="btn text-[.8rem]"
              disabled={backup?.busy}
              aria-label={t("backup.title", { name: profile.name })}
              onclick={() => (backingUp = { id: profile.id, name: profile.name })}
            >
              <Archive size={15} />
              {backup?.busy ? t("backup.working") : t("backup.button")}
            </button>
            {#if backup?.busy}
              <button
                class="btn text-[.8rem]"
                disabled={backup.stopping}
                aria-label={t("backup.cancelFor", { name: profile.name })}
                onclick={() => cancelBackUp(profile.id)}
              >
                {backup.stopping ? t("backup.cancelling") : t("common.cancel")}
              </button>
            {/if}
          </div>
          <!-- There before its text, so a screen reader announces it. -->
          <p class="m-0 text-[.8rem] [overflow-wrap:anywhere]" role="status">
            {backup?.path ? t("backup.done", { path: backup.path }) : backup?.cancelled ? t("backup.cancelled") : ""}
          </p>
          {#if backup?.error}<p class="m-0 text-bad text-[.8rem] [overflow-wrap:anywhere]" role="alert">
              {backup.error}
            </p>{/if}
        {/if}
        {#if open}
          <button
            class="btn self-start text-[.8rem]"
            disabled={busy || !available}
            title={t("export.hint")}
            onclick={share}
          >
            <Share2 size={15} />
            {sharing ? t("export.working") : t("profile.exportStudy")}
          </button>
          {#if shared}<p class="m-0 text-[.8rem] [overflow-wrap:anywhere]" role="status">{shared}</p>{/if}
        {:else}
          {#if removing === profile.id}
            <div class="flex flex-col gap-2" role="group" aria-label={t("profile.removeFor", { name: profile.name })}>
              <p class="m-0 text-[.85rem] [overflow-wrap:anywhere]">
                {t("profile.removeConfirm", { name: profile.name, folder: profile.location })}
              </p>
              <div class="flex flex-wrap gap-2">
                <button class="btn-primary" disabled={busy} onclick={() => remove(profile.id)}>
                  {t("profile.remove")}
                </button>
                <button class="btn" disabled={busy} onclick={() => (removing = null)}>{t("common.cancel")}</button>
              </div>
            </div>
          {:else}
            <button
              class="btn self-start text-[.8rem]"
              disabled={busy}
              title={t("profile.removeHint")}
              aria-label={t("profile.removeFor", { name: profile.name })}
              onclick={() => (removing = profile.id)}
            >
              {t("profile.remove")}
            </button>
          {/if}
        {/if}
      </li>
    {/each}

    <li class="flex flex-col *:flex-1">
      <button
        class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
        disabled={busy}
        onclick={() => (creating = true)}
      >
        <UserPlus size={22} />
        {t("profile.new")}
      </button>
    </li>

    <li class="flex flex-col *:flex-1">
      <button
        class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
        disabled={busy}
        bind:this={opener}
        onclick={openFolder}
      >
        <FolderOpen size={22} />
        {t("profile.openFolder")}
      </button>
    </li>

    <li class="flex flex-col *:flex-1">
      <button
        class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
        disabled={busy}
        onclick={() => (fromGithub = true)}
      >
        <CloudDownload size={22} />
        {t("profile.importGithub")}
      </button>
    </li>

    <li class="flex flex-col *:flex-1">
      <button
        class="flex min-h-28 cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-line bg-transparent text-muted transition-colors hover:border-accent hover:text-accent"
        disabled={busy}
        onclick={() => (restoring = true)}
      >
        <ArchiveRestore size={22} />
        {t("restore.open")}
      </button>
    </li>
  </ul>
</div>

{#if creating}
  <NewProfileDialog close={() => (creating = false)} created={reload} />
{/if}

{#if backingUp}
  <BackupDialog {...backingUp} close={() => (backingUp = null)} />
{/if}

{#if adding}
  <AddFolderDialog folder={adding} close={closeFolder} added={reload} />
{/if}

{#if restoring}
  <RestoreDialog close={() => (restoring = false)} restored={reload} />
{/if}

{#if fromGithub}
  <GithubImportDialog close={() => (fromGithub = false)} imported={reload} />
{/if}
