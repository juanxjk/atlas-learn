<script lang="ts">
  import { onMount } from "svelte";
  import { filterCommands, type Command } from "../ui/commandPicker";
  import { t } from "../i18n.svelte";

  let { commands, close }: { commands: Command[]; close: () => void } = $props();

  let dialog: HTMLDialogElement;
  let query = $state("");
  let active = $state(0);
  let list = $derived(filterCommands(commands, query));

  onMount(() => dialog.showModal());

  // The first match is always highlighted again when the query changes.
  $effect(() => {
    query;
    active = 0;
  });
  $effect(() => {
    dialog?.querySelector(`#command-${active}`)?.scrollIntoView({ block: "nearest" });
  });

  function run(command: Command | undefined) {
    if (!command) return;
    close();
    command.run();
  }

  function onkey(event: KeyboardEvent) {
    if (event.isComposing) return;
    const last = list.length - 1;
    if (event.key === "ArrowDown") active = active >= last ? 0 : active + 1;
    else if (event.key === "ArrowUp") active = active <= 0 ? Math.max(last, 0) : active - 1;
    else if (event.key === "Home") active = 0;
    else if (event.key === "End") active = Math.max(last, 0);
    else if (event.key === "Enter") run(list[active]);
    else return;
    event.preventDefault();
  }
</script>

<dialog
  bind:this={dialog}
  class="m-auto mt-[12vh] w-[min(36rem,92vw)] rounded-lg border border-line bg-bg p-0 text-fg shadow-xl"
  aria-label={t("picker.label")}
  onclose={close}
  onclick={(e) => e.target === dialog && dialog.close()}
>
  <input
    class="w-full border-0 border-b border-line bg-transparent px-4 py-3 text-base outline-none"
    type="text"
    role="combobox"
    aria-expanded="true"
    aria-controls="command-list"
    aria-activedescendant={list.length ? `command-${active}` : undefined}
    aria-label={t("picker.label")}
    placeholder={t("picker.placeholder")}
    autocomplete="off"
    spellcheck="false"
    bind:value={query}
    onkeydown={onkey}
  />
  <ul id="command-list" role="listbox" class="m-0 max-h-[50vh] list-none overflow-auto p-1.5">
    {#each list as command, i (command.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="command-{i}"
        role="option"
        aria-selected={i === active}
        class="flex cursor-pointer items-baseline justify-between gap-3 rounded-md px-3 py-2 aria-selected:bg-side aria-selected:text-accent"
        onmousemove={() => (active = i)}
        onclick={() => run(command)}
      >
        <span>{command.label}</span>
        {#if command.hint}<small class="truncate text-muted">{command.hint}</small>{/if}
      </li>
    {:else}
      <li class="px-3 py-2 text-muted" role="status">{t("picker.empty")}</li>
    {/each}
  </ul>
</dialog>
