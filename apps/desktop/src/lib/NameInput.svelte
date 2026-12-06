<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import X from "@lucide/svelte/icons/x";
  import { failure } from "./api";

  let {
    label,
    value = "",
    save,
    cancel,
  }: { label: string; value?: string; save: (name: string) => Promise<void>; cancel: () => void } =
    $props();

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

<form class="name-input" onsubmit={submit}>
  <input
    type="text"
    aria-label={label}
    placeholder={label}
    bind:value={name}
    use:focus
    onkeydown={(e) => e.key === "Escape" && cancel()}
  />
  <button class="icon" aria-label="Save" title="Save (Enter)" disabled={busy || !name.trim()}><Check size={16} /></button>
  <button class="icon" type="button" aria-label="Cancel" title="Cancel (Esc)" onclick={cancel}><X size={16} /></button>
</form>
{#if error}<p class="bad small" role="alert">{error}</p>{/if}
