<script lang="ts">
  import { highlightBlocks } from "./highlight";
  import { render } from "./markdown";
  import { clearMarks, type MarkReport, markPhrases } from "./markPhrases";
  import type { Coverage, Place } from "./phrases";

  let {
    source,
    phrases = [],
    lang = "en",
    places,
    colors,
    notes,
    onCoverage,
    onMarked,
  }: {
    source: string;
    /** Phrases marked as learned, shown highlighted. */
    phrases?: string[];
    lang?: string;
    /** Phrases marked in some places only; any other phrase is marked everywhere. */
    places?: ReadonlyMap<string, Place[]>;
    /** The color of each phrase that has one; the phrase is drawn in it. */
    colors?: ReadonlyMap<string, string>;
    /** The note of each phrase that has one: its marks show it as a tooltip and carry a small icon. */
    notes?: ReadonlyMap<string, string>;
    /** Told how much of the text the phrases cover, counted on what is shown. */
    onCoverage?: (coverage: Coverage) => void;
    /** Told what was found out besides the marks: phrases that are covered, and places to bring up to date. */
    onMarked?: (report: MarkReport) => void;
  } = $props();
  let box: HTMLDivElement;
  let html = $derived(render(source));

  // Runs after each new rendering, since highlighting replaces the plain code.
  $effect(() => {
    if (html) highlightBlocks(box);
  });

  // Marks again when the text, the phrases or the language change.
  $effect(() => {
    void html;
    void places;
    void colors;
    void notes;
    // Most content has no phrases and nobody counting: leave it alone, and only undo old marks.
    if (phrases.length === 0 && !onCoverage && !onMarked) {
      if (box.querySelector("mark.phrase-mark")) clearMarks(box);
      return;
    }
    const report: MarkReport = { hiddenBy: new Map<string, string>(), healed: [] };
    onCoverage?.(markPhrases(box, phrases, lang, places, colors, report, notes));
    onMarked?.(report);
  });
</script>

<div class="md" bind:this={box}>{@html html}</div>
