<script lang="ts">
  import { onMount, tick } from "svelte";
  import { failure, profilesApi } from "../api";
  import { t } from "../i18n.svelte";

  /** Asks before a folder that already holds a profile is listed: code in it is trusted. */
  let { folder, close, added }: { folder: string; close: () => void; added: () => void } = $props();

  let error = $state("");
  let busy = $state(false);
  let dialog: HTMLDialogElement;
  let cancel: HTMLButtonElement;

  onMount(() => {
    dialog.showModal();
    cancel.focus();
  });

  async function add() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      await profilesApi.addFolder(folder);
      added();
      dialog.close();
    } catch (e) {
      error = failure(e).message;
      busy = false;
      // The pressed button was disabled, which drops the focus.
      await tick();
      cancel.focus();
    }
  }
</script>

<dialog
  class="w-[min(28rem,90vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={close}
  oncancel={(e) => busy && e.preventDefault()}
  aria-labelledby="add-folder-title"
  aria-describedby="add-folder-warning"
>
  <h3 class="mt-0" id="add-folder-title">{t("profile.confirmFolderTitle")}</h3>
  <code class="text-[.8rem] [overflow-wrap:anywhere]">{folder}</code>
  <p class="rounded-lg border border-line p-2 text-[.85rem]" id="add-folder-warning" role="note">
    {t("profile.codeWarning")}
  </p>
  {#if error}<p class="text-bad [overflow-wrap:anywhere]" role="alert">{error}</p>{/if}
  <div class="actions">
    <button class="btn" type="button" bind:this={cancel} disabled={busy} onclick={() => dialog.close()}>
      {t("common.cancel")}
    </button>
    <button class="btn-primary" type="button" disabled={busy} onclick={add}>{t("profile.addFolder")}</button>
  </div>
</dialog>
