<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Eraser from "@lucide/svelte/icons/eraser";
  import CircleDashed from "@lucide/svelte/icons/circle-dashed";
  import Highlighter from "@lucide/svelte/icons/highlighter";
  import WholeWord from "@lucide/svelte/icons/whole-word";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import Pencil from "@lucide/svelte/icons/pencil";
  import X from "@lucide/svelte/icons/x";
  import { failure, HIGHLIGHT_COLORS, type Failure, type HighlightColor, type NotePhrase, type RemovedPhrase, type Removal } from "./api";
  import { tick } from "svelte";
  import { defaultColor, setDefaultColor } from "./defaultColor.svelte";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import Markdown from "./Markdown.svelte";
  import { bases, occurrences, offsetsOf, placeAt, SKIPPED } from "./markPhrases";
  import { findMatches, matchKey, storedForm, tokenize } from "./phrases";
  import { type Cut, type Targets, targetsIn, trimmed } from "./removal";

  // A note's text with highlights: phrases the person chose to mark, each with an optional note and color.
  // Marking never changes the note. Only a note with highlights switched on is shown this way; any other is
  // plain text.
  // `locked` is a note shown with text that is not saved yet: highlights are anchored to saved text, so none is added.
  // `language` is given by a screen that already asked for many notes at once: `null` is a note with
  // highlights off, `""` one with highlights and no language. Left out, the note asks for its own.
  // The longest highlight the core accepts, in characters (`MAX_PHRASE_CHARS` in note_phrases.rs).
  const MAX_PHRASE = 200;
  const tooLong = (phrase: string) => [...phrase].length > MAX_PHRASE;
  // The most phrases one call changes (`MAX_PHRASES_PER_CALL` in note_phrases.rs).
  const MAX_WORDS = 500;
  // The most pieces one Highlight press marks on a selection across paragraphs or formatting.
  const MAX_PARTS = 100;

  let { itemId, source, language, locked = false }: { itemId: number; source: string; language?: string | null; locked?: boolean } = $props();
  const api = useApi();

  let phrases = $state<NotePhrase[]>([]);
  let lang = $state<string | null>(null);
  let problem = $state<Failure | null>(null);
  let hint = $state<string | null>(null);
  let box = $state<HTMLDivElement>();
  // Where the buttons float: just above the selected text, or below it near the top of the window.
  // With `phrase` it is the panel of the highlight that was clicked or given a note.
  // `on` is whether the selection already is a highlight.
  let pop = $state<{
    x: number;
    y: number;
    bottom: number;
    below: boolean;
    phrase?: string;
    on?: boolean;
    // For a selection: the highlights inside it that could be removed together, and whether it is too long to be one phrase.
    targets?: Targets;
    long?: boolean;
    // The panel of a highlight: where its mark is in the text, and which stored place it is (if the
    // phrase is marked in some places only), and how many times the phrase occurs.
    at?: { from: number; to: number };
    place?: number;
    count?: number;
    // Highlights drawn as one bar with this one (a line with a bold name): they go with it.
    joined?: Removal[];
  } | null>(null);
  // The note being typed for the phrase the panel is showing, and the phrase that was asked to be
  // removed once already (it has a note, so a second click confirms).
  let draft = $state("");
  let confirming = $state<string | null>(null);
  // The rows ticked in the list, to remove together, and what narrows the list. A confirmation asked for is withdrawn when the filter changes.
  $effect(() => {
    void filter;
    confirmingList = false;
  });
  let ticked = $state<Set<string>>(new Set());
  let filter = $state("");
  let lastTicked: string | null = null;
  let confirmingList = $state(false);
  // The first press of "Remove highlights" when notes would go: the second one confirms.
  let confirmingRemoval = $state(false);
  // What the last removal of many took, kept for a few seconds so it can be undone.
  // `added` is the same for highlights made by one press on several parts: Undo takes those off again.
  // `trimmed` says the press cut highlights short instead of removing them: its Undo takes the remainders off and puts the originals back.
  let undo = $state<{ id: number; removed: RemovedPhrase[]; added?: Removal[]; count: number; trimmed?: boolean } | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;
  // The new text being typed for the highlight of the panel, while it is being renamed.
  let renameDraft = $state<string | null>(null);
  // The phrase whose split was asked once already (it has a note, which the split drops, so a second click confirms).
  let splitting = $state<string | null>(null);
  const byShown = $derived(new Map(phrases.map((p) => [p.shown, p] as const)));
  const entryOf = (phrase: string) => byShown.get(phrase);
  /** Keeps the floating buttons inside the window: it measures them and moves them back if they stick out. */
  function fit(node: HTMLElement, where: { bottom: number; below: boolean } | null) {
    let anchor = where;
    const place = () => {
      let rect = node.getBoundingClientRect();
      // Too tall to sit above the text (the panel is): put it below instead.
      if (anchor && !anchor.below && rect.top < 8) {
        node.style.top = `${anchor.bottom + 8}px`;
        node.style.transform = "translate(-50%, 0)";
        rect = node.getBoundingClientRect();
      }
      const over = rect.right - (window.innerWidth - 8);
      const under = 8 - rect.left;
      if (over > 0) node.style.left = `${parseFloat(node.style.left) - over}px`;
      else if (under > 0) node.style.left = `${parseFloat(node.style.left) + under}px`;
    };
    place();
    return {
      update: (next: typeof where) => {
        anchor = next;
        place();
      },
    };
  }
  // The note of a highlight, shown next to it while the mouse is over it: a card of our own, because the browser's
  // tooltip is slow to come, small and cannot be styled.
  let tip = $state<{ x: number; y: number; bottom: number; below: boolean; text: string } | null>(null);
  let tipTimer: ReturnType<typeof setTimeout> | undefined;
  /** The mark with a note that an event happened on, if any. */
  const noted = (event: Event) => (event.target instanceof Element ? event.target.closest<HTMLElement>("mark.phrase-mark[data-note-text]") : null);
  function hover(event: MouseEvent) {
    const mark = noted(event);
    if (!mark) return;
    clearTimeout(tipTimer);
    // A short wait, so crossing a highlight on the way somewhere does not flash its note.
    tipTimer = setTimeout(() => {
      const text = mark.dataset.noteText;
      if (!text || !mark.isConnected) return;
      const rect = mark.getBoundingClientRect();
      const below = rect.top < 96;
      tip = { x: Math.min(Math.max(rect.left + rect.width / 2, 130), Math.max(130, window.innerWidth - 130)), y: below ? rect.bottom + 8 : rect.top - 8, bottom: rect.bottom, below, text };
    }, 90);
  }
  function unhover(event: MouseEvent) {
    // Moving to another piece of the same highlight keeps its note.
    const to = event.relatedTarget instanceof Element ? event.relatedTarget.closest<HTMLElement>("mark.phrase-mark[data-note-text]") : null;
    if (to && to.dataset.noteText === noted(event)?.dataset.noteText) return;
    clearTimeout(tipTimer);
    tip = null;
  }
  const hideTip = () => {
    clearTimeout(tipTimer);
    tip = null;
  };
  const focusOnMount = (node: HTMLElement) => node.focus({ preventScroll: true });

  // Set once the note's highlights setting is known.
  let ready = $state(false);
  const on = $derived(ready && lang !== null);
  const effective = $derived(lang || "und");
  const shown = $derived(phrases.map((p) => p.shown));
  // Phrases marked in some places only; any other is marked wherever it appears.
  const placesMap = $derived(new Map(phrases.filter((p) => p.places.length > 0).map((p) => [p.shown, p.places] as const)));
  // The phrases that have at least one mark on the page, after it was last drawn.
  let drawn = $state<Set<string>>(new Set());
  // Phrases that do not show because another highlight covers them: phrase to the phrase that covers it.
  let hiddenBy = $state<ReadonlyMap<string, string>>(new Map());
  // The brought-up-to-date places that were last sent, so a refusal is not tried again and again.
  let lastHeal = "";
  /** Writes the current number and surroundings of places that were found again, so edits do not wear them out. */
  async function heal(found: { phrase: string; old: { nth: number; before: string; after: string }; next: { nth: number; before: string; after: string } }[]) {
    // Never from text that is not saved: the draft can still be changed or thrown away.
    if (locked || found.length === 0) return;
    const updates = found.flatMap((item) => {
      const norm = entryOf(item.phrase)?.norm;
      return norm ? [{ norm, old: item.old, new: item.next }] : [];
    });
    const key = JSON.stringify(updates);
    if (updates.length === 0 || key === lastHeal) return;
    lastHeal = key;
    const id = itemId;
    try {
      await api.reanchorPlaces(id, updates);
      await reload(id);
    } catch {
      // A place that changed meanwhile: the next drawing finds the current ones.
    }
  }
  // The note card goes when the page moves under it.
  $effect(() => {
    if (!tip) return;
    window.addEventListener("scroll", hideTip, true);
    return () => window.removeEventListener("scroll", hideTip, true);
  });
  // Whether the choice of the color new highlights start in is open.
  let pickingColor = $state(false);
  let colorBox = $state<HTMLDivElement>();
  // The palette closes on a click elsewhere and on Escape.
  $effect(() => {
    if (!pickingColor) return;
    const away = (event: Event) => {
      if (!(event.target instanceof Node) || !colorBox?.contains(event.target)) pickingColor = false;
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") pickingColor = false;
    };
    document.addEventListener("click", away);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("click", away);
      document.removeEventListener("keydown", escape);
    };
  });
  const notes = $derived(new Map(phrases.filter((p) => p.meaning).map((p) => [p.shown, p.meaning] as const)));
  const colors = $derived(new Map(phrases.filter((p) => p.color).map((p) => [p.shown, p.color] as const)));
  // The highlights that show on the page or can be found in it; the ones that no longer show are kept apart.
  const listed = $derived(phrases.filter((p) => !absent.has(p.shown)));
  // What the filter lets through, in the order the rows are shown (listed, then the ones that are not in the text).
  const matching = (p: NotePhrase) => !filter.trim() || `${p.shown} ${p.meaning}`.toLowerCase().includes(filter.trim().toLowerCase());
  const visible = $derived([...listed.filter(matching), ...phrases.filter((p) => absent.has(p.shown) && matching(p))]);
  const tickedVisible = $derived(visible.filter((p) => ticked.has(p.shown)));
  const lost = $derived(phrases.filter((p) => absent.has(p.shown)));
  // Phrases that no longer appear in the text can still be removed. One pass over the note for all
  // of them, against its source so the labels follow edits.
  // A lost highlight whose text is still in the note can be highlighted everywhere again.
  const stillThere = $derived(new Set(findMatches(source, shown, effective).map((match) => match.phrase)));
  const absent = $derived.by(() => {
    const found = stillThere;
    // A phrase marked in some places is missing when none of its places was found again.
    return new Set(shown.filter((phrase) => (placesMap.has(phrase) ? !drawn.has(phrase) && !hiddenBy.has(phrase) : !found.has(phrase) && !drawn.has(phrase))));
  });

  let loaded = 0;
  $effect(() => {
    const id = itemId;
    const given = language;
    const ticket = ++loaded;
    ready = false;
    // The phrases are only asked for when the note has highlights.
    (given !== undefined ? Promise.resolve(given) : api.noteHighlights(id))
      .then(async (tag) => {
        const found = tag !== null ? await api.notePhrases(id) : [];
        if (ticket !== loaded) return;
        phrases = found;
        lang = tag;
        ready = true;
      })
      .catch((e) => {
        if (ticket === loaded) problem = failure(e);
      });
  });

  /** The selected text if it lies in the prose of this note, `null` if not, `"code"` if it takes in code. */
  function selection(): string | null | "code" {
    const range = currentRange();
    if (!range || !box) return null;
    for (const element of box.querySelectorAll("pre, code, .katex")) {
      if (range.intersectsNode(element)) return "code";
    }
    // A selection can be a whole note; a phrase is short, and the core refuses a long one anyway. A
    // longer text is still read, to split it into words.
    return range.toString().slice(0, 5000);
  }

  /**
   * The selection cut to the text of this note, or `null` if it has none of it. A double or triple click on a
   * line, above all the last one, runs a little past the text (to the start of whatever comes next), so
   * the selection is not inside the note even though everything the person meant is.
   */
  const WORD_CHAR = /[\p{L}\p{N}\p{M}]/u;
  /** The range with a partly selected word at either end taken in whole, within the same piece of text; a copy. */
  function snapToWords(range: Range): Range {
    const snapped = range.cloneRange();
    const start = snapped.startContainer;
    if (start.nodeType === Node.TEXT_NODE) {
      const data = (start as Text).data;
      let at = snapped.startOffset;
      while (at > 0 && WORD_CHAR.test(data[at - 1]) && WORD_CHAR.test(data[at] ?? "")) at--;
      snapped.setStart(start, at);
    }
    const end = snapped.endContainer;
    if (end.nodeType === Node.TEXT_NODE) {
      const data = (end as Text).data;
      let at = snapped.endOffset;
      while (at < data.length && WORD_CHAR.test(data[at]) && WORD_CHAR.test(data[at - 1] ?? "")) at++;
      snapped.setEnd(end, at);
    }
    return snapped;
  }

  function currentRange(): Range | null {
    const chosen = window.getSelection();
    if (!chosen || chosen.isCollapsed || chosen.rangeCount === 0 || !box) return null;
    const range = chosen.getRangeAt(0);
    if (box.contains(range.commonAncestorContainer)) return range;
    if (!range.intersectsNode(box)) return null;
    const inner = document.createRange();
    inner.selectNodeContents(box);
    const clipped = range.cloneRange();
    if (clipped.compareBoundaryPoints(Range.START_TO_START, inner) < 0) clipped.setStart(inner.startContainer, inner.startOffset);
    if (clipped.compareBoundaryPoints(Range.END_TO_END, inner) > 0) clipped.setEnd(inner.endContainer, inner.endOffset);
    return clipped.collapsed ? null : clipped;
  }

  // The stored phrases by their match key, so a selection finds its row without comparing them all.
  const byKey = $derived(new Map(phrases.map((p) => [matchKey(p.shown, effective), p] as const)));
  /** The stored phrase a text is, whatever its case or spacing. */
  const entryFor = (phrase: string) => byKey.get(matchKey(phrase, effective));

  /** Where the buttons go for a rectangle: above it, or below it near the top of the window. */
  function placed(rect: DOMRect, extra: Partial<NonNullable<typeof pop>> = {}) {
    const below = rect.top < 56;
    const x = Math.min(Math.max(rect.left + rect.width / 2, 100), Math.max(100, window.innerWidth - 100));
    return { x, y: below ? rect.bottom + 8 : rect.top - 8, bottom: rect.bottom, below, ...extra };
  }

  /** Shows the buttons next to the selection if it is text that can be highlighted, else hides them. */
  function refreshPop(event?: Event) {
    // Letting go of Delete or Backspace is not a new selection: it must not take back a confirmation it just asked for.
    if (event instanceof KeyboardEvent && (event.key === "Delete" || event.key === "Backspace")) return;
    // A press on the buttons themselves must not hide them before the click arrives.
    if (event?.target instanceof Element && event.target.closest("[role=toolbar]")) return;
    const chosen = selection();
    const phrase = chosen === null || chosen === "code" ? "" : storedForm(chosen);
    if (locked && phrase) {
      pop = null;
      hint = t("phrases.saveFirst");
      return;
    }
    const range = phrase ? currentRange() : null;
    // A selection that ran past the note is cut back to it, so the browser does not paint the rest (a bar
    // below the card, in the next note) as selected.
    const live = window.getSelection();
    if (range && live && live.rangeCount > 0) {
      const now = live.getRangeAt(0);
      // Only when it really differs (some browsers hand out a new Range on every call), and keeping the direction of the selection.
      if (now.compareBoundaryPoints(Range.START_TO_START, range) !== 0 || now.compareBoundaryPoints(Range.END_TO_END, range) !== 0) {
        const forward = now.startContainer === live.anchorNode && now.startOffset === live.anchorOffset;
        if (forward) live.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset);
        else live.setBaseAndExtent(range.endContainer, range.endOffset, range.startContainer, range.startOffset);
      }
    }
    // The highlights fully inside the selection, to remove together (the text without the spaces and punctuation at its ends).
    let targets: Targets | undefined;
    let eraseWhat: Targets | undefined;
    if (range && box) {
      const where = offsetsOf(box, range);
      const edge = trimmed(box.textContent ?? "", where.from, where.to);
      const found = targetsIn(box, edge.from, edge.to, entryOf);
      targets = found.removals.length > 0 ? found : undefined;
      eraseWhat = found.removals.length > 0 || found.cuts.length > 0 || found.everywhereCut > 0 ? found : undefined;
    }
    // With the eraser on, finishing a selection with the mouse takes off the highlights in it at once.
    if (defaultColor.eraser && event?.type === "mouseup" && !(event as MouseEvent).altKey) {
      pop = null;
      if (eraseWhat && !locked) void erase(eraseWhat);
      return;
    }
    // A text too long for one phrase (a paragraph, a whole note) cannot be highlighted: it gets no buttons,
    // unless it holds highlights, which can be removed.
    const long = tooLong(phrase);
    if (!phrase || !range) {
      pop = null;
      return;
    }
    // The Highlight button shows whether the selection is a highlight: another copy of a phrase marked
    // in some places only is not highlighted.
    const entry = entryFor(phrase);
    const on = entry && (entry.places.length === 0 || markOf(range, entry.shown));
    // With the marker on, finishing a selection with the mouse highlights it at once; there is no toolbar to use.
    if (defaultColor.marker && event?.type === "mouseup" && !entry) {
      void act("highlight");
      return;
    }
    confirmingRemoval = false;
    pop = placed(range.getBoundingClientRect(), { on: !!on, targets, long });
  }

  /** The different words of a text, as they were written, in reading order. */
  function wordsOf(text: string): string[] {
    const seen = new Set<string>();
    const found: string[] = [];
    for (const token of tokenize(text, effective)) {
      if (seen.has(token.key)) continue;
      seen.add(token.key);
      const word = storedForm(text.slice(token.start, token.end));
      if (word) found.push(word);
    }
    return found;
  }

  /** Ticks or unticks a row; with Shift, every row between it and the last one ticked. */
  function tickRow(phrase: string, on: boolean, range: boolean) {
    const next = new Set(ticked);
    if (range && lastTicked) {
      const order = visible.map((p) => p.shown);
      const [a, b] = [order.indexOf(lastTicked), order.indexOf(phrase)];
      if (a >= 0 && b >= 0) for (const shown of order.slice(Math.min(a, b), Math.max(a, b) + 1)) on ? next.add(shown) : next.delete(shown);
      // The row the range starts from is not shown any more: only this row changes, as it would without Shift.
      else if (on) next.add(phrase);
      else next.delete(phrase);
    } else if (on) next.add(phrase);
    else next.delete(phrase);
    lastTicked = phrase;
    confirmingList = false;
    ticked = next;
  }
  function tickAll(on: boolean) {
    const next = new Set(ticked);
    for (const p of visible) on ? next.add(p.shown) : next.delete(p.shown);
    confirmingList = false;
    ticked = next;
  }

  /** Removes the highlights ticked in the list, each whole (wherever it applies), with one confirmation if notes would go, and an Undo. */
  async function removeTicked() {
    if (locked) return void (hint = t("phrases.saveFirst"));
    const chosen = tickedVisible;
    if (chosen.length === 0) return;
    const notes = chosen.filter((p) => p.meaning).length;
    if (notes > 0 && !confirmingList) {
      confirmingList = true;
      return;
    }
    confirmingList = false;
    problem = null;
    hint = null;
    const id = itemId;
    try {
      const removed = await api.removeHighlights(id, chosen.map((p) => ({ norm: p.norm, place: null })));
      await reload(id);
      if (id !== itemId) return;
      ticked = new Set();
      lastTicked = null;
      offerUndo(id, removed, removed.length);
    } catch (e) {
      problem = failure(e);
    }
  }

  /**
   * The pieces of text a selection covers, each inside one text node of the note (so each can be a highlight of
   * its own): code and formulas are left out, the spaces and punctuation at the ends of each piece are trimmed,
   * and a piece longer than a phrase is left out.
   */
  function partsOf(range: Range): { text: string; from: number; to: number }[] {
    if (!box) return [];
    const base = bases(box);
    const found: { text: string; from: number; to: number }[] = [];
    const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node as Text;
      if (!range.intersectsNode(text) || text.parentElement?.closest(SKIPPED)) continue;
      const start = text === range.startContainer ? range.startOffset : 0;
      const end = text === range.endContainer ? range.endOffset : text.data.length;
      const raw = text.data.slice(start, end);
      const kept = storedForm(raw);
      if (!kept || tooLong(kept)) continue;
      const inside = raw.indexOf(kept.split(" ")[0]);
      const from = (base.get(text) ?? 0) + start + Math.max(0, inside);
      found.push({ text: kept, from, to: from + kept.length });
    }
    return found;
  }

  /** Highlights each piece of a selection that spans paragraphs or formatting, each in its own place, with an Undo. */
  async function highlightParts(range: Range) {
    if (!box) return;
    const id = itemId;
    // Every place is worked out now, before anything is sent: the page can change while the calls are awaited.
    const planned: { text: string; found: { nth: number; before: string; after: string } }[] = [];
    for (const part of partsOf(range)) {
      const existing = entryFor(part.text);
      // A phrase that applies everywhere already marks this piece.
      if (existing && existing.places.length === 0) continue;
      const text = existing?.shown ?? part.text;
      const found = placeAt(box, text, effective, part.from, part.to);
      if (!found) continue;
      // Already a place of that highlight: nothing to add.
      if (existing?.places.some((p) => p.nth === found.nth && p.before === found.before && p.after === found.after)) continue;
      planned.push({ text, found });
    }
    if (planned.length === 0) return void (hint = t("phrases.partsNone"));
    if (planned.length > MAX_PARTS) return void (hint = t("phrases.partsTooMany", { max: MAX_PARTS }));
    pop = null;
    problem = null;
    const added: Removal[] = [];
    try {
      for (const { text, found } of planned) {
        if (id !== itemId || locked) throw new Error("changed");
        await api.addPhrasePlace(id, text, found);
        added.push({ norm: matchKey(text, effective), place: found });
      }
    } catch (e) {
      // All or none: what was stored before the refusal is taken off again. If that fails too, it stays with an Undo.
      if (added.length > 0) {
        try {
          await api.removeHighlights(id, [...added]);
          added.length = 0;
        } catch {
          // Offered as an Undo below.
        }
      }
      if (e instanceof Error && e.message === "changed") return;
      problem = failure(e);
      if (added.length === 0) {
        if (id === itemId) await reload(id).catch(() => {});
        return;
      }
    }
    try {
      await reload(id);
      if (id !== itemId) return;
      await giveDefault(id, planned.map((p) => p.text));
      window.getSelection()?.removeAllRanges();
      // The core keys a phrase by its folded text, which is what `norm` is.
      const norms = new Map(phrases.map((p) => [matchKey(p.shown, effective), p.norm] as const));
      offerUndoAdded(id, added.map((r) => ({ ...r, norm: norms.get(r.norm) ?? r.norm })));
    } catch (e) {
      problem = failure(e);
    }
  }

  /** Takes off the highlights inside the selection: one call, one confirmation if notes would go, and an Undo. */
  async function removeSelected() {
    if (locked) return void (hint = t("phrases.saveFirst"));
    const targets = pop?.targets;
    if (!targets || targets.removals.length === 0) return;
    if (targets.notes > 0 && !confirmingRemoval) {
      confirmingRemoval = true;
      return;
    }
    confirmingRemoval = false;
    problem = null;
    hint = null;
    pop = null;
    const id = itemId;
    try {
      const removed = await api.removeHighlights(id, targets.removals);
      await reload(id);
      if (id !== itemId) return;
      window.getSelection()?.removeAllRanges();
      offerUndo(id, removed, removed.length);
    } catch (e) {
      problem = failure(e);
    }
  }

  /** The eraser: takes off what is in the selection, except the highlights whose notes would be lost, which it says it kept. */
  async function erase(targets: Targets) {
    const removals = targets.removals.filter((r) => !targets.noted.includes(r.norm));
    const notes: string[] = [];
    if (targets.noted.length > 0) notes.push(t("phrases.eraserKept", { count: targets.noted.length }));
    if (targets.everywhereCut > 0) notes.push(t("phrases.eraserEverywhere", { count: targets.everywhereCut }));
    if (!box) return;
    const id = itemId;
    // What is left of a highlight the eraser only covers part of, worked out now, before anything is sent: the page can change meanwhile.
    const text = box.textContent ?? "";
    const pieces: { text: string; found: { nth: number; before: string; after: string }; cut: Cut }[] = [];
    for (const cut of targets.cuts) {
      const sides: [number, number][] = [];
      if (targets.range.from > cut.a) sides.push([cut.a, Math.min(cut.b, targets.range.from)]);
      if (targets.range.to < cut.b) sides.push([Math.max(cut.a, targets.range.to), cut.b]);
      for (const [x, y] of sides) {
        const kept = trimmed(text, x, y);
        const stored = kept.to > kept.from ? storedForm(text.slice(kept.from, kept.to)) : "";
        if (!stored || tooLong(stored)) continue;
        const existing = entryFor(stored);
        // Something that applies everywhere already marks the piece.
        if (existing && existing.places.length === 0) continue;
        const shown = existing?.shown ?? stored;
        const found = placeAt(box, shown, effective, kept.from, kept.to);
        if (found) pieces.push({ text: shown, found, cut });
      }
    }
    if (removals.length === 0 && targets.cuts.length === 0) {
      hint = notes.length > 0 ? notes.join(" ") : null;
      return;
    }
    problem = null;
    hint = notes.length > 0 ? notes.join(" ") : null;
    const everyRemoval: Removal[] = [...removals, ...targets.cuts.map((c) => ({ norm: c.norm, place: c.place }))];
    let removed: RemovedPhrase[] = [];
    const added: Removal[] = [];
    try {
      removed = await api.removeHighlights(id, everyRemoval);
      for (const piece of pieces) {
        await api.addPhrasePlace(id, piece.text, piece.found);
        added.push({ norm: matchKey(piece.text, effective), place: piece.found });
      }
      await reload(id);
      if (id !== itemId) return;
      // The pieces keep the color of what they were cut from, and the longer one keeps its note.
      const byColor = new Map<string, string[]>();
      const meanings = new Map<string, string>();
      for (const piece of pieces) {
        const entry = entryFor(piece.text);
        if (!entry) continue;
        if (piece.cut.color && !entry.color) byColor.set(piece.cut.color, [...(byColor.get(piece.cut.color) ?? []), entry.norm]);
        if (piece.cut.meaning && !entry.meaning && !meanings.has(piece.cut.norm)) {
          const longest = pieces.filter((p) => p.cut === piece.cut).sort((x, y) => y.text.length - x.text.length)[0];
          if (longest === piece) meanings.set(entry.norm, piece.cut.meaning);
        }
      }
      for (const [color, norms] of byColor) await api.setPhraseColors(id, norms, color as HighlightColor);
      for (const [norm, meaning] of meanings) await api.setPhraseMeaning(id, norm, meaning);
      if (byColor.size > 0 || meanings.size > 0) await reload(id);
      window.getSelection()?.removeAllRanges();
      // The core keys a phrase by its folded text, which is what `norm` is.
      const norms = new Map(phrases.map((p) => [matchKey(p.shown, effective), p.norm] as const));
      offerUndoTrimmed(id, removed, added.map((r) => ({ ...r, norm: norms.get(r.norm) ?? r.norm })), removals.length + targets.cuts.length);
    } catch (e) {
      problem = failure(e);
      // All or none: the remainders go, and what was removed comes back.
      try {
        if (added.length > 0) await api.removeHighlights(id, [...added]);
        if (removed.length > 0) await api.restorePhrases(id, removed);
      } catch {
        // The error above is what the user sees; the list is read again below.
      }
      if (id === itemId) await reload(id).catch(() => {});
    }
  }

  /** Keeps what a trim or an erase took, and the remainders it added, for ten seconds, with a way back. */
  function offerUndoTrimmed(id: number, removed: RemovedPhrase[], added: Removal[], count: number) {
    if (removed.length === 0) return;
    clearTimeout(undoTimer);
    undo = { id, removed, added: added.length > 0 ? added : undefined, count, trimmed: added.length > 0 };
    undoTimer = setTimeout(() => (undo = null), 10_000);
  }

  const toggleEraser = () => {
    defaultColor.eraser = !defaultColor.eraser;
    if (defaultColor.eraser) defaultColor.marker = false;
    pickingColor = false;
  };

  /** Alt+click takes off one highlight with no panel; if its note would be lost, its panel opens with the confirmation ready. */
  async function altRemove(mark: HTMLElement) {
    if (locked) return void (hint = t("phrases.saveFirst"));
    const entry = entryOf(mark.dataset.phrase ?? "");
    if (!entry) return;
    const place = mark.dataset.place === undefined ? null : (entry.places[Number(mark.dataset.place)] ?? null);
    if (mark.dataset.place !== undefined && !place) return;
    const goesEntirely = place === null || entry.places.length <= 1;
    if (entry.meaning && goesEntirely) {
      openFromMark(mark);
      confirming = entry.shown;
      return;
    }
    problem = null;
    hint = null;
    // A panel left open would keep an index into places that this removal changes.
    pop = null;
    const id = itemId;
    try {
      const removed = await api.removeHighlights(id, [{ norm: entry.norm, place }, ...(place ? joinedWith(mark) : [])]);
      await reload(id);
      if (id === itemId) offerUndo(id, removed, removed.length);
    } catch (e) {
      problem = failure(e);
    }
  }

  /** Keeps the highlights one press made on several parts for ten seconds, so Undo can take them off. */
  function offerUndoAdded(id: number, added: Removal[]) {
    clearTimeout(undoTimer);
    undo = { id, removed: [], added, count: added.length };
    undoTimer = setTimeout(() => (undo = null), 10_000);
  }

  /** Keeps what a removal took for ten seconds, with a way back. */
  function offerUndo(id: number, removed: RemovedPhrase[], count: number) {
    clearTimeout(undoTimer);
    // Nothing went (a second press on what was just removed): the last Undo is still the one that matters.
    if (removed.length === 0) return;
    undo = { id, removed, count };
    undoTimer = setTimeout(() => (undo = null), 10_000);
  }

  async function restoreRemoved() {
    const last = undo;
    if (!last) return;
    problem = null;
    if (last.added) {
      // Undo of several highlights made at once: take those places off again.
      try {
        // A highlight that got a note, or that was switched to apply everywhere, since the press is not taken off.
        const safe = last.added.filter((r) => {
          const entry = phrases.find((p) => p.norm === r.norm);
          return !!entry && entry.places.length > 0 && !entry.meaning.trim();
        });
        const kept = last.added.length - safe.length;
        if (safe.length > 0) await api.removeHighlights(last.id, safe);
        // A trim also put back what it cut short.
        if (last.removed.length > 0) await api.restorePhrases(last.id, last.removed);
        clearTimeout(undoTimer);
        undo = null;
        await reload(last.id);
        if (kept > 0) hint = t("phrases.undoKept", { count: kept });
      } catch (e) {
        problem = failure(e);
      }
      return;
    }
    try {
      const report = await api.restorePhrases(last.id, last.removed);
      // Only when it worked: a refused restore keeps what it could not put back.
      clearTimeout(undoTimer);
      undo = null;
      await reload(last.id);
      if (report.skipped > 0 && last.id === itemId) hint = t("phrases.restoreSkipped", { count: report.skipped });
    } catch (e) {
      problem = failure(e);
    }
  }

  /** The pen: highlights the selected text, or with none selected turns the marker on or off. */
  function useMarker() {
    if (locked) return void (hint = t("phrases.saveFirst"));
    const chosen = selection();
    if (chosen !== null && chosen !== "code" && storedForm(chosen)) {
      void act("highlight");
    } else {
      defaultColor.marker = !defaultColor.marker;
      if (defaultColor.marker) defaultColor.eraser = false;
    }
  }

  /** A click on a highlight opens its panel. A drag that ends there is a selection, not a click. */
  function clicked(event: MouseEvent) {
    const highlight = event.target instanceof Element ? event.target.closest<HTMLElement>("mark.phrase-mark") : null;
    if (!highlight?.dataset.phrase || !window.getSelection()?.isCollapsed) return;
    openFromMark(highlight);
  }

  /**
   * The other highlights drawn as one bar with this mark (see joinAcrossFormatting): a line with a bold name is two
   * highlights that look like one, so removing one must not leave the other behind. Only places of one phrase that are
   * not the same highlight, and that lose no note by going.
   */
  function joinedWith(mark: HTMLElement): Removal[] {
    if (!box) return [];
    const marks = [...box.querySelectorAll<HTMLElement>("mark.phrase-mark")];
    const at = marks.indexOf(mark);
    if (at < 0) return [];
    const links = (m: HTMLElement, side: string) => (m.dataset.join ?? "").split(" ").includes(side);
    let first = at;
    while (first > 0 && links(marks[first], "prev")) first--;
    let last = at;
    while (last < marks.length - 1 && links(marks[last], "next")) last++;
    const found = new Map<string, Removal>();
    for (const other of marks.slice(first, last + 1)) {
      if (other.dataset.phrase === mark.dataset.phrase && other.dataset.place === mark.dataset.place) continue;
      const entry = entryOf(other.dataset.phrase ?? "");
      if (!entry || other.dataset.place === undefined) continue;
      const place = entry.places[Number(other.dataset.place)];
      if (!place || (entry.meaning && entry.places.length <= 1)) continue;
      found.set(`${entry.norm}\u0000${other.dataset.place}`, { norm: entry.norm, place });
    }
    return [...found.values()];
  }

  /** Opens the panel of the highlight a mark shows, for the whole stretch of text it covers, not only the piece that shows. */
  function openFromMark(mark: HTMLElement) {
    if (!mark.dataset.phrase || !box) return;
    const range = document.createRange();
    range.selectNodeContents(mark);
    const shown = offsetsOf(box, range);
    openPanel(mark.dataset.phrase, mark.getBoundingClientRect(), {
      at: mark.dataset.from !== undefined && mark.dataset.to !== undefined ? { from: Number(mark.dataset.from), to: Number(mark.dataset.to) } : shown,
      place: mark.dataset.place === undefined ? undefined : Number(mark.dataset.place),
      joined: joinedWith(mark),
    });
  }

  /** Opens the panel of a highlight from its row in the list, which reaches one that shows nowhere on the page. */
  function openFromRow(phrase: string, row: Element) {
    const rect = row.closest("li")?.getBoundingClientRect() ?? row.getBoundingClientRect();
    openPanel(phrase, rect);
  }

  function openPanel(phrase: string, rect: DOMRect, extra: { at?: { from: number; to: number }; place?: number; joined?: Removal[] } = {}) {
    draft = entryOf(phrase)?.meaning ?? "";
    confirming = null;
    splitting = null;
    renameDraft = null;
    pop = placed(rect, { phrase, ...extra, count: box ? occurrences(box, phrase, effective) : 1 });
  }

  /**
   * Reads the phrases again, unless the person has moved on to another note meanwhile or asked again
   * since: an answer that comes late never replaces a newer one.
   */
  let reloads = 0;
  async function reload(id: number) {
    const ticket = ++reloads;
    const found = await api.notePhrases(id);
    if (id === itemId && ticket === reloads) phrases = found;
  }

  /** The mark of this phrase that a range starts in, if any. */
  function markOf(range: Range, phrase: string): HTMLElement | null {
    // Any mark of this phrase the range touches, so a drag that starts at a mark's edge still counts.
    for (const mark of box?.querySelectorAll<HTMLElement>("mark.phrase-mark") ?? []) {
      if (mark.dataset.phrase === phrase && range.intersectsNode(mark)) return mark;
    }
    return null;
  }

  /**
   * Highlight and Note mark this place of the text only (the panel can make a highlight apply everywhere).
   * A note on a text that was not highlighted makes a highlight first. The selection is stored as it was
   * selected.
   */
  async function act(action: "highlight" | "note") {
    problem = null;
    hint = null;
    if (locked) return void (hint = t("phrases.saveFirst"));
    const chosen = selection();
    if (chosen === "code") return void (hint = t("phrases.crossesCode"));
    if (chosen === null || !storedForm(chosen) || !box) return void (hint = t("phrases.none"));
    const live = currentRange();
    if (!live) return void (hint = t("phrases.none"));
    // A selection that starts or ends in the middle of a word takes in the whole word: highlights are of whole words.
    const range = snapToWords(live);
    const phrase = storedForm(range.toString().slice(0, 5000));
    if (!phrase) return void (hint = t("phrases.none"));
    // Too long to be one phrase: Highlight marks each piece of text in it instead.
    if (tooLong(phrase)) {
      if (action === "highlight") return void (await highlightParts(range));
      return void (hint = t("phrases.tooLong", { max: MAX_PHRASE }));
    }
    const rect = range.getBoundingClientRect();
    const where = offsetsOf(box, range);
    const existing = entryFor(phrase);
    // The stored text is sent when the phrase is already there, so a selection that differs only by
    // case or spacing changes that row and never makes a second one.
    const text = existing?.shown ?? phrase;
    const mark = existing ? markOf(range, existing.shown) : null;
    const here = !!existing && (existing.places.length === 0 || mark !== null);
    const id = itemId;
    // Which stored place the panel will be about, if the phrase is marked in some places only.
    let place = mark?.dataset.place === undefined ? undefined : Number(mark.dataset.place);
    // The place that was stored by this action: its index is looked up after the phrases are read again.
    let sent: { nth: number; before: string; after: string } | null = null;
    // A phrase that was not highlighted before: it starts in the default color.
    let created = false;
    try {
      if (!existing || (existing.places.length > 0 && !here)) {
        const found = placeAt(box, text, effective, where.from, where.to);
        if (!found) {
          // Across paragraphs or formatting there is no single place: Highlight marks each piece instead.
          if (action === "highlight" && !existing) return void (await highlightParts(range));
          return void (hint = t("phrases.placeNotFound"));
        }
        pop = null;
        await api.addPhrasePlace(id, text, found);
        sent = found;
        created = !existing;
      }
      pop = null;
      await reload(id);
      if (id !== itemId) return;
      if (created) await giveDefault(id, [text]);
      window.getSelection()?.removeAllRanges();
      if (action === "note") {
        const entry = phrases.find((p) => p.shown === text) ?? entryFor(text);
        if (entry) {
          draft = entry.meaning;
          confirming = null;
          if (sent) {
            const stored = sent;
            const index = entry.places.findIndex((p) => p.nth === stored.nth && p.before === stored.before && p.after === stored.after);
            place = index < 0 ? undefined : index;
          }
          pop = placed(rect, {
            phrase: entry.shown,
            at: where,
            place: entry.places.length > 0 ? place : undefined,
            count: occurrences(box, entry.shown, effective),
          });
        } else {
          hint = t("phrases.noteNotOpened");
        }
      }
    } catch (e) {
      problem = failure(e);
    }
  }

  async function saveNote() {
    const entry = pop?.phrase === undefined ? undefined : entryOf(pop.phrase);
    pop = null;
    if (!entry || draft.trim() === entry.meaning) return;
    problem = null;
    const id = itemId;
    try {
      await api.setPhraseMeaning(id, entry.norm, draft.trim());
      await reload(id);
    } catch (e) {
      problem = failure(e);
    }
  }

  const COLOR_NAMES = {
    yellow: "phrases.colorYellow",
    green: "phrases.colorGreen",
    blue: "phrases.colorBlue",
    pink: "phrases.colorPink",
    orange: "phrases.colorOrange",
    purple: "phrases.colorPurple",
  } as const;
  const COLOR_CHOICES: HighlightColor[] = ["", ...HIGHLIGHT_COLORS];
  const colorName = (color: HighlightColor) => (color === "" ? t("phrases.colorNone") : t(COLOR_NAMES[color]));

  async function setColor(phrase: string, color: HighlightColor) {
    const entry = entryOf(phrase);
    if (!entry || entry.color === color) return;
    problem = null;
    const id = itemId;
    try {
      await api.setPhraseColor(id, entry.norm, color);
      await reload(id);
    } catch (e) {
      problem = failure(e);
    }
  }

  /** Arrow keys move the choice in a group of colors, as in any group of radio buttons. */
  function colorKey(event: KeyboardEvent, current: HighlightColor, pick: (color: HighlightColor) => void) {
    const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const at = COLOR_CHOICES.indexOf(current);
    const next = COLOR_CHOICES[(at + step + COLOR_CHOICES.length) % COLOR_CHOICES.length];
    pick(next);
    const group = event.currentTarget instanceof Element ? event.currentTarget : null;
    queueMicrotask(() => group?.querySelectorAll<HTMLElement>("[role=radio]")[COLOR_CHOICES.indexOf(next)]?.focus());
  }

  /** Gives the color chosen as the default to phrases that were just highlighted, in one call. */
  async function giveDefault(id: number, texts: string[]) {
    const color = defaultColor.value;
    if (!color) return;
    const norms = texts.map((text) => entryFor(text)).filter((entry) => entry && entry.color === "").map((entry) => entry!.norm);
    if (norms.length === 0) return;
    await api.setPhraseColors(id, norms, color);
    await reload(id);
  }

  /** Switches a highlight between this place only and everywhere it appears; the note and color stay. */
  async function setScope(phrase: string, everywhere: boolean) {
    const entry = entryOf(phrase);
    if (!entry || !pop || !box) return;
    if (everywhere === (entry.places.length === 0)) return;
    problem = null;
    const id = itemId;
    const found = everywhere ? null : placeAt(box, phrase, effective, pop.at?.from ?? 0, pop.at?.to ?? 0);
    if (!everywhere && !found) return void (hint = t("phrases.placeNotFound"));
    try {
      await api.setPhraseScope(id, entry.norm, found);
      await reload(id);
      if (pop && id === itemId) pop = { ...pop, place: everywhere ? undefined : 0 };
    } catch (e) {
      problem = failure(e);
    }
  }

  /**
   * Removes the highlight of the panel: that one place if the phrase is marked in some places, else the
   * phrase. Taking off the last place takes the phrase with its note, so that asks twice, as a phrase does.
   */
  function askRemoveHere(phrase: string) {
    const entry = entryOf(phrase);
    if (!entry) return;
    const last = entry.places.length <= 1;
    if (entry.places.length > 0 && pop?.place !== undefined && !(last && entry.meaning && confirming !== phrase)) {
      void removePlace(phrase);
    } else {
      askRemove(phrase);
    }
  }

  async function removePlace(phrase: string) {
    const entry = entryOf(phrase);
    const place = pop?.place === undefined ? undefined : entry?.places[pop.place];
    // A place that is not there any more changes nothing: never turn it into removing the whole phrase.
    if (!entry || !place) {
      pop = null;
      return;
    }
    problem = null;
    const joined = pop?.joined ?? [];
    pop = null;
    confirming = null;
    const id = itemId;
    try {
      if (joined.length > 0) {
        const removed = await api.removeHighlights(id, [{ norm: entry.norm, place }, ...joined]);
        await reload(id);
        if (id === itemId) offerUndo(id, removed, removed.length);
        return;
      }
      await api.removePhrasePlace(id, entry.norm, place);
      await reload(id);
    } catch (e) {
      problem = failure(e);
    }
  }

  /**
   * Replaces a highlight with one highlight per word, each in its color. A highlight that applies
   * everywhere becomes words that apply everywhere; one marked in some places becomes words marked only in
   * that same stretch of text, and only that place of the phrase goes. Words that are already highlighted
   * are kept as they are. The phrase goes last, so a failure never loses it; its note goes with it, so a
   * phrase whose note would be lost asks twice.
   */
  async function splitHighlight(phrase: string) {
    const entry = entryOf(phrase);
    if (!entry || !box) return;
    const words = wordsOf(entry.shown);
    if (words.length < 2) return;
    const here = entry.places.length > 0 && pop?.place !== undefined ? entry.places[pop.place] : undefined;
    const at = pop?.at;
    const perPlace = entry.places.length > 0;
    // Only this place goes: the note stays unless it was the last one.
    const losesNote = !!entry.meaning && (!perPlace || entry.places.length <= 1);
    if (perPlace && (!here || !at)) return;
    if (losesNote && splitting !== phrase) {
      splitting = phrase;
      return;
    }
    problem = null;
    hint = null;
    pop = null;
    splitting = null;
    const id = itemId;
    try {
      if (!perPlace) {
        const fresh = words.filter((word) => !entryFor(word));
        if (fresh.length > 0) {
          await api.setNotePhrases(id, fresh, true);
          await reload(id);
          const norms = fresh.map((word) => entryFor(word)?.norm).filter((norm): norm is string => !!norm);
          if (entry.color && norms.length > 0) await api.setPhraseColors(id, norms, entry.color);
        }
        await api.setNotePhrases(id, [entry.shown], false);
      } else {
        // Each word of the stretch the highlight covers, at its own place in the text.
        const span = (box.textContent ?? "").slice(at!.from, at!.to);
        const created: string[] = [];
        for (const token of tokenize(span, effective)) {
          const word = storedForm(span.slice(token.start, token.end));
          if (!word) continue;
          const existing = entryFor(word);
          // A word that is already highlighted everywhere is already highlighted here.
          if (existing && existing.places.length === 0) continue;
          const found = placeAt(box, existing?.shown ?? word, effective, at!.from + token.start, at!.from + token.end);
          if (!found) continue;
          await api.addPhrasePlace(id, existing?.shown ?? word, found);
          if (!existing) created.push(word);
        }
        if (created.length > 0) {
          await reload(id);
          const norms = [...new Set(created.map((word) => entryFor(word)?.norm).filter((norm): norm is string => !!norm))];
          if (entry.color && norms.length > 0) await api.setPhraseColors(id, norms, entry.color);
        }
        await api.removePhrasePlace(id, entry.norm, here!);
      }
      await reload(id);
      if (id === itemId) hint = t("phrases.splitDone", { count: words.length });
    } catch (e) {
      problem = failure(e);
    }
  }

  /** Gives the highlight of the panel another text, keeping its note, color and places. */
  async function rename(phrase: string) {
    const entry = entryOf(phrase);
    const text = (renameDraft ?? "").trim();
    if (!entry || !text || !pop) return;
    if (text === entry.shown) {
      renameDraft = null;
      return;
    }
    problem = null;
    const id = itemId;
    try {
      await api.renamePhrase(id, entry.norm, text);
      await reload(id);
      renameDraft = null;
      const renamed = phrases.find((p) => p.norm === matchKeyOf(text)) ?? phrases.find((p) => p.shown === storedForm(text));
      if (pop && renamed && id === itemId) pop = { ...pop, phrase: renamed.shown };
    } catch (e) {
      problem = failure(e);
    }
  }
  /** The key a text is stored under, as far as the interface can tell: the one phrase it came from. */
  const matchKeyOf = (text: string) => matchKey(text, effective);

  /** A highlight marked in some places whose places were lost applies everywhere its text still appears. */
  async function recover(phrase: string) {
    // What is lost is decided by the text on the page: from text that is not saved it is not a reason to change anything.
    if (locked) return void (hint = t("phrases.saveFirst"));
    const entry = entryOf(phrase);
    if (!entry) return;
    problem = null;
    const id = itemId;
    try {
      await api.setPhraseScope(id, entry.norm, null);
      await reload(id);
    } catch (e) {
      problem = failure(e);
    }
  }

  /** Removes the highlights that no longer show, except those with a note, which are never removed in bulk. */
  async function removeLost() {
    if (locked) return void (hint = t("phrases.saveFirst"));
    const shownOnes = lost.filter((p) => !p.meaning).map((p) => p.shown);
    if (shownOnes.length === 0) return;
    problem = null;
    const id = itemId;
    try {
      for (let at = 0; at < shownOnes.length; at += MAX_WORDS) await api.setNotePhrases(id, shownOnes.slice(at, at + MAX_WORDS), false);
      await reload(id);
    } catch (e) {
      problem = failure(e);
    }
  }

  /** A phrase with a note is only removed on a second click, so the note is not lost by accident. */
  function askRemove(phrase: string) {
    if (entryOf(phrase)?.meaning && confirming !== phrase) {
      confirming = phrase;
      return;
    }
    remove(phrase);
  }

  async function remove(phrase: string) {
    problem = null;
    pop = null;
    confirming = null;
    const id = itemId;
    try {
      await api.setNotePhrases(id, [phrase], false);
      await reload(id);
    } catch (e) {
      problem = failure(e);
    }
  }

  // The buttons appear when a selection is finished, follow it when the page scrolls, and go when it ends.
  $effect(() => {
    if (!on) return;
    const hideIfEmpty = () => {
      if (pop?.phrase === undefined && (!window.getSelection() || window.getSelection()!.isCollapsed)) pop = null;
      keepInside();
    };
    // A selection that starts in the note and runs out of it (a drag past the end, a triple click on the last line)
    // is pulled back to the note's edge at once, so nothing outside is ever painted as selected, not only after
    // the mouse is let go.
    const keepInside = () => {
      const chosen = window.getSelection();
      if (!chosen || !box || chosen.rangeCount === 0 || chosen.isCollapsed) return;
      const anchor = chosen.anchorNode;
      const focus = chosen.focusNode;
      if (!anchor || !focus || !box.contains(anchor) || box.contains(focus)) return;
      const edge = document.createRange();
      edge.selectNodeContents(box);
      // Past the end of the note when the selection goes forward from where it began, before its start when it goes back.
      const range = chosen.getRangeAt(0);
      const forward = range.startContainer === anchor && range.startOffset === chosen.anchorOffset;
      chosen.extend(forward ? edge.endContainer : edge.startContainer, forward ? edge.endOffset : edge.startOffset);
    };
    // The panel goes when the click lands anywhere else, or when the page moves; a note that was typed
    // is kept. Escape cancels it, as it does anywhere else.
    const away = (event: Event) => {
      if (pop?.phrase === undefined) return;
      if (event.target instanceof Element && event.target.closest("[role=toolbar], mark.phrase-mark, [data-panel-opener]")) return;
      void saveNote();
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && pop) pop = null;
      else if (event.key === "Escape" && (defaultColor.marker || defaultColor.eraser)) {
        defaultColor.marker = false;
        defaultColor.eraser = false;
      }
    };
    const moved = (event?: Event) => (pop?.phrase !== undefined ? void saveNote() : refreshPop(event));
    document.addEventListener("click", away);
    document.addEventListener("keydown", escape);
    document.addEventListener("mouseup", refreshPop);
    document.addEventListener("keyup", refreshPop);
    document.addEventListener("selectionchange", hideIfEmpty);
    window.addEventListener("scroll", moved, true);
    window.addEventListener("resize", moved);
    return () => {
      document.removeEventListener("click", away);
      document.removeEventListener("keydown", escape);
      document.removeEventListener("mouseup", refreshPop);
      document.removeEventListener("keyup", refreshPop);
      document.removeEventListener("selectionchange", hideIfEmpty);
      window.removeEventListener("scroll", moved, true);
      window.removeEventListener("resize", moved);
      pop = null;
    };
  });

  /** A phrase as a button label: a long one is cut short, since it can be a whole sentence. */
  const short = (phrase: string) => (phrase.length > 40 ? `${phrase.slice(0, 39)}…` : phrase);

  // H highlights the selection and N adds a note to it, unless the person is typing.
  const KEYS: Record<string, "highlight" | "note"> = { h: "highlight", n: "note" };
  function onkey(event: KeyboardEvent) {
    // Delete or Backspace with a selection that holds highlights removes them, as the button does.
    if ((event.key === "Delete" || event.key === "Backspace") && pop?.targets && !pop.phrase) {
      if (event.repeat || event.isComposing || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
      if (event.target instanceof Element && event.target.closest("input, textarea, select, .cm-editor")) return;
      event.preventDefault();
      void removeSelected();
      return;
    }
    const action = KEYS[event.key.toLowerCase()];
    if (!action || event.repeat || event.isComposing || event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    if (event.target instanceof Element && event.target.closest("input, textarea, select, .cm-editor")) return;
    event.preventDefault();
    act(action);
  }
</script>

<!-- The colors to choose from: none and the palette, one checked; arrows move the choice. -->
{#snippet swatches(current: HighlightColor, pick: (color: HighlightColor) => void, labelledby: string)}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="flex flex-wrap gap-1.5" role="radiogroup" aria-labelledby={labelledby} onkeydown={(e) => colorKey(e, current, pick)}>
    {#each COLOR_CHOICES as choice (choice)}
      <button
        class="hl-color swatch"
        data-color={choice || undefined}
        role="radio"
        aria-checked={current === choice}
        aria-label={colorName(choice)}
        title={colorName(choice)}
        tabindex={current === choice ? 0 : -1}
        onclick={() => pick(choice)}
      >
        {#if choice === ""}<CircleDashed size={14} />{:else if current === choice}<Check size={14} />{/if}
      </button>
    {/each}
  </div>
{/snippet}

<!-- One highlight of the list: its text and note, and what can be done with it. -->
{#snippet chip(phrase: NotePhrase)}
  <li class="flex items-center gap-2 border-b border-line py-1.5 last:border-b-0">
    <input
      type="checkbox"
      class="shrink-0"
      checked={ticked.has(phrase.shown)}
      aria-label={t("phrases.selectRow", { phrase: short(phrase.shown) })}
      onclick={(e) => tickRow(phrase.shown, e.currentTarget.checked, e.shiftKey)}
    />
    <button class="m-0 min-w-0 flex-1 cursor-pointer break-words border-0 bg-transparent p-0 text-left text-inherit" data-panel-opener title={t("phrases.openPanel")} onclick={(event) => openFromRow(phrase.shown, event.currentTarget)}>
      {#if phrase.color}<span class="hl-color dot" data-color={phrase.color} role="img" aria-label={colorName(phrase.color)}></span>{/if}
      {phrase.shown}
      {#if phrase.meaning}<span class="text-muted"> — {phrase.meaning}</span>{/if}
      {#if phrase.places.length > 0}<small class="text-muted"> · {phrase.places.length === 1 ? t("phrases.placeOne") : t("phrases.placesMany", { count: phrase.places.length })}</small>{/if}
      <!-- A highlight that no longer shows is in the "Not in the text" group, which says so. -->
      {#if !absent.has(phrase.shown) && hiddenBy.has(phrase.shown) && !drawn.has(phrase.shown)}<small class="text-muted"> {t("phrases.hiddenBy", { phrase: hiddenBy.get(phrase.shown) ?? "" })}</small>{/if}
    </button>
    {#if !locked && absent.has(phrase.shown) && phrase.places.length > 0 && stillThere.has(phrase.shown)}
      <button class="btn shrink-0 whitespace-nowrap !px-2 !py-1 text-[.85rem]" title={t("phrases.recoverTitle")} onclick={() => recover(phrase.shown)}>{t("phrases.recover")}</button>
    {/if}
    <button
      class="tool-btn shrink-0"
      class:text-bad={confirming === phrase.shown}
      aria-label={confirming === phrase.shown ? t("phrases.unmarkConfirm") : t("phrases.remove", { phrase: short(phrase.shown) })}
      title={confirming === phrase.shown ? t("phrases.unmarkConfirm") : t("phrases.remove", { phrase: phrase.shown })}
      onclick={() => askRemove(phrase.shown)}
    >
      <X size={14} />
    </button>
  </li>
{/snippet}

{#if !on}
  <Markdown {source} />
  {#if problem}<p class="text-bad" role="alert">{problem.message}</p>{/if}
{:else}
<div class="mt-2">
  <div class="mb-2 flex flex-wrap items-center gap-2">
    <!-- The marker, as in any notes app: the pen highlights the selected text in its color (and with nothing selected it
         stays on, highlighting every selection you make until it is turned off); the arrow opens the palette. -->
    <div class="relative inline-flex" bind:this={colorBox}>
      <button
        class="btn !gap-1 !rounded-r-none !px-2 !py-1.5"
        class:active={defaultColor.marker}
        aria-pressed={defaultColor.marker}
        aria-label={t("phrases.marker")}
        title={t("phrases.markerTitle")}
        onmousedown={(e) => e.preventDefault()}
        onclick={useMarker}
      >
        <span class="hl-color pen" data-color={defaultColor.value || undefined} aria-hidden="true"><Highlighter size={16} /></span>
      </button>
      <button
        class="btn !-ml-px !rounded-none !px-1.5 !py-1.5"
        aria-haspopup="true"
        aria-expanded={pickingColor}
        aria-label={t("phrases.defaultColor")}
        title={t("phrases.defaultColorTitle")}
        onclick={() => (pickingColor = !pickingColor)}
      >
        <ChevronDown size={14} />
      </button>
      <!-- The eraser is a tool, not a color: it sits in the same group as the pen, joined to it. -->
      <button
        class="btn !-ml-px !gap-1 !rounded-l-none !px-2 !py-1.5"
        class:active={defaultColor.eraser}
        aria-pressed={defaultColor.eraser}
        aria-label={t("phrases.eraser")}
        title={t("phrases.eraserTitle")}
        onmousedown={(e) => e.preventDefault()}
        onclick={toggleEraser}
      >
        <Eraser size={16} />
      </button>
      {#if pickingColor}
        <div class="absolute left-0 top-full z-40 mt-1 w-max rounded-lg border border-line bg-panel p-2 shadow-lg">
          <span class="sr-only" id="default-color-label">{t("phrases.defaultColor")}</span>
          {@render swatches(defaultColor.value, (color) => { setDefaultColor(color); pickingColor = false; }, "default-color-label")}
        </div>
      {/if}
    </div>
  </div>
  <p class="text-muted m-0 text-[.8rem]">{t("phrases.key")}</p>
  {#if hint}<p class="text-muted" role="status">{hint}</p>{/if}
  {#if undo && undo.id === itemId}
    <!-- Floats over the page, at the bottom of the window: it takes no room in the note, so nothing moves when it comes or goes. -->
    <div
      class="phrase-undo fixed bottom-5 left-1/2 z-50 flex max-w-[calc(100vw-2rem)] -translate-x-1/2 items-center gap-3 rounded-lg border border-line px-4 py-2.5 shadow-lg"
      style="background: var(--panel); color: var(--text);"
      role="status"
    >
      <span>{undo.trimmed ? t("phrases.trimmedN", { count: undo.count }) : undo.added ? t("phrases.partsDone", { count: undo.count }) : undo.count === 1 ? t("phrases.removedOne") : t("phrases.removedN", { count: undo.count })}</span>
      <button class="btn-primary !px-3 !py-1 text-[.9rem]" onclick={restoreRemoved}>{t("phrases.undo")}</button>
    </div>
  {/if}
  {#if problem}<p class="text-bad" role="alert">{problem.message}</p>{/if}

  <!-- Focusable so the arrow keys scroll it and H and N work while reading. -->
  <!-- The note card is a mouse cue only: the marks are not focusable, and the note is read and edited in the highlight's panel. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex, a11y_mouse_events_have_key_events -->
  <div
    role="region"
    aria-label={t("phrases.region")}
    tabindex="0"
    bind:this={box}
    onkeydown={onkey}
    onmousedown={(event) => {
      // Alt+click on a highlight must not start a selection.
      if (event.altKey && event.target instanceof Element && event.target.closest("mark.phrase-mark")) event.preventDefault();
    }}
    onclick={(event) => {
      hideTip();
      const alt = event.altKey && event.target instanceof Element ? event.target.closest<HTMLElement>("mark.phrase-mark") : null;
      if (alt) return void altRemove(alt);
      clicked(event);
    }}
    onmouseover={hover}
    onmouseout={unhover}
    onmouseleave={hideTip}
  ><Markdown
      {source}
      phrases={shown}
      places={placesMap}
      {colors}
      {notes}
      onMarked={(report) => {
        hiddenBy = report.hiddenBy;
        void heal(report.healed);
      }}
      lang={effective}
      onCoverage={() => {
        drawn = new Set([...(box?.querySelectorAll<HTMLElement>("mark.phrase-mark") ?? [])].map((m) => m.dataset.phrase ?? ""));
      }}
    /></div>

  {#if tip}
    <!-- The note of the highlight under the mouse: it takes no clicks, so the highlight stays the target. -->
    <div
      role="tooltip"
      class="phrase-tip pointer-events-none fixed z-50 w-max max-w-[min(24rem,calc(100vw-2rem))] break-words rounded-lg border border-line px-3 py-2 text-[.95rem] leading-snug shadow-lg"
      use:fit={tip}
      style="left: {tip.x}px; top: {tip.y}px; transform: translate(-50%, {tip.below ? '0' : '-100%'}); background: var(--panel); color: var(--text);"
    >
      <!-- The label says what the text is: the note written for this highlight. -->
      <div class="mb-1 flex items-center gap-1.5 text-[.7rem] font-semibold uppercase tracking-wide text-accent"><MessageSquare size={12} aria-hidden="true" /> {t("phrases.noteBtn")}</div>
      <div class="phrase-tip-text whitespace-pre-wrap">{tip.text}</div>
    </div>
  {/if}

  {#if pop}
    <!-- After the text in the tab order. A press must not take the selection away before it is read. -->
    <div
      role="toolbar"
      aria-label={t("phrases.popup")}
      class="phrase-toolbar fixed z-50 flex w-max max-w-[calc(100vw-1rem)] gap-1.5 rounded-lg border border-line p-2.5 shadow-lg [&_button]:whitespace-nowrap [&_svg]:shrink-0"
      use:fit={pop}
      style="left: {pop.x}px; top: {pop.y}px; transform: translate(-50%, {pop.below ? '0' : '-100%'}); background: var(--bg);"
    >
      {#if pop.phrase !== undefined}
        {@const phrase = pop.phrase}
        <div class="flex w-[22rem] max-w-[calc(100vw-3rem)] flex-col gap-2.5">
          <label class="m-0 block text-[.8rem] text-muted">
            {t("phrases.meaning")}
            <input
              class="field mt-1.5 block w-full"
              type="text"
              maxlength="500"
              bind:value={draft}
              use:focusOnMount
              onkeydown={(e) => {
                if (e.key === "Enter" && !e.isComposing) {
                  e.preventDefault();
                  saveNote();
                }
              }}
            />
          </label>
          <div class="text-[.8rem] text-muted" id="phrase-color-label">{t("phrases.colorLabel")}</div>
          {@render swatches(entryOf(phrase)?.color ?? "", (color) => setColor(phrase, color), "phrase-color-label")}
          {#if !locked && pop.at && entryOf(phrase) && ((pop.count ?? 1) > 1 || entryOf(phrase)!.places.length > 0)}
            {@const everywhere = entryOf(phrase)!.places.length === 0}
            <div class="text-[.8rem] text-muted" id="phrase-where-label">{t("phrases.whereLabel")}</div>
            <div class="grid grid-cols-2 gap-1.5" role="radiogroup" aria-labelledby="phrase-where-label">
              <button class="btn" class:active={!everywhere} role="radio" aria-checked={!everywhere} tabindex={!everywhere ? 0 : -1} title={t("phrases.whereHereTitle")} onclick={() => setScope(phrase, false)}>
                {t("phrases.whereHere")}
              </button>
              <button class="btn" class:active={everywhere} role="radio" aria-checked={everywhere} tabindex={everywhere ? 0 : -1} title={t("phrases.whereAllTitle")} onclick={() => setScope(phrase, true)}>
                {t("phrases.whereAll", { count: pop.count ?? 1 })}
              </button>
            </div>
          {/if}
          {#if renameDraft === null}
            <button class="btn w-full justify-start" onclick={() => (renameDraft = entryOf(phrase)?.shown ?? phrase)}><Pencil size={16} /> {t("phrases.rename")}</button>
          {:else}
            <div class="flex gap-1.5">
              <input
                class="field block w-full"
                type="text"
                maxlength="200"
                aria-label={t("phrases.renameLabel")}
                bind:value={renameDraft}
                use:focusOnMount
                onkeydown={(e) => {
                  if (e.key === "Enter" && !e.isComposing) {
                    e.preventDefault();
                    void rename(phrase);
                  }
                }}
              />
              <button class="btn" onclick={() => rename(phrase)}>{t("phrases.renameDo")}</button>
            </div>
          {/if}
          {#if !locked && wordsOf(phrase).length > 1 && (entryOf(phrase)?.places.length === 0 || pop.at)}
            <button
              class="btn w-full justify-start"
              class:text-bad={splitting === phrase}
              title={splitting === phrase ? t("phrases.splitConfirm") : t("phrases.splitTitle")}
              onclick={() => splitHighlight(phrase)}
            >
              <WholeWord size={16} /> {splitting === phrase ? t("phrases.splitConfirm") : t("phrases.split")}
            </button>
          {/if}
          <div class="flex gap-1.5">
            <button class="btn-primary" disabled={draft.trim() === (entryOf(phrase)?.meaning ?? "")} onclick={saveNote}><Check size={16} /> {t("common.save")}</button>
            <button
              class="btn ml-auto"
              class:text-bad={confirming === phrase}
              title={confirming === phrase ? t("phrases.unmarkConfirm") : t("phrases.remove", { phrase: short(phrase) })}
              onclick={() => askRemoveHere(phrase)}
            >
              <X size={16} /> {confirming === phrase ? t("phrases.confirmShort") : t("phrases.unmarkShort")}
            </button>
          </div>
        </div>
      {:else}
        <button class="btn" class:active={pop.on} aria-pressed={!!pop.on} title={t("phrases.highlightTitle")} onmousedown={(e) => e.preventDefault()} onclick={() => act("highlight")} aria-keyshortcuts="H">
          <Highlighter size={16} /> {t("phrases.highlight")}
        </button>
        {#if !pop.long}
        <button class="btn" title={t("phrases.noteTitle")} onmousedown={(e) => e.preventDefault()} onclick={() => act("note")} aria-keyshortcuts="N">
          <MessageSquare size={16} /> {t("phrases.noteBtn")}
        </button>
        {/if}
        {#if pop.targets}
          {@const targets = pop.targets}
          {@const count = targets.removals.length}
          <button
            class="btn"
            class:text-bad={confirmingRemoval}
            title={confirmingRemoval
              ? t("phrases.removeInConfirm", { count, notes: targets.notes })
              : [t("phrases.removeInTitle", { count }), targets.elsewhere ? t("phrases.removeInElsewhere", { count: targets.elsewhere }) : "", targets.partial ? t("phrases.removeInPartial", { count: targets.partial }) : ""].filter(Boolean).join(" ")}
            onmousedown={(e) => e.preventDefault()}
            onclick={removeSelected}
            aria-keyshortcuts="Delete"
          >
            <Eraser size={16} /> {confirmingRemoval ? t("phrases.confirmShort") : count === 1 ? t("phrases.removeInOne") : t("phrases.removeIn", { count })}
          </button>
        {/if}
      {/if}
    </div>
  {/if}

  {#if phrases.length}
    <details class="mt-2">
      <summary>{t("phrases.list", { count: phrases.length })}</summary>
      <!-- Several at once: tick rows (Shift ticks a range), narrow the list with the filter, and remove what is ticked. -->
      <div class="mt-1.5 flex flex-wrap items-center gap-2">
        <label class="m-0 inline-flex items-center gap-1.5 text-[.85rem]">
          <input
            type="checkbox"
            checked={visible.length > 0 && tickedVisible.length === visible.length}
            indeterminate={tickedVisible.length > 0 && tickedVisible.length < visible.length}
            onchange={(e) => tickAll(e.currentTarget.checked)}
          />
          {t("phrases.selectAll")}
        </label>
        <input class="field !w-40 !py-0.5 text-[.85rem]" type="search" bind:value={filter} placeholder={t("phrases.filter")} aria-label={t("phrases.filter")} />
        {#if tickedVisible.length > 0 && !locked}
          <button class="btn !px-2 !py-0.5 text-[.85rem]" class:text-bad={confirmingList} onclick={removeTicked}>
            <Eraser size={14} /> {confirmingList ? t("phrases.confirmShort") : t("phrases.removeSelected", { count: tickedVisible.length })}
          </button>
        {/if}
      </div>
      {#if listed.length}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="m-0 mt-1.5 flex max-h-48 list-none flex-col overflow-y-auto [scrollbar-gutter:stable] p-0 pr-1" tabindex="0" aria-label={t("phrases.list", { count: listed.length })}>
          {#each listed.filter(matching) as phrase (phrase.shown)}{@render chip(phrase)}{/each}
        </ul>
      {/if}
      {#if lost.length}
        <p class="text-muted m-0 mt-1.5 flex flex-wrap items-center gap-2 text-[.8rem]">
          {t("phrases.listLost", { count: lost.length })}
          {#if !locked && lost.some((p) => !p.meaning)}
            <button class="btn !px-2 !py-0.5 text-[.8rem]" onclick={removeLost}>{t("phrases.removeLost")}</button>
          {/if}
        </p>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <ul class="m-0 flex max-h-48 list-none flex-col overflow-y-auto p-0 pt-1 pr-1 [scrollbar-gutter:stable]" tabindex="0" aria-label={t("phrases.listLost", { count: lost.length })}>
          {#each lost.filter(matching) as phrase (phrase.shown)}{@render chip(phrase)}{/each}
        </ul>
      {/if}
    </details>
  {/if}
</div>
{/if}
