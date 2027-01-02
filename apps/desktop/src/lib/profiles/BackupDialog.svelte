<script lang="ts">
  import { onMount } from "svelte";
  import type { BackupForm } from "../api";
  import { backUp } from "./backups.svelte";
  import { t } from "../i18n.svelte";

  let { id, name, close }: { id: string; name: string; close: () => void } = $props();

  let form = $state<BackupForm>("zip");
  let dialog: HTMLDialogElement;
  let chosen: HTMLInputElement | undefined = $state();

  onMount(() => {
    dialog.showModal();
    chosen?.focus();
  });

  function make(event: Event) {
    event.preventDefault();
    // The work goes on, and its result shows on the profile's card.
    void backUp(id, form);
    dialog.close();
  }
</script>

<dialog
  class="w-[min(30rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={close}
  aria-labelledby="backup-title"
>
  <h3 class="mt-0 [overflow-wrap:anywhere]" id="backup-title">{t("backup.title", { name })}</h3>
  <form onsubmit={make}>
    <fieldset class="m-0 border-0 p-0">
      <legend class="mb-1 p-0">{t("backup.form")}</legend>
      <label class="flex items-center gap-2">
        <input type="radio" bind:this={chosen} bind:group={form} value="zip" />
        {t("backup.zip")}
      </label>
      <label class="flex items-center gap-2">
        <input type="radio" bind:group={form} value="folder" />
        {t("backup.folder")}
      </label>
    </fieldset>
    <p class="text-muted text-[.85rem]">{t("backup.notEncrypted")}</p>
    <div class="actions">
      <button class="btn" type="button" onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class="btn-primary">{t("backup.choose")}</button>
    </div>
  </form>
</dialog>
