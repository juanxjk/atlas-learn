<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { tick } from "svelte";
  import { EXAMPLES, examplesFor, loadExample, type Example, type ExampleLanguage } from "./examples";
  import { t } from "../i18n.svelte";

  let {
    language,
    starter = "",
    getText,
    replace,
    busy = false,
    locked = false,
    inactive = false,
    compact = true,
  }: {
    /** The language of the open script or file; none for a file the runner cannot run. */
    language: ExampleLanguage | null;
    /** The text a screen starts with. Replacing it, or an empty text, or any shipped example, asks nothing. */
    starter?: string;
    /** The editor's text now, with its own line breaks, and a way to replace all of it in one undoable step. */
    getText: () => string;
    replace: (text: string) => boolean;
    /** A script is running. */
    busy?: boolean;
    /** The file is shown only (mixed line breaks). */
    locked?: boolean;
    /** The editor is out of sight, as for another file's tab. */
    inactive?: boolean;
    compact?: boolean;
  } = $props();

  const names: Record<ExampleLanguage, string> = { lua: "Lua", javascript: "JavaScript" };
  const id = $props.id();

  let open = $state(false);
  /** The example waiting for a yes, with its text already loaded. */
  let asking = $state<{ example: Example; text: string } | null>(null);
  let failed = $state(false);
  let wrapper: HTMLDivElement;
  let button: HTMLButtonElement;
  let ticket = 0;

  let list = $derived(examplesFor(language));
  let reason = $derived(
    !language ? t("examples.noLanguage") : busy ? t("examples.running") : locked ? t("script.mixedBreaks") : "",
  );
  let disabled = $derived(!!reason || inactive);

  const lines = (text: string) => text.replace(/\r\n/g, "\n");

  function close(focus: boolean) {
    ticket++;
    open = false;
    asking = null;
    failed = false;
    if (focus) void tick().then(() => button?.focus());
  }

  // The menu never outlives what it was opened for: another language, a running script, a locked or hidden file.
  $effect(() => {
    void language;
    if (disabled) close(false);
  });
  $effect(() => {
    void language;
    close(false);
  });

  async function toggle() {
    if (open) return close(true);
    open = true;
    failed = false;
    await tick();
    wrapper.querySelector<HTMLElement>("[data-example]")?.focus();
  }

  /** True when the text holds nothing the user wrote: blank, the starting text, or a shipped example. */
  async function untouched(current: string, picked: string): Promise<boolean> {
    const now = lines(current);
    if (now.trim() === "" || now === lines(starter) || now === lines(picked)) return true;
    const all = await Promise.allSettled(EXAMPLES.map(loadExample));
    return all.some((r) => r.status === "fulfilled" && lines(r.value) === now);
  }

  async function pick(example: Example) {
    const mine = ++ticket;
    failed = false;
    let text: string;
    try {
      text = await loadExample(example);
    } catch {
      if (mine === ticket) failed = true;
      return;
    }
    if (mine !== ticket) return;
    if (await untouched(getText(), text)) {
      if (mine === ticket) put(text);
      return;
    }
    if (mine !== ticket) return;
    asking = { example, text };
    await tick();
    wrapper.querySelector<HTMLElement>("[data-cancel]")?.focus();
  }

  function put(text: string) {
    replace(text);
    close(true);
  }

  function onkeydown(event: KeyboardEvent) {
    if (!open) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close(true);
      return;
    }
    const items = [
      ...wrapper.querySelectorAll<HTMLElement>(asking ? "[data-cancel], [data-replace]" : "[data-example]"),
    ];
    const at = items.indexOf(document.activeElement as HTMLElement);
    if (event.key === "Tab" && asking && items.length) {
      // The confirm step keeps Tab inside itself.
      event.preventDefault();
      items[(at + (event.shiftKey ? -1 : 1) + items.length) % items.length]?.focus();
    } else if (!asking && (event.key === "ArrowDown" || event.key === "ArrowUp") && items.length) {
      event.preventDefault();
      items[(at + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
    }
  }
</script>

<div class="relative inline-block" bind:this={wrapper} {onkeydown} role="presentation">
  <button
    bind:this={button}
    class={compact ? "btn-sm" : "btn"}
    aria-haspopup="true"
    aria-expanded={open}
    aria-controls="{id}-menu"
    {disabled}
    title={reason || undefined}
    onclick={toggle}
  >
    {t("examples.button")}
    <ChevronDown size={14} />
  </button>
  {#if open && !disabled}
    <div
      id="{id}-menu"
      class="menu absolute left-0 z-20 mt-1 max-h-80 w-[min(28rem,90vw)] overflow-auto rounded-md border border-line bg-panel p-1 shadow-lg"
      role="group"
      aria-label={t("examples.menu", { language: names[language!] })}
    >
      {#if asking}
        <div class="p-2" role="alert">
          <p class="mt-0 mb-2">{t("examples.confirm", { title: t(asking.example.title) })}</p>
          <div class="flex gap-2">
            <button class="btn" data-cancel onclick={() => close(true)}>{t("common.cancel")}</button>
            <button class="btn-primary" data-replace onclick={() => put(asking!.text)}>{t("examples.replace")}</button>
          </div>
        </div>
      {:else}
        {#if failed}<p class="m-1 text-bad text-[.85rem]" role="alert">{t("examples.failed")}</p>{/if}
        <ul class="m-0 list-none p-0">
          {#each list as example (example.id)}
            <li>
              <button
                class="block w-full cursor-pointer rounded border-0 bg-transparent px-2 py-1.5 text-left text-ink hover:bg-line focus:bg-line"
                data-example={example.id}
                onclick={() => pick(example)}
              >
                <span class="block font-semibold">{t(example.title)}</span>
                <span class="block text-muted text-[.8rem]">{t(example.description)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</div>
