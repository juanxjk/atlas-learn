<script lang="ts">
  import { tick } from "svelte";
  import type { TranscriptLine } from "./api";
  import { t } from "./i18n.svelte";
  import { formatTime } from "./videoTime";

  /**
   * The transcript of a video, as plain text: every line is shown with text interpolation only, never as Markdown or
   * HTML. A line with a time is a button that moves the video; the list is one tab stop, and the arrow keys, Home and
   * End move between lines. Long transcripts are drawn in chunks, so opening one never freezes the window.
   */
  let { lines, now = null, seek }: { lines: TranscriptLine[]; now?: number | null; seek: (seconds: number) => void } = $props();

  /** How many lines are drawn at first and each time the list is scrolled to its end. */
  const CHUNK = 300;

  let query = $state("");
  let limit = $state(CHUNK);
  let active = $state(0);
  let list = $state<HTMLElement>();

  const fold = (text: string) => text.normalize("NFC").toLowerCase();
  const folded = $derived(lines.map((line) => fold(line.text)));
  const needle = $derived(fold(query.trim()));
  /** The lines that match, as positions in `lines`. */
  const rows = $derived.by(() => {
    const found: number[] = [];
    for (let i = 0; i < lines.length; i++) if (!needle || folded[i].includes(needle)) found.push(i);
    return found;
  });
  const shown = $derived(rows.slice(0, limit));
  /** The row that has the tab stop. */
  const stop = $derived(Math.min(active, Math.max(rows.length - 1, 0)));

  /** The line that began last at or before the time of the video. */
  const current = $derived.by(() => {
    if (now === null) return -1;
    let best = -1;
    let at = -1;
    for (let i = 0; i < lines.length; i++) {
      const time = lines[i].t;
      if (time !== null && time <= now && time >= at) {
        best = i;
        at = time;
      }
    }
    return best;
  });

  function narrowed() {
    limit = CHUNK;
    active = 0;
  }

  function more() {
    if (!list || limit >= rows.length) return;
    if (list.scrollTop + list.clientHeight >= list.scrollHeight - 400) limit = Math.min(rows.length, limit + CHUNK);
  }

  async function move(to: number) {
    if (rows.length === 0) return;
    const target = Math.max(0, Math.min(rows.length - 1, to));
    if (target >= limit) limit = Math.min(rows.length, target + CHUNK);
    active = target;
    await tick();
    list?.querySelector<HTMLElement>(`[data-pos="${target}"]`)?.focus();
  }

  const positionOf = (target: EventTarget | null) => {
    const row = target instanceof Element ? target.closest<HTMLElement>("[data-pos]") : null;
    return row ? Number(row.dataset.pos) : null;
  };

  function keydown(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.isComposing) return;
    const from = positionOf(event.target);
    if (from === null) return;
    const to = { ArrowDown: from + 1, ArrowUp: from - 1, PageDown: from + 10, PageUp: from - 10, Home: 0, End: rows.length - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    void move(to);
  }

  function focused(event: FocusEvent) {
    const at = positionOf(event.target);
    if (at !== null) active = at;
  }
</script>

<section class="mt-3" aria-label={t("video.transcript")}>
  {#if lines.length === 0}
    <p class="text-muted">{t("video.transcript.empty")}</p>
  {:else}
    <label>
      {t("video.transcript.filter")}
      <input class="field mt-1 block w-full" type="text" bind:value={query} oninput={narrowed} autocomplete="off" spellcheck="false" />
    </label>
    <p class="m-0 text-muted text-[.8rem]">{t("video.transcript.count", { shown: rows.length, total: lines.length })}</p>
    {#if rows.length === 0}
      <p class="text-muted">{t("video.transcript.noMatch")}</p>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <ul class="m-0 mt-1 max-h-80 list-none overflow-auto p-0" bind:this={list} aria-label={t("video.transcript")} onkeydown={keydown} onfocusin={focused} onscroll={more}>
        {#each shown as index, pos (index)}
          {@const line = lines[index]}
          <li>
            {#if line.t !== null}
              {@const time = line.t}
              <button type="button" class="tl" dir="auto" data-pos={pos} tabindex={pos === stop ? 0 : -1} aria-current={index === current ? "true" : undefined} onclick={() => seek(time)}>
                <span class="tl-time" dir="ltr">{formatTime(time)}</span> <span>{line.text}</span>
              </button>
            {:else}
              <!-- A line with no time does nothing, but the arrow keys still stop on it so it can be read in turn. -->
              <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
              <div class="tl" dir="auto" data-pos={pos} tabindex={pos === stop ? 0 : -1} aria-current={index === current ? "true" : undefined}>
                <span>{line.text}</span>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
      {#if shown.length < rows.length}
        <button class="btn mt-2" type="button" onclick={() => (limit = Math.min(rows.length, limit + CHUNK))}>
          {t("video.transcript.more", { count: rows.length - shown.length })}
        </button>
      {/if}
    {/if}
  {/if}
</section>
