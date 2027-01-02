<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { failure, type MergeReport, type Topic } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import type { Key } from "../i18n/en";
  import { destinations, flatten } from "./tree";

  const api = useApi();

  let {
    mode,
    topic,
    topics,
    close,
    done,
  }: {
    mode: "move" | "merge" | "delete";
    topic: Topic;
    topics: Topic[];
    close: () => void;
    /** `trashed` is the Trash entry of the topic, when that is how it was deleted. */
    /** `of` says what was done, and `left` that the dialog was dismissed before it ended: another may be open. */
    done: (
      select: number | null,
      notice: string,
      trashed: number | undefined,
      of: { mode: "move" | "merge" | "delete"; topic: Topic; left: boolean },
    ) => void;
  } = $props();

  // The dialog is created for one topic and action, so these are read once.
  // svelte-ignore state_referenced_locally
  const parent = flatten(topics).find((e) => e.id === topic.id)?.parent ?? null;
  // svelte-ignore state_referenced_locally
  const targets = destinations(topics, topic).filter((e) => mode !== "move" || e.id !== parent);
  // svelte-ignore state_referenced_locally
  const items = topic.notes + topic.cards + topic.questions + topic.challenges + topic.code + topic.drawings;
  // A topic whose content is all in the Trash is not empty: it goes there with it.
  // svelte-ignore state_referenced_locally
  const empty = items === 0 && topic.children.length === 0 && topic.trashed === 0;
  /** What deleting does with the content. */
  let how = $state<"trash" | "move">("trash");
  // svelte-ignore state_referenced_locally
  const canGoTop = mode === "move" && parent !== null;
  // Deleting defaults to the parent. 0 stands for the top level.
  // svelte-ignore state_referenced_locally
  let target = $state<number | "">(mode === "delete" ? (parent ?? "") : "");
  let error = $state("");
  let busy = $state(false);
  let dialog: HTMLDialogElement;

  onMount(() => dialog.showModal());
  let left = false;
  onDestroy(() => (left = true));

  const heading = () => t(`dialog.${mode}.heading` as Key, { name: topic.name });
  const verb = () => t(`dialog.${mode}` as Key);
  let targetPath = $derived(targets.find((e) => e.id === target)?.path ?? "");
  let toTrash = $derived(mode === "delete" && !empty && how === "trash");
  let ready = $derived((mode === "delete" && (empty || how === "trash")) || target !== "");

  const summary = (report: MergeReport) =>
    t("dialog.movedItems", { count: report.items_moved }) +
    (report.renamed_keys.length ? ` ${t("dialog.renamedKeys", { keys: report.renamed_keys.join(", ") })}` : "");

  async function confirm(event: Event) {
    event.preventDefault();
    if (busy || !ready) return;
    busy = true;
    // Taken now: the props are gone once the dialog is dismissed.
    const acted = { mode, topic };
    const finish = (select: number | null, notice: string, trashed?: number) =>
      done(select, notice, trashed, { ...acted, left });
    try {
      if (mode === "move") {
        await api.moveTopic(topic.id, target === 0 ? null : Number(target));
        finish(topic.id, t("dialog.movedTopic", { name: topic.name }));
      } else if (mode === "merge") {
        const report = await api.mergeTopic(topic.id, Number(target));
        finish(Number(target), summary(report));
      } else if (toTrash) {
        const entry = await api.trashTopic(topic.id);
        finish(parent, t("dialog.trashed", { name: topic.name }), entry);
      } else {
        const destination = empty ? null : Number(target);
        const report = await api.deleteTopic(topic.id, destination);
        finish(destination ?? parent, empty ? t("dialog.deleted") : `${t("dialog.deleted")} ${summary(report)}`);
      }
    } catch (e) {
      error = failure(e).message;
      busy = false;
    }
  }
</script>

<dialog
  class="w-[min(26rem,90vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={close}
  oncancel={(e) => busy && e.preventDefault()}
  aria-labelledby="topic-dialog-title"
>
  <form onsubmit={confirm}>
    <h3 class="mt-0" id="topic-dialog-title">{heading()}</h3>
    {#if mode === "delete" && empty}
      <p>{t("dialog.empty")}</p>
    {:else}
      {#if mode === "delete"}
        <fieldset class="m-0 border-0 p-0">
          <legend class="sr-only">{t("dialog.delete.how")}</legend>
          <label class="!my-1 flex items-center gap-2">
            <input class="m-0" type="radio" name="how" value="trash" bind:group={how} />
            {t("dialog.delete.toTrash")}
          </label>
          <label class="!my-1 flex items-center gap-2">
            <input class="m-0" type="radio" name="how" value="move" bind:group={how} />
            {t("dialog.delete.move")}
          </label>
        </fieldset>
        <p class="text-muted">
          {t(toTrash ? "dialog.trashNote" : "dialog.deleteNote", {
            items: t("count.items", { count: items }),
            subtopics: t("count.subtopics", { count: topic.children.length }),
          })}
        </p>
      {:else if mode === "merge"}
        <p class="text-muted">{t("dialog.mergeNote", { items: t("count.items", { count: items }) })}</p>
      {/if}
      {#if !toTrash}
        <label>
          {t(`dialog.${mode}.target` as Key)}
          <select class="select-field mt-1 block w-full" bind:value={target}>
            <option value="" disabled>{t("dialog.choose")}</option>
            {#if canGoTop}<option value={0}>{t("dialog.topLevel")}</option>{/if}
            {#each targets as entry (entry.id)}
              <option value={entry.id}>{entry.path}</option>
            {/each}
          </select>
        </label>
        {#if !targets.length && !canGoTop}<p class="text-muted">{t("dialog.noOther")}</p>{/if}
      {/if}
    {/if}
    {#if mode !== "move" && ready && !toTrash}
      <p class="text-bad">
        {targetPath && !(mode === "delete" && empty) ? `${t("dialog.goesTo", { path: targetPath })} ` : ""}{t(
          "dialog.irreversible",
        )}
      </p>
    {/if}
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <button class="btn-primary" disabled={busy || !ready}>{verb()}</button>
    </div>
  </form>
</dialog>
