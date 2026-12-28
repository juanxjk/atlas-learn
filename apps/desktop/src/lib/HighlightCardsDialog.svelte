<script lang="ts">
  import Layers from "@lucide/svelte/icons/layers";
  import { onMount } from "svelte";
  import { failure, type HighlightStatus } from "./api";
  import { useApi } from "./context";
  import FormulaText from "./FormulaText.svelte";
  import { escapeMarkdown, sourceFront } from "./escapeMarkdown";
  import type { CardWord as Word } from "./highlightWords";
  import { t } from "./i18n.svelte";

  // Cards from the highlighted words of a note, reviewed in one place: the word and its sentence on the front, its note on
  // the back. A word highlighted several times is one row and one card. A word that already has its card is shown as
  // made and is never made twice. What is typed here is saved as the note of the word's highlight.
  let {
    itemId,
    words,
    prepare,
    close,
  }: {
    itemId: number;
    words: Word[];
    /** Gives the chosen highlights an id and stores the notes typed here; the ids, in order, or why it failed. */
    prepare: (chosen: { index: number; note: string }[]) => Promise<{ ids: string[] } | { error: string }>;
    close: (report: { added: number; skipped: number } | null) => void;
  } = $props();
  const api = useApi();

  type Row = Word & { original: string; made: boolean; checked: boolean };
  // Taken once, when the dialog opens: it is a review, not a live view. Words still to learn and those with no status
  // come first and start ticked when they have a note; known words are listed after.
  // svelte-ignore state_referenced_locally
  let rows = $state<Row[]>(
    [...words]
      .sort((a, b) => Number(a.status === "known") - Number(b.status === "known"))
      .map((w) => ({
        ...w,
        original: w.note,
        made: false,
        checked: words.length === 1 || (w.status !== "known" && w.note.trim() !== ""),
      })),
  );
  let error = $state("");
  let busy = $state(false);
  let report: { added: number; skipped: number } | null = null;
  let dialog: HTMLDialogElement;

  onMount(async () => {
    dialog.showModal();
    try {
      const made = new Set(await api.highlightCardsMade(itemId));
      for (const row of rows) {
        row.made = row.indexes.some((i) => made.has(i));
        if (row.made) row.checked = false;
      }
    } catch (e) {
      error = failure(e).message;
    }
  });

  const ticked = $derived(rows.filter((r) => r.checked && !r.made));
  const missing = $derived(ticked.some((r) => r.note.trim() === ""));
  const open = $derived(rows.filter((r) => !r.made));
  // "Select words with a note" ticks the words that are not known yet and have a note, so that is what it counts.
  const tickable = $derived(open.filter((r) => r.status !== "known" && r.note.trim() !== ""));
  const allTicked = $derived(tickable.length > 0 && tickable.every((r) => r.checked));

  function tickAll(on: boolean) {
    for (const row of rows) {
      if (row.made) continue;
      if (!on) row.checked = false;
      else if (row.status !== "known" && row.note.trim() !== "") row.checked = true;
    }
  }

  async function create(event: Event) {
    event.preventDefault();
    if (busy || ticked.length === 0 || missing) return;
    busy = true;
    error = "";
    try {
      const chosen = [...ticked];
      // The notes typed here stay with their highlights, and each chosen highlight gets an id for its card.
      const ready = await prepare(chosen.map((r) => ({ index: r.index, note: r.note.trim() })));
      if ("error" in ready) {
        error = ready.error;
        busy = false;
        return;
      }
      for (let at = 0; at < chosen.length; at += 500) {
        const part = await api.createHighlightCards(
          itemId,
          chosen.slice(at, at + 500).map((r, k) => ({
            id: ready.ids[at + k],
            front: sourceFront(r.source, r.sentence),
            back: escapeMarkdown(r.note),
          })),
        );
        report = { added: (report?.added ?? 0) + part.added, skipped: (report?.skipped ?? 0) + part.skipped };
      }
      dialog.close();
    } catch (e) {
      error = failure(e).message;
      busy = false;
    }
  }
</script>

<dialog
  class="w-[min(44rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={() => close(report)}
  oncancel={(e) => busy && e.preventDefault()}
  aria-labelledby="phrase-cards-title"
>
  <form onsubmit={create}>
    <h3 class="mt-0" id="phrase-cards-title">{t("phrases.cardsTitle")}</h3>
    <p class="text-muted m-0 text-[.85rem]">{t("phrases.cardsHelp")}</p>
    {#if open.length > 1}
      <label class="mt-2 inline-flex items-center gap-2">
        <input type="checkbox" checked={allTicked} onchange={(e) => tickAll(e.currentTarget.checked)} />
        {t("phrases.cardsSelectNoted")}
      </label>
    {/if}
    {#if rows.length > 0 && open.length === 0}<p class="text-muted m-0 mt-2 text-[.85rem]">
        {t("phrases.cardsAllMade")}
      </p>{/if}
    <ul class="m-0 mt-2 max-h-[55vh] list-none overflow-auto p-0">
      {#each rows as row (row.index)}
        <li class="border-t border-line py-2" class:opacity-60={row.made}>
          <div class="flex items-start gap-2">
            <input type="checkbox" class="mt-1" aria-label={row.shown} disabled={row.made} bind:checked={row.checked} />
            <div class="min-w-0 flex-1">
              <strong class="break-words"><FormulaText source={row.source} /></strong>
              {#if row.made}<small class="text-muted"> — {t("phrases.cardsMade")}</small>
              {:else if row.status === "known"}<small class="text-muted"> — {t("phrases.knownBtn")}</small>{/if}
              {#if row.sentence}<div class="text-muted break-words text-[.85rem]">
                  <FormulaText source={row.sentence} />
                </div>{/if}
              <input
                class="field mt-1 block w-full"
                type="text"
                maxlength="500"
                aria-label={t("phrases.meaning")}
                placeholder={t("phrases.meaning")}
                disabled={row.made}
                bind:value={row.note}
              />
              {#if row.checked && !row.made && row.note.trim() === ""}
                <small class="text-bad">{t("phrases.cardsNeedMeaning")}</small>
              {/if}
            </div>
          </div>
        </li>
      {/each}
    </ul>
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>{t("common.cancel")}</button>
      <!-- A ticked word with no note holds the button, and its title says why: each such row also says "needs a note". -->
      <button
        class="btn-primary"
        disabled={busy || ticked.length === 0 || missing}
        title={missing ? t("phrases.cardsNeedFirst") : undefined}
      >
        <Layers size={16} />
        {t("phrases.cardsCreate", { count: ticked.length })}
      </button>
    </div>
  </form>
</dialog>
