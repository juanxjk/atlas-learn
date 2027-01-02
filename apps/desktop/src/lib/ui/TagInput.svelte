<script lang="ts">
  import CornerDownLeft from "@lucide/svelte/icons/corner-down-left";
  import X from "@lucide/svelte/icons/x";
  import { t } from "../i18n.svelte";
  import { withTags } from "./tags";

  // `pending` is what is typed and not yet a tag. An editor binds it, counts it as unsaved and adds it when it saves:
  // a save from the keyboard does not take the focus, so nothing else would.
  let {
    tags = $bindable([]),
    pending = $bindable(""),
    readonly = false,
  }: { tags: string[]; pending?: string; readonly?: boolean } = $props();

  const id = $props.id();
  let input = $state<HTMLInputElement>();
  let adds = $derived(withTags(tags, pending).length > tags.length);

  function add(text: string) {
    if (readonly) return;
    tags = withTags(tags, text);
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
    } else if (event.key === "Backspace" && !event.repeat && !pending && tags.length) {
      // A held key clears what is typed and stops there.
      tags = tags.slice(0, -1);
    }
  }

  // Pressing the bare part of the field goes to its input, without taking the focus from it: that would add what is typed.
  function focusInput(event: MouseEvent) {
    if (event.target !== event.currentTarget) return;
    event.preventDefault();
    input?.focus();
  }
</script>

<div class="my-3">
  <!-- Beside the group, not around it: a label around it would pass a click on to the first remove button. -->
  <label for={id} class="m-0 mb-1 w-fit">{t("tags.label")}</label>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="field relative flex cursor-text flex-wrap items-center gap-1.5 px-1.5 py-[.3rem] has-[input:focus-visible]:outline-2 has-[input:focus-visible]:outline-offset-2 has-[input:focus-visible]:outline-accent"
    role="group"
    aria-label={t("tags.label")}
    onmousedown={focusInput}
  >
    <!-- Unkeyed: a stored item may repeat a tag. -->
    {#each tags as tag}
      <span class="tag-pill min-h-[26px] cursor-default rounded-[13px] py-0 pl-2.5 pr-0 text-[.85rem] text-ink">
        <bdi class="min-w-0 py-0.5">{tag}</bdi>
        <button
          type="button"
          class="icon-btn ml-0.5 size-6 min-h-[24px] min-w-[24px] rounded-full focus-visible:-outline-offset-2 motion-reduce:transition-none"
          aria-label={t("tags.remove", { tag })}
          title={t("tags.remove", { tag })}
          disabled={readonly}
          onclick={() => remove(tag)}
        >
          <X size={13} aria-hidden="true" />
        </button>
      </span>
    {/each}
    <input
      bind:this={input}
      bind:value={pending}
      {id}
      type="text"
      {readonly}
      class={[
        "h-[26px] min-w-[min(12ch,100%)] flex-1 text-ellipsis border-0 bg-transparent py-0 pl-1 outline-none",
        adds ? "pr-6" : "pr-1",
      ]}
      placeholder={tags.length ? t("tags.more") : t("tags.add")}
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
    <!-- The placeholder that says to press Enter is gone once something is typed. Out of the flow, so it wraps nothing. -->
    {#if adds}<CornerDownLeft
        size={15}
        class="pointer-events-none absolute bottom-2.5 right-2.5 text-muted"
        aria-hidden="true"
      />{/if}
  </div>
</div>
