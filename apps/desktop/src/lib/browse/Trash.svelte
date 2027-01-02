<script lang="ts">
  import Folder from "@lucide/svelte/icons/folder";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import { onMount, tick } from "svelte";
  import { failure, type Destination, type Topic, type TrashEntry } from "../api";
  import { useApi } from "../context";
  import { dropItemDrafts } from "../drafts.svelte";
  import { formatDate, t } from "../i18n.svelte";
  import { ITEM_ICONS } from "./itemIcons";
  import { shownText } from "../ui/shownText";
  import TopicPicker from "../topics/TopicPicker.svelte";
  import { paths } from "../topics/tree";

  const api = useApi();
  let { profile, topics, changed }: { profile: string; topics: Topic[]; changed: () => unknown } = $props();

  let entries = $state<TrashEntry[] | null>(null);
  let error = $state("");
  let notice = $state("");
  let busy = $state(false);
  /** The entry waiting for a place, and the topic chosen for it. */
  let placing = $state<number | null>(null);
  let place = $state("");
  /** What the question on screen would delete, and whether it is everything. */
  let asking = $state<{ entries: TrashEntry[]; all: boolean } | null>(null);
  let heading: HTMLHeadingElement;

  const TITLE = 200;
  const name = (entry: TrashEntry) => shownText(entry.title, TITLE);
  const KINDS = {
    topic: "trash.topic",
    note: "browse.note",
    card: "browse.card",
    multiple_choice: "browse.question",
    code: "browse.code",
    drawing: "browse.drawing",
    challenge: "trash.challenge",
  } as const;
  const where = (entry: TrashEntry) => entry.path.map((part) => shownText(part)).join(" › ");
  let choices = $derived(paths(topics));

  const load = () =>
    api.listTrash().then(
      (v) => (entries = v),
      (e) => (error = failure(e).message),
    );
  onMount(load);

  /** Puts the focus on the row now where one was, or on the heading. */
  async function focusRow(at: number) {
    await tick();
    const buttons = document.querySelectorAll<HTMLElement>("[data-restore]");
    (buttons[Math.min(at, buttons.length - 1)] ?? heading).focus();
  }

  async function restore(entry: TrashEntry, destination: Destination) {
    if (busy) return;
    busy = true;
    error = "";
    notice = "";
    const at = entries?.findIndex((e) => e.id === entry.id) ?? 0;
    try {
      const restored = await api.restoreEntry(entry.id, destination);
      if (restored.outcome === "needs_destination") {
        placing = entry.id;
        place = "";
      } else {
        const said = [t("trash.restored", { name: name(entry) })];
        if (restored.outcome === "topic" && restored.renamed !== null)
          said.push(t("trash.renamedTopic", { name: shownText(restored.renamed) }));
        if (restored.outcome === "item" && restored.renamed_key !== null) {
          said.push(t("trash.renamedKey", { key: shownText(restored.renamed_key) }));
          if (restored.challenge_reset) said.push(t("trash.challengeReset"));
        }
        notice = said.join(" ");
        placing = null;
        await load();
        await changed();
        await focusRow(at);
      }
    } catch (e) {
      error = failure(e).message;
      // The list may be out of date: show what is there now.
      await load();
    }
    busy = false;
  }

  function restoreHere(entry: TrashEntry) {
    if (place) void restore(entry, { topic: Number(place) });
    else if (entry.kind === "topic") void restore(entry, "top");
  }

  async function purge() {
    const asked = asking;
    if (!asked || busy) return;
    busy = true;
    error = "";
    notice = "";
    asking = null;
    try {
      // Only what the question counted: something deleted since stays.
      const items = await api.purgeEntries(asked.entries.map((e) => e.id));
      dropItemDrafts(profile, items);
      notice = t("trash.purged");
      placing = null;
    } catch (e) {
      error = failure(e).message;
    }
    await load();
    await changed();
    await focusRow(0);
    busy = false;
  }

  /** What the question says goes: topics are only named when there are some. */
  function consequences(list: TrashEntry[]) {
    const items = t("count.items", { count: list.reduce((sum, e) => sum + (e.kind === "topic" ? e.items : 1), 0) });
    const topics = list.reduce((sum, e) => sum + (e.kind === "topic" ? 1 + e.subtopics : 0), 0);
    return topics
      ? t("trash.confirmNote", { items, topics: t("count.topics", { count: topics }) })
      : t("trash.confirmItems", { items });
  }

  // Removed rather than closed, so the focus is given back by hand, to what opened it.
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

<header class="flex flex-wrap items-center justify-between gap-3">
  <h2 bind:this={heading} tabindex="-1">{t("trash.title")}</h2>
  {#if entries?.length}
    <button class="btn" disabled={busy} onclick={() => (asking = { entries: entries ?? [], all: true })}>
      <Trash2 size={15} aria-hidden="true" />
      {t("trash.emptyAll")}
    </button>
  {/if}
</header>
<p class="text-muted">{t("trash.about")}</p>
{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
<p class="text-good" role="status">{notice}</p>
{#if entries && !entries.length}
  <p>{t("trash.empty")}</p>
{/if}
<ul class="m-0 list-none p-0" aria-label={t("trash.list")}>
  {#each entries ?? [] as entry (entry.id)}
    {@const Icon = entry.kind === "topic" ? Folder : ITEM_ICONS[entry.kind]}
    <li class="panel flex flex-wrap items-center gap-3">
      <span class="inline-flex shrink-0 rounded-md border border-line bg-bg p-1 text-accent" aria-hidden="true">
        <Icon size={15} />
      </span>
      <div class="min-w-0 flex-[1_1_12rem]">
        <p class="m-0 truncate font-semibold" title={name(entry)}><bdi>{name(entry)}</bdi></p>
        <p class="m-0 text-[.85rem] text-muted [overflow-wrap:anywhere]">
          {t(KINDS[entry.kind])}
          {#if entry.path.length}· <bdi>{where(entry)}</bdi>{/if}
          {#if entry.kind === "topic"}· {t("count.items", { count: entry.items })} · {t("count.subtopics", {
              count: entry.subtopics,
            })}{/if}
          · {t("trash.deletedOn", { date: formatDate(entry.at * 1000) })}
        </p>
      </div>
      <div class="flex flex-wrap gap-2">
        <button
          class="btn"
          data-restore
          disabled={busy}
          aria-label={t("trash.restoreNamed", { name: name(entry) })}
          onclick={() => restore(entry, "original")}
        >
          <RotateCcw size={15} aria-hidden="true" />
          {t("trash.restore")}
        </button>
        <button
          class="btn"
          disabled={busy}
          aria-label={t("trash.purgeNamed", { name: name(entry) })}
          onclick={() => (asking = { entries: [entry], all: false })}
        >
          <Trash2 size={15} aria-hidden="true" />
          {t("trash.purge")}
        </button>
      </div>
      {#if placing === entry.id}
        <div class="w-full">
          <p role="alert">{t("trash.choosePlace", { name: name(entry) })}</p>
          <TopicPicker
            topics={choices}
            bind:value={place}
            label={t("trash.place")}
            none={entry.kind === "topic" ? t("dialog.topLevel") : t("dialog.choose")}
          />
          <div class="actions">
            <button class="btn" onclick={() => (placing = null)}>{t("common.cancel")}</button>
            <button
              class="btn-primary"
              disabled={busy || (!place && entry.kind !== "topic")}
              onclick={() => restoreHere(entry)}
            >
              {t("trash.restoreHere")}
            </button>
          </div>
        </div>
      {/if}
    </li>
  {/each}
</ul>

{#if asking}
  <!-- A held Enter repeats: it must neither confirm nor reopen. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <dialog
    use:modal
    class="w-[min(26rem,90vw)] rounded-xl border border-bad bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
    role="alertdialog"
    aria-labelledby="purge-title"
    aria-describedby="purge-note"
    onkeydown={(event) => event.key === "Enter" && event.repeat && event.preventDefault()}
    oncancel={(event) => {
      event.preventDefault();
      asking = null;
    }}
  >
    <h3 class="mt-0" id="purge-title">{t(asking.all ? "trash.confirmEmpty" : "trash.confirmPurge")}</h3>
    {#if !asking.all}<p class="[overflow-wrap:anywhere]"><bdi>{name(asking.entries[0])}</bdi></p>{/if}
    <p id="purge-note">{consequences(asking.entries)}</p>
    <div class="actions">
      <button class="btn" type="button" data-keep onclick={() => (asking = null)}>{t("common.cancel")}</button>
      <button class="btn-primary" type="button" data-purge onclick={purge}>
        {t(asking.all ? "trash.emptyAll" : "trash.purge")}
      </button>
    </div>
  </dialog>
{/if}
