<script lang="ts">
  import BookOpen from "@lucide/svelte/icons/book-open";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import { onMount } from "svelte";
  import { failure, type HighlightStatus, type HighlightWord, type WordsCursor } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";

  // The highlights of every note that carry a learning status or a note, in one list: one row per highlight, so a word
  // highlighted in several places is listed (and counted) once for each, with its own note and status. The core reads only the notes
  // that have such highlights, a page at a time; the list is read when the screen opens and filtered here, so typing in
  // the filter never asks the core again.
  let { topicPath, openTopic }: { topicPath: (id: number) => string; openTopic: (id: number) => void } = $props();
  const api = useApi();

  let words = $state<HighlightWord[]>([]);
  let next = $state<WordsCursor | null>(null);
  let loaded = $state(false);
  let busy = $state(false);
  let error = $state("");
  let filter = $state("");
  let status = $state<"all" | HighlightStatus>("all");

  const wordKey = (w: HighlightWord) => `${w.item_id}:${w.id}`;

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
  }
  onMount(() => {
    void more();
  });

  const shown = $derived.by(() => {
    const wanted = filter.trim().toLowerCase();
    return words.filter(
      (w) =>
        (status === "all" || w.status === status) &&
        (!wanted || w.text.toLowerCase().includes(wanted) || w.note.toLowerCase().includes(wanted) || w.title.toLowerCase().includes(wanted)),
    );
  });
  const statusName = (s: HighlightStatus) => (s === "study" ? t("phrases.statusStudy") : s === "known" ? t("phrases.knownBtn") : t("phrases.statusNone"));
</script>

<h2>{t("words.title")}</h2>
<p class="text-muted">{t("words.intro")}</p>
<div class="mb-3 flex flex-wrap items-center gap-2">
  <input class="field !w-56" type="search" bind:value={filter} placeholder={t("words.filter")} aria-label={t("words.filter")} />
  <select class="field !w-auto" bind:value={status} aria-label={t("phrases.statusFilter")}>
    <option value="all">{t("phrases.statusAll")}</option>
    <option value="study">{t("phrases.statusStudy")}</option>
    <option value="known">{t("phrases.knownBtn")}</option>
    <option value="">{t("words.noStatus")}</option>
  </select>
  {#if loaded}<small class="text-muted" role="status">{t("words.count", { count: shown.length })}</small>{/if}
</div>
{#if error}<p class="text-bad" role="alert">{error}</p>{/if}
{#if loaded && words.length === 0}
  <p>{t("words.empty")}</p>
{:else if loaded}
  <ul class="m-0 list-none p-0">
    {#each shown as word (wordKey(word))}
      {@const path = topicPath(word.topic_id)}
      <li class="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 border-b border-line py-1.5">
        <strong class="break-words">{word.text}</strong>
        {#if word.status}
          <span class="inline-flex items-center gap-1 text-[.85rem]">
            {#if word.status === "study"}<BookOpen size={14} />{:else}<CircleCheck size={14} />{/if}{statusName(word.status)}
          </span>
        {/if}
        {#if word.note}<span class="text-muted break-words">{word.note}</span>{/if}
        <span class="ml-auto inline-flex items-baseline gap-1.5 text-[.85rem]">
          <span class="text-muted break-words">{word.title}</span>
          <!-- The app opens a topic, not a note: the link is the topic's, and says so. -->
          <button class="cursor-pointer border-0 bg-transparent p-0 text-accent hover:underline" title={t("words.open", { topic: path })} onclick={() => openTopic(word.topic_id)}>{path}</button>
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
