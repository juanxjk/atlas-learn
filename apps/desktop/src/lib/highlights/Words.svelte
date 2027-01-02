<script lang="ts">
  import FormulaText from "./FormulaText.svelte";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import Layers from "@lucide/svelte/icons/layers";
  import { onMount, untrack } from "svelte";
  import { failure, type HighlightStatus, type HighlightWord, type WordsCursor } from "../api";
  import { useApi } from "../context";
  import { escapeMarkdown, sourceFront } from "../markdown/escapeMarkdown";
  import { t } from "../i18n.svelte";
  import { outside } from "../outside.svelte";

  // Every highlight of every note, in one list: one row per highlight, so a word highlighted in several places is listed
  // (and counted) once for each, with its own note and status. The core reads only the notes that hold highlights, a page
  // at a time; the list is read when the screen opens and filtered here, so typing in
  // the filter never asks the core again.
  let {
    topicPath,
    openTopic,
    openNote,
  }: {
    topicPath: (id: number) => string;
    openTopic: (id: number) => void;
    openNote: (topicId: number, itemId: number) => void;
  } = $props();
  const api = useApi();

  let words = $state<HighlightWord[]>([]);
  let next = $state<WordsCursor | null>(null);
  let loaded = $state(false);
  let busy = $state(false);
  let error = $state("");
  let filter = $state("");
  let status = $state<"all" | HighlightStatus>("all");

  const wordKey = (w: HighlightWord) => `${w.item_id}:${w.index}`;

  // Another program (an AI agent) wrote to the profile: the list is read again from the start, so a card is never made
  // from a word or note that has changed since it was loaded. A write that lands while a page is being read waits for it.
  let again = false;
  async function reload() {
    if (busy) {
      again = true;
      return;
    }
    loaded = false;
    next = null;
    await more();
  }
  let seenOutside = outside.count;
  $effect(() => {
    const now = outside.count;
    if (now === seenOutside) return;
    seenOutside = now;
    untrack(() => void reload());
  });

  async function more() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const page = await api.highlightWords(null, loaded ? next : null);
      // A note edited between two pages can give a word again: each word is listed once, so the list keys stay unique.
      const seen = new Set<string>();
      words = (loaded ? [...words, ...page.words] : page.words).filter((w) => {
        const key = wordKey(w);
        if (seen.has(key)) return false;
        seen.add(key);
        return true;
      });
      next = page.next;
      loaded = true;
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
    if (again) {
      again = false;
      void reload();
    }
  }
  onMount(() => {
    void more();
  });

  // A tab or a text filter narrows the list, so the pages still to come are read too: it searches every highlight, not only
  // the ones loaded so far. (At most 40 pages, 20,000 highlights, so a huge library cannot read on forever.)
  let pages = 0;
  $effect(() => {
    const narrowed = status !== "all" || filter.trim() !== "";
    if (narrowed && loaded && next && !busy && pages < 40) {
      pages += 1;
      untrack(() => void more());
    }
  });

  const shown = $derived.by(() => {
    const wanted = filter.trim().toLowerCase();
    return words.filter(
      (w) =>
        (status === "all" || w.status === status) &&
        (!wanted ||
          w.text.toLowerCase().includes(wanted) ||
          w.note.toLowerCase().includes(wanted) ||
          w.title.toLowerCase().includes(wanted)),
    );
  });
  // The cards of the To learn tab: one per shown word that has a note and no card yet, made note by note (500 at most per
  // call). The word is on the front and its note on the back; the sentence is in the note's text, which this screen does
  // not read, so the note's own cards dialog is the way to get it on the front.
  let making = $state(false);
  // A long text arrives cut short, so its card would have a cut-off front: it is made from the note.
  const makeable = $derived(shown.filter((w) => !w.card && w.note.trim() !== "" && !w.cut));
  async function makeCards() {
    if (making || makeable.length === 0) return;
    making = true;
    error = "";
    const byNote = new Map<number, HighlightWord[]>();
    for (const w of makeable) byNote.set(w.item_id, [...(byNote.get(w.item_id) ?? []), w]);
    try {
      for (const [itemId, group] of byNote) {
        for (let at = 0; at < group.length; at += 500) {
          const part = group.slice(at, at + 500);
          await api.createHighlightCards(
            itemId,
            part.map((w) => ({ id: w.id, front: sourceFront(w.source, ""), back: escapeMarkdown(w.note) })),
          );
          const done = new Set(part.map(wordKey));
          words = words.map((w) => (done.has(wordKey(w)) ? { ...w, card: true } : w));
        }
      }
    } catch (e) {
      error = failure(e).message;
    }
    making = false;
  }

  // The status tabs, each with how many of the loaded words it holds (the text filter applies within a tab).
  const TABS: ("all" | HighlightStatus)[] = ["all", "study", "known", ""];
  const tabName = (tab: "all" | HighlightStatus) =>
    tab === "all"
      ? t("words.tabAll")
      : tab === "study"
        ? t("phrases.statusStudy")
        : tab === "known"
          ? t("phrases.knownBtn")
          : t("words.noStatus");
  const tabCount = $derived(
    words.reduce((n, w) => ({ ...n, [w.status]: n[w.status] + 1 }), {
      all: words.length,
      study: 0,
      known: 0,
      "": 0,
    } as Record<"all" | HighlightStatus, number>),
  );
  /** Arrows, Home and End move between the tabs, and the focus follows the one chosen. */
  function tabKey(event: KeyboardEvent) {
    const at = TABS.indexOf(status);
    const next =
      event.key === "ArrowRight"
        ? (at + 1) % TABS.length
        : event.key === "ArrowLeft"
          ? (at + TABS.length - 1) % TABS.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? TABS.length - 1
              : -1;
    if (next < 0) return;
    event.preventDefault();
    status = TABS[next];
    (event.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-tab="${next}"]`)?.focus();
  }
  const statusName = (s: HighlightStatus) =>
    s === "study" ? t("phrases.statusStudy") : s === "known" ? t("phrases.knownBtn") : t("phrases.statusNone");
</script>

<h2>{t("words.title")}</h2>
<p class="text-muted">{t("words.intro")}</p>
<div class="mb-3 flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-line">
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="flex gap-3" role="tablist" aria-label={t("words.tabs")} onkeydown={tabKey}>
    {#each TABS as tab, i (tab)}
      {@const on = status === tab}
      <button
        class="-mb-px cursor-pointer border-0 border-b-2 bg-transparent px-0.5 pb-1.5 pt-1 text-[.9rem] {on
          ? 'border-accent font-medium text-ink'
          : 'border-transparent text-muted hover:text-ink'}"
        role="tab"
        id="words-tab-{i}"
        data-tab={i}
        aria-selected={on}
        aria-controls="words-panel"
        tabindex={on ? 0 : -1}
        onclick={() => (status = tab)}
      >
        {tabName(tab)}{#if loaded}{" "}<span class="ml-0.5 text-[.8rem] text-muted">{tabCount[tab]}</span>{/if}
      </button>
    {/each}
  </div>
  <input
    class="field !w-56 mb-1.5"
    type="search"
    bind:value={filter}
    placeholder={t("words.filter")}
    aria-label={t("words.filter")}
  />
  {#if loaded}<small class="text-muted" role="status">{t("words.count", { count: shown.length })}</small>{/if}
  {#if status === "study" && makeable.length > 0}
    <button class="btn !gap-1 !px-2 !py-0.5 mb-1.5 text-[.85rem]" disabled={making} onclick={makeCards}>
      <Layers size={14} />{t("words.makeCards", { count: makeable.length })}
    </button>
  {/if}
</div>
{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
<div role="tabpanel" id="words-panel" aria-labelledby="words-tab-{TABS.indexOf(status)}">
  {#if loaded && words.length === 0}
    <p>{t("words.empty")}</p>
  {:else if loaded}
    <ul class="m-0 list-none p-0">
      {#each shown as word (wordKey(word))}
        {@const path = topicPath(word.topic_id)}
        <li class="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 border-b border-line py-1.5">
          <strong class="break-words"><FormulaText source={word.source} />{word.cut ? "…" : ""}</strong>
          {#if word.status}
            <span class="inline-flex items-center gap-1 text-[.85rem]">
              {#if word.status === "study"}<BookOpen size={14} />{:else}<CircleCheck size={14} />{/if}{statusName(
                word.status,
              )}
            </span>
          {/if}
          {#if word.note}<span class="text-muted break-words">{word.note}</span>{/if}
          <span class="ml-auto inline-flex items-center gap-1.5 text-[.85rem]">
            {#if word.card}
              <span class="inline-flex items-center gap-1 text-muted">
                <Layers size={14} />{t("phrases.cardsMade")}
              </span>
            {/if}
            <!-- The note's title opens the note, in its topic; the topic's path opens the topic. -->
            <button
              class="cursor-pointer border-0 bg-transparent p-0 text-left text-ink hover:text-accent hover:underline"
              title={t("words.openNote", { title: word.title })}
              onclick={() => openNote(word.topic_id, word.item_id)}
            >
              {word.title}
            </button>
            <button
              class="cursor-pointer border-0 bg-transparent p-0 text-accent hover:underline"
              title={t("words.open", { topic: path })}
              onclick={() => openTopic(word.topic_id)}
            >
              {path}
            </button>
          </span>
        </li>
      {/each}
    </ul>
    {#if shown.length === 0}
      <!-- With more pages to read, the filter has seen only part of the words, so it says so. -->
      <p class="text-muted m-0 mt-2">{next ? t("words.noMatchMore") : t("words.noMatch")}</p>
    {/if}
    {#if next}
      <button class="btn mt-3" disabled={busy} onclick={more}>{t("words.more")}</button>
    {/if}
  {/if}
</div>
