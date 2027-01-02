<script lang="ts">
  import { closeAnyway, closing, losses } from "../closeGuard.svelte";
  import { t } from "../i18n.svelte";

  const lost = $derived(closing.asked ? losses() : []);
  /** An exam saves nothing to keep, so it gets its own words when it is all there is to lose. */
  const exam = $derived(lost.length === 1 && lost[0] === "exam");

  // A save that finishes under the question leaves nothing to ask about.
  $effect(() => {
    if (closing.asked && !lost.length) closing.asked = false;
  });

  // A modal dialog, so it is reachable over any other dialog. It is removed rather than closed, so the
  // focus is given back by hand.
  function modal(dialog: HTMLDialogElement) {
    const before = document.activeElement;
    dialog.showModal();
    dialog.querySelector<HTMLElement>("[data-keep]")?.focus();
    return {
      destroy: () => {
        dialog.close?.();
        queueMicrotask(() => before instanceof HTMLElement && before.isConnected && before.focus());
      },
    };
  }
</script>

{#if lost.length}
  <dialog
    use:modal
    class="w-[min(26rem,90vw)] rounded-xl border border-bad bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
    role="alertdialog"
    aria-labelledby="close-title"
    aria-describedby="close-lost"
    oncancel={(event) => {
      event.preventDefault();
      closing.asked = false;
    }}
  >
    <h3 class="mt-0" id="close-title">{t(exam ? "close.examQuestion" : "close.question")}</h3>
    <ul id="close-lost">
      {#each lost as loss (loss)}<li>{t(`close.${loss}`)}</li>{/each}
    </ul>
    {#if closing.error}<p class="text-bad" role="alert">{t("close.failed", { reason: closing.error })}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" data-keep onclick={() => (closing.asked = false)}>
        {t(exam ? "unsaved.stayExam" : "unsaved.keep")}
      </button>
      <button class="btn-primary" type="button" data-close onclick={closeAnyway}>
        {t(exam ? "close.examConfirm" : "close.confirm")}
      </button>
    </div>
  </dialog>
{/if}
