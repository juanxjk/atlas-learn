<script lang="ts">
  import { failure } from "../api";
  import { t } from "../i18n.svelte";

  let { label, save, cancel }: { label: string; save: (name: string) => Promise<void>; cancel: () => void } = $props();

  const errorId = $props.id();
  let name = $state("");
  let error = $state("");
  let busy = $state(false);
  let field: HTMLInputElement;

  async function submit(event: Event) {
    event.preventDefault();
    if (busy || !name.trim()) return;
    busy = true;
    error = "";
    try {
      await save(name);
    } catch (e) {
      const problem = failure(e);
      error = [problem.message, ...problem.details].join(" ");
      // The Create button lost the focus when it was disabled: the name is what needs fixing.
      field.focus();
    }
    busy = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    cancel();
  }

  const focus = (node: HTMLInputElement) => node.focus();
</script>

<!-- Escape is heard on the form, so it also works from its buttons. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="my-1 rounded-lg border border-line bg-panel p-2" onsubmit={submit} {onkeydown}>
  <label class="m-0 text-[.8rem] font-medium">
    {label}
    <input
      class="field mt-1 min-w-0 font-normal aria-invalid:border-bad"
      type="text"
      autocomplete="off"
      aria-invalid={!!error}
      aria-describedby={error ? errorId : undefined}
      bind:this={field}
      bind:value={name}
      readonly={busy}
      use:focus
    />
  </label>
  {#if error}<p id={errorId} class="m-0 mt-1 text-[.8rem] text-bad [overflow-wrap:anywhere]" role="alert">
      {error}
    </p>{/if}
  <div class="mt-2 flex flex-wrap justify-end gap-1.5">
    <button class="btn-sm" type="button" title={t("common.cancelEsc")} onclick={cancel}>{t("common.cancel")}</button>
    <button class="btn-primary px-2.5! py-1! text-[.85rem]" disabled={busy || !name.trim()}>{t("tree.create")}</button>
  </div>
</form>
