<script lang="ts">
  import { onMount } from "svelte";
  import { type DataFolder, dataFolderApi, failure, type KnownFolder } from "./api";
  import { messageOf } from "./errors";
  import { chooseLocale, i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES, parseLocale } from "./locale";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { leave } from "./unsaved.svelte";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let { manage }: { manage: () => void } = $props();

  let place = $state<DataFolder | null>(null);
  let known = $state<KnownFolder[]>([]);
  /** A folder just picked, and whether it already holds data. */
  let picked = $state<{ folder: string; hasData: boolean } | null>(null);
  /** The choice is saved; it opens after a restart. */
  let saved = $state(false);
  /** Asked to confirm going back to the default folder. */
  let confirmDefault = $state(false);
  let busy = $state(false);
  let folderError = $state("");

  onMount(async () => {
    try {
      place = await dataFolderApi.get();
      known = await dataFolderApi.list();
    } catch (e) {
      folderError = failure(e).message;
    }
  });

  async function run(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    folderError = "";
    try {
      await action();
    } catch (e) {
      folderError = failure(e).message;
    }
    busy = false;
  }

  const choose = () =>
    run(async () => {
      const folder = await dataFolderApi.pick(t("dataFolder.dialogTitle"));
      if (!folder) return;
      picked = { folder, hasData: (await dataFolderApi.check(folder)).has_data };
    });

  const apply = (moveData: boolean) =>
    run(async () => {
      if (!picked) return;
      await dataFolderApi.set(picked.folder, moveData);
      picked = null;
      saved = true;
      known = await dataFolderApi.list();
    });

  const openKnown = (id: string) =>
    run(async () => {
      await dataFolderApi.open(id);
      saved = true;
      known = await dataFolderApi.list();
    });

  const forget = (id: string) =>
    run(async () => {
      await dataFolderApi.forget(id);
      known = await dataFolderApi.list();
    });

  const useDefault = () =>
    run(async () => {
      await dataFolderApi.useDefault();
      confirmDefault = false;
      saved = true;
      known = await dataFolderApi.list();
    });

  /** The warning in the active language: the situation, then the refusal behind it. */
  const warning = $derived(
    place?.warning
      ? t(`dataFolder.warn.${place.warning.reason}` as Key, { reason: messageOf({ message: place.warning.message, code: "rejected" }) })
      : "",
  );

  let theme = $state(currentTheme());
  // "" is the system choice.
  let locale = $state<string>(i18n.choice ?? "");
</script>

<section class="flex max-w-xl flex-col gap-4">
  <h2 class="m-0">{t("settings.title")}</h2>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.appearance")}</h3>
    <label>
      {t("theme.label")}
      <select class="field" bind:value={theme} onchange={() => chooseTheme(parseTheme(theme))}>
        {#each THEMES as option (option.id)}
          <option value={option.id}>{t(`theme.${option.id}` as Key)}</option>
        {/each}
      </select>
    </label>
  </article>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.language")}</h3>
    <label>
      {t("language.label")}
      <select class="field" bind:value={locale} onchange={() => chooseLocale(parseLocale(locale))}>
        <option value="">{t("language.system")}</option>
        {#each LOCALES as option (option.id)}
          <option value={option.id}>{option.name}</option>
        {/each}
      </select>
    </label>
  </article>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("dataFolder.title")}</h3>
    <p class="m-0 text-muted">{t("dataFolder.intro")}</p>
    {#if place}
      <p class="m-0">
        <span class="text-muted">{t("dataFolder.inUse")}</span>
        <code class="[overflow-wrap:anywhere]">{place.folder}</code>
        <span class="text-muted">({place.custom ? t("dataFolder.isCustom") : t("dataFolder.isDefault")})</span>
      </p>
      {#if warning}<p class="m-0 text-bad" role="alert">{warning}</p>{/if}
      {#if place.env}<p class="m-0 text-muted">{t("dataFolder.env", { name: "ATLAS_LEARN_DB" })}</p>{/if}
    {/if}
    {#if folderError}<p class="m-0 text-bad" role="alert">{folderError}</p>{/if}

    {#if known.length > 0 && !place?.env}
      <div class="flex flex-col gap-1">
        <h4 class="m-0 text-xs font-semibold uppercase tracking-wider text-muted">{t("dataFolder.known")}</h4>
        <ul class="m-0 flex list-none flex-col gap-1 p-0">
          {#each known as folder (folder.id)}
            <li class="flex flex-wrap items-center gap-2 rounded-md border border-line px-2 py-1.5">
              <span class="min-w-0 flex-1">
                <strong class="[overflow-wrap:anywhere]">{folder.name}</strong>
                {#if folder.path === place?.folder}<span class="text-xs text-accent">{t("dataFolder.running")}</span>{:else if folder.current}<span class="text-xs text-accent">{t("dataFolder.opensNext")}</span>{/if}
                {#if !folder.available}<span class="text-xs text-bad">{t("dataFolder.missing")}</span>{/if}
                <span class="block text-[.8rem] text-muted [overflow-wrap:anywhere]">{folder.path}</span>
              </span>
              {#if !folder.current && folder.path !== place?.folder}
                {#if folder.available}
                  <button class="btn" disabled={busy} aria-label={t("dataFolder.openTarget", { name: folder.name })} onclick={() => openKnown(folder.id)}>{t("dataFolder.open")}</button>
                {/if}
                <button class="btn" disabled={busy} aria-label={t("dataFolder.forgetTarget", { name: folder.name })} title={t("dataFolder.forgetHint")} onclick={() => forget(folder.id)}>{t("dataFolder.forget")}</button>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if saved}
      <div class="flex flex-col gap-2" role="status">
        <p class="m-0">{t("dataFolder.restartNeeded")}</p>
        <div class="flex gap-2">
          <button class="btn-primary" disabled={busy} onclick={() => leave(() => void run(dataFolderApi.restart))}>{t("dataFolder.restart")}</button>
          <button class="btn" disabled={busy} onclick={() => (saved = false)}>{t("dataFolder.later")}</button>
        </div>
      </div>
    {:else if place?.env}
      <!-- The variable decides, so there is nothing to choose. -->
    {:else if confirmDefault}
      <div class="flex flex-col gap-2">
        <p class="m-0 text-muted">{t("dataFolder.defaultNote")}</p>
        <div class="flex gap-2">
          <button class="btn-primary" disabled={busy} onclick={useDefault}>{t("dataFolder.useDefault")}</button>
          <button class="btn" disabled={busy} onclick={() => (confirmDefault = false)}>{t("common.cancel")}</button>
        </div>
      </div>
    {:else if picked}
      <div class="flex flex-col gap-2">
        <p class="m-0 [overflow-wrap:anywhere]">{t("dataFolder.picked", { folder: picked.folder })}</p>
        <p class="m-0 text-muted">{picked.hasData ? t("dataFolder.hasData") : t("dataFolder.empty")}</p>
        <div class="flex flex-wrap gap-2">
          {#if picked.hasData}
            <button class="btn-primary" disabled={busy} onclick={() => apply(false)}>{t("dataFolder.useIt")}</button>
          {:else}
            <button class="btn-primary" disabled={busy} onclick={() => apply(true)}>{t("dataFolder.move")}</button>
            <button class="btn" disabled={busy} onclick={() => apply(false)}>{t("dataFolder.startEmpty")}</button>
          {/if}
          <button class="btn" disabled={busy} onclick={() => (picked = null)}>{t("common.cancel")}</button>
        </div>
        {#if !picked.hasData}<p class="m-0 text-muted text-[.8rem]">{t("dataFolder.moveHint")} {t("dataFolder.moveLater")}</p>{/if}
      </div>
    {:else}
      <div class="flex flex-wrap gap-2">
        <button class="btn" disabled={busy} onclick={choose}>{t("dataFolder.choose")}</button>
        {#if place?.custom || known.some((k) => k.current)}<button class="btn" disabled={busy} onclick={() => (confirmDefault = true)}>{t("dataFolder.useDefault")}</button>{/if}
      </div>
    {/if}
  </article>

  {#if profiles.list}
    <article class="panel flex flex-col gap-3">
      <h3 class="m-0">{t("profile.title")}</h3>
      <p class="m-0 text-muted">{t("profile.intro")}</p>
      <label>
        {t("profile.current")}
        <select
          class="field"
          value={profiles.list.active}
          onchange={(e) => {
            const select = e.currentTarget;
            switchProfile(select.value);
            // Stays on the open profile unless the switch goes ahead.
            select.value = profiles.list?.active ?? "";
          }}
        >
          {#each profiles.list.profiles as profile (profile.id)}
            <option value={profile.id}>{profile.name}</option>
          {/each}
        </select>
      </label>
      <div><button class="btn" onclick={manage}>{t("profile.manage")}</button></div>
    </article>
  {/if}
</section>
