<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { t } from "./i18n.svelte";

  /**
   * A question with two answers, in a modal dialog. Cancel, Escape and a click outside all mean no: `cancel` runs and
   * nothing else happens. Focus starts on Cancel, stays inside while the dialog is open (the browser's own modal
   * dialog does that) and goes back to what had it before.
   */
  let {
    heading,
    ok,
    confirm,
    cancel,
    children,
  }: { heading: string; ok: string; confirm: () => void; cancel: () => void; children: Snippet } = $props();

  let dialog: HTMLDialogElement;
  let no: HTMLButtonElement;
  const uid = $props.id();
  let settled = false;
  const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  function say(yes: boolean) {
    if (settled) return;
    settled = true;
    if (dialog.open) dialog.close();
    if (yes) confirm();
    else cancel();
  }

  onMount(() => {
    dialog.showModal();
    no.focus();
    return () => {
      settled = true;
      if (dialog.open) dialog.close();
      before?.focus();
    };
  });
</script>

<!-- A click on the dialog itself (not on what is inside) is a click on the backdrop. -->
<dialog
  class="w-[min(30rem,92vw)] rounded-xl border border-line bg-panel p-0 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  aria-labelledby="confirm-{uid}"
  onclose={() => say(false)}
  onclick={(event) => event.target === dialog && say(false)}
>
  <div class="px-6 py-5">
    <h3 class="mt-0" id="confirm-{uid}">{heading}</h3>
    {@render children()}
    <div class="actions">
      <button class="btn" type="button" bind:this={no} onclick={() => say(false)}>{t("common.cancel")}</button>
      <button class="btn-primary" type="button" onclick={() => say(true)}>{ok}</button>
    </div>
  </div>
</dialog>
