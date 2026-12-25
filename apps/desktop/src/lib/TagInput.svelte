<script lang="ts">
  import { t } from "./i18n.svelte";

  // `pending` is what is typed and not yet a tag, for an editor that counts it as unsaved.
  let { tags = $bindable([]), pending = $bindable(""), readonly = false }: { tags: string[]; pending?: string; readonly?: boolean } = $props();

  let input = $state<HTMLInputElement>();

  // Adds every non-empty, not yet present name in `text`; commas split a pasted list.
  function add(text: string) {
    if (readonly) return;
    const next = [...tags];
    for (const part of text.split(",")) {
      const name = part.trim();
      if (name && !next.includes(name)) next.push(name);
    }
    tags = next;
    pending = "";
  }

  function remove(tag: string) {
    tags = tags.filter((other) => other !== tag);
    input?.focus();
  }

  function keydown(event: KeyboardEvent) {
    if (event.isComposing || readonly) return;
    if (event.key === "Enter" || event.key === ",") {
      event.preventDefault();
      add(pending);
    } else if (event.key === "Backspace" && !pending && tags.length) {
      tags = tags.slice(0, -1);
    }
  }
</script>

<div class="field flex flex-wrap items-center gap-1" role="group" aria-label={t("tags.label")}>
  <!-- Unkeyed: a stored item may repeat a tag. -->
  {#each tags as tag}
    <span class="inline-flex max-w-full items-center gap-1 rounded-full border border-line bg-bg py-px pl-2 pr-1 text-xs text-muted [overflow-wrap:anywhere]">
      {tag}
      <button
        type="button"
        class="rounded-full px-1 leading-none hover:text-text"
        aria-label={t("tags.remove", { tag })}
        title={t("tags.remove", { tag })}
        disabled={readonly}
        onclick={() => remove(tag)}
      >×</button>
    </span>
  {/each}
  <input
    bind:this={input}
    bind:value={pending}
    type="text"
    {readonly}
    class="min-w-[8ch] flex-1 border-0 bg-transparent p-0 outline-none"
    placeholder={t("tags.add")}
    aria-label={t("tags.label")}
    onkeydown={keydown}
    onblur={() => add(pending)}
    onpaste={(event) => {
      const text = event.clipboardData?.getData("text") ?? "";
      if (text.includes(",")) {
        event.preventDefault();
        add(pending + text);
      }
    }}
  />
</div>
