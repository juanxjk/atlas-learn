<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { tick } from "svelte";
  import { t } from "../i18n.svelte";
  import { searchable } from "./newTopic";
  import type { TopicPath } from "./tree";

  let {
    topics,
    value = $bindable(""),
    label,
    none,
    allowNew = false,
  }: {
    topics: TopicPath[];
    /** A topic id, "new", or "" for none. */
    value?: string;
    label: string;
    /** What the empty choice is called. */
    none: string;
    allowNew?: boolean;
  } = $props();

  const id = $props.id();
  let open = $state(false);
  let query = $state("");
  let active = $state(0);
  let wrapper: HTMLDivElement;
  let button: HTMLButtonElement;

  const path = (names: string[]) => names.join(" › ");
  let shown = $derived(
    value === "new" ? t("import.topic.new") : (topics.find((one) => String(one.id) === value)?.names ?? null),
  );

  let options = $derived.by(() => {
    const wanted = searchable(query.trim());
    return [
      ...(wanted ? [] : [{ value: "", text: none }]),
      ...topics
        .map((one) => ({ value: String(one.id), text: path(one.names) }))
        .filter((one) => searchable(one.text).includes(wanted)),
      ...(allowNew ? [{ value: "new", text: t("import.topic.new") }] : []),
    ];
  });
  // The list can shrink under the pointer: typing, or a topic deleted elsewhere.
  let at = $derived(Math.min(active, Math.max(options.length - 1, 0)));

  async function toggle() {
    if (open) return close(true);
    query = "";
    open = true;
    active = Math.max(
      options.findIndex((one) => one.value === value),
      0,
    );
    await tick();
    wrapper.querySelector("input")?.focus();
  }

  function close(focus: boolean) {
    open = false;
    if (focus) button.focus();
  }

  function choose(option: string) {
    value = option;
    close(true);
  }

  async function move(to: number) {
    active = Math.max(0, Math.min(to, options.length - 1));
    await tick();
    wrapper.querySelector(`#${CSS.escape(`${id}-${active}`)}`)?.scrollIntoView?.({ block: "nearest" });
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.stopPropagation();
      close(true);
    } else if (event.key === "ArrowDown") void move(at + 1);
    else if (event.key === "ArrowUp") void move(at - 1);
    else if (event.key === "Home") void move(0);
    else if (event.key === "End") void move(options.length - 1);
    else if (event.key === "Enter") {
      if (options[at]) choose(options[at].value);
    } else return;
    event.preventDefault();
  }

  function focusout(event: FocusEvent) {
    if (!wrapper.contains(event.relatedTarget as Node | null)) open = false;
  }
</script>

<div class="relative flex flex-col gap-1" bind:this={wrapper} onfocusout={focusout}>
  <span id="{id}-label">{label}</span>
  <button
    bind:this={button}
    type="button"
    class="btn justify-between! text-left"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-labelledby="{id}-label {id}-value"
    onmousedown={(event) => event.preventDefault()}
    onclick={toggle}
  >
    <span id="{id}-value" class="min-w-0 truncate">
      {#if Array.isArray(shown)}<bdi>{path(shown)}</bdi>{:else}{shown ?? none}{/if}
    </span>
    <ChevronDown size={16} aria-hidden="true" />
  </button>
  {#if open}
    <!-- Pressing the scrollbar or a gap keeps the focus in the filter, so the list stays open. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="absolute left-0 right-0 top-full z-20 mt-1 rounded-lg border border-line bg-panel p-1 shadow-lg"
      onmousedown={(event) => {
        if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
      }}
    >
      <input
        class="field"
        type="text"
        role="combobox"
        aria-expanded="true"
        aria-controls="{id}-list"
        aria-activedescendant={options.length ? `${id}-${at}` : undefined}
        aria-label={t("import.topic.filter")}
        placeholder={t("import.topic.filter")}
        autocomplete="off"
        spellcheck="false"
        bind:value={query}
        oninput={() => (active = 0)}
        {onkeydown}
      />
      <ul
        id="{id}-list"
        role="listbox"
        aria-labelledby="{id}-label"
        class="m-0 mt-1 max-h-60 list-none overflow-auto p-0"
      >
        {#each options as option, i (option.value)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li
            id="{id}-{i}"
            role="option"
            aria-selected={i === at}
            class="cursor-pointer rounded-md px-2 py-1.5 [overflow-wrap:anywhere] aria-selected:bg-side aria-selected:text-accent"
            onmousemove={() => (active = i)}
            onclick={() => choose(option.value)}
          >
            <bdi>{option.text}</bdi>{#if option.value === value}<span aria-hidden="true"> ✓</span>{/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>
