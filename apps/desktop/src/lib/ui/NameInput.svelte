<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import X from "@lucide/svelte/icons/x";
  import { failure } from "../api";
  import { t } from "../i18n.svelte";

  let {
    label,
    value = "",
    save,
    cancel,
  }: { label: string; value?: string; save: (name: string) => Promise<void>; cancel: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(value);
  let error = $state("");
  let busy = $state(false);

  async function submit(event: Event) {
    event.preventDefault();
    if (busy || !name.trim()) return;
    busy = true;
    try {
      await save(name);
    } catch (e) {
      const problem = failure(e);
      error = [problem.message, ...problem.details].join(" ");
    }
    busy = false;
  }

  const focus = (node: HTMLInputElement) => {
    node.focus();
    node.select();
  };
</script>

<form class="my-0.5 flex items-center gap-1" onsubmit={submit}>
  <input
    class="min-w-0 flex-1 rounded-md border border-line bg-bg px-2 py-1"
    type="text"
    aria-label={label}
    placeholder={label}
    bind:value={name}
    readonly={busy}
    use:focus
    onkeydown={(e) => e.key === "Escape" && cancel()}
  />
  <button class="icon-btn" aria-label={t("common.save")} title={t("common.saveEnter")} disabled={busy || !name.trim()}>
    <Check size={16} />
  </button>
  <button class="icon-btn" type="button" aria-label={t("common.cancel")} title={t("common.cancelEsc")} onclick={cancel}>
    <X size={16} />
  </button>
</form>
{#if error}<p class="my-1 text-[.8rem] text-bad" role="alert">{error}</p>{/if}
