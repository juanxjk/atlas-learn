<script lang="ts">
  import { onMount } from "svelte";
  import { failure, foldersApi } from "../api";
  import { t } from "../i18n.svelte";
  import { createProfile, profiles } from "./profiles.svelte";

  let { close, created }: { close: () => void; created: () => void } = $props();

  let name = $state("");
  /** Where the profile will live; `null` is the app's own place. */
  let folder = $state<string | null>(null);
  let error = $state("");
  let busy = $state(false);
  let dialog: HTMLDialogElement;
  let field: HTMLInputElement;

  onMount(() => {
    dialog.showModal();
    field.focus();
  });

  async function pick() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const chosen = await foldersApi.pick(t("profile.pickNewTitle"));
      if (chosen) folder = chosen;
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  async function create(event: Event) {
    event.preventDefault();
    if (busy || !name.trim()) return;
    busy = true;
    error = "";
    try {
      await createProfile(name, folder);
      created();
      dialog.close();
    } catch (e) {
      error = failure(e).message;
      busy = false;
    }
  }
</script>

<dialog
  class="w-[min(28rem,90vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={close}
  oncancel={(e) => busy && e.preventDefault()}
  aria-labelledby="new-profile-title"
>
  <form onsubmit={create}>
    <h3 class="mt-0" id="new-profile-title">{t("profile.new")}</h3>
    <label>
      {t("profile.newName")}
      <input class="field mt-1 block w-full" bind:this={field} bind:value={name} autocomplete="off" />
    </label>

    <div class="mt-3 flex flex-col gap-1">
      <span class="text-xs text-muted">{t("profile.newLocation")}</span>
      <code class="text-[.8rem] [overflow-wrap:anywhere]">{folder ?? profiles.list?.root ?? ""}</code>
      <p class="m-0 text-muted text-[.8rem]">{folder ? t("profile.savedHere") : t("profile.savedInside")}</p>
      <div class="flex flex-wrap gap-2">
        <button class="btn" type="button" disabled={busy} onclick={pick}>{t("profile.chooseWhere")}</button>
        {#if folder}<button class="btn" type="button" disabled={busy} onclick={() => (folder = null)}>
            {t("profile.useDefaultPlace")}
          </button>{/if}
      </div>
      {#if folder}<p class="m-0 text-muted text-[.8rem]">{t("profile.syncWarning")}</p>{/if}
    </div>

    <p class="text-muted text-[.85rem]">{t("profile.startsEmpty")}</p>
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class="btn-primary" disabled={busy || !name.trim()}>{t("profile.create")}</button>
    </div>
  </form>
</dialog>
