<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import CircleDashed from "@lucide/svelte/icons/circle-dashed";
  import Copy from "@lucide/svelte/icons/copy";
  import Eraser from "@lucide/svelte/icons/eraser";
  import Highlighter from "@lucide/svelte/icons/highlighter";
  import ListIcon from "@lucide/svelte/icons/list";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import WholeWord from "@lucide/svelte/icons/whole-word";
  import X from "@lucide/svelte/icons/x";
  import { tick, untrack } from "svelte";
  import { failure, HIGHLIGHT_COLORS, type Failure, type HighlightColor, type HighlightNote } from "./api";
  import { useApi } from "./context";
  import { defaultColor, setDefaultColor } from "./defaultColor.svelte";
  import { type Edit, changeMarker, countOccurrences, erase, paint, paintEvery, plainPosition, removeMarker, removeMarkers, splitMarker, wordCount } from "./highlightEdits";
  import { type Marker, newHighlightId, parseMarkers, stripIds } from "./highlightSyntax";
  import { t } from "./i18n.svelte";
  import Markdown from "./Markdown.svelte";
  import { render } from "./markdown";
  import { sourceRange } from "./sourceMap";

  // A note's text with its highlights. A highlight is part of the Markdown (`==text==`), so every change here is
  // a new text for the note, which `change` stores (and the parent then gives back as `source`).
  // `itemId` is the saved note: its highlights' notes are kept in the database under the ids in the text, so they never
  // leave with the text. A new note that is not saved yet has none, and gets no notes until it is.
  let {
    source,
    change,
    itemId,
    draftNotes,
    onNotes,
  }: {
    source: string;
    change: (body: string) => Promise<void>;
    itemId?: number;
    // In the editor the text is a draft, so notes are not stored until the note is saved: they are handed to `onNotes`
    // and shown from `draftNotes` over what is stored.
    draftNotes?: ReadonlyMap<string, string>;
    onNotes?: (list: HighlightNote[]) => void;
  } = $props();
  const api = useApi();

  /** The most characters a note has (`MAX_TEXT` in core): markers and notes count. */
  const MAX_BODY = 20_000;

  let box = $state<HTMLDivElement>();
  let problem = $state<Failure | null>(null);
  let hint = $state<string | null>(null);
  let busy = false;
  const markers = $derived(parseMarkers(source));
  // The notes by highlight id, read when the note opens and kept in step with what is stored.
  let stored = $state<Map<string, string>>(new Map());
  // What the notes are now: the stored ones, with the draft's changes over them.
  const notes = $derived.by(() => {
    const all = new Map(stored);
    for (const [id, note] of draftNotes ?? []) {
      if (note) all.set(id, note);
      else all.delete(id);
    }
    return all;
  });
  // Set while the notes are being read, so an edit made at once waits for them.
  let loading: Promise<void> = Promise.resolve();
  $effect(() => {
    const id = itemId;
    if (id === undefined) {
      stored = new Map();
      return;
    }
    let current = true;
    loading = api
      .highlightNotes(id)
      .then((list) => {
        if (current) stored = new Map(list.map((n) => [n.id, n.note]));
      })
      .catch((e) => {
        if (current) problem = failure(e);
      });
    return () => {
      current = false;
    };
  });
  // The badge of a highlight is for the ones whose note exists, which only this component knows.
  $effect(() => {
    void source;
    void notes;
    void tick().then(() => {
      for (const m of box?.querySelectorAll<HTMLElement>("mark.hl[data-id]") ?? []) {
        if (notes.get(m.dataset.id ?? "")) m.setAttribute("data-note", "");
        else m.removeAttribute("data-note");
      }
    });
  });
  /** Stores notes, or hands them to the editor, which keeps them until the note is saved. */
  async function writeNotes(list: HighlightNote[]) {
    if (itemId === undefined || list.length === 0) return;
    if (onNotes) {
      onNotes(list);
      return;
    }
    await api.setHighlightNotes(itemId, list);
    const next = new Map(stored);
    for (const n of list) {
      if (n.note) next.set(n.id, n.note);
      else next.delete(n.id);
    }
    stored = next;
  }
  const noteOf = (m: Marker | undefined) => (m?.id ? (notes.get(m.id) ?? "") : "");
  // A removal that would lose a note asks twice: the key says which button asked.
  let confirming = $state<string | null>(null);
  let filter = $state("");
  // The list of highlights is a window of its own, opened from the buttons above the text.
  let listOpen = $state(false);
  /** Opens the window as a modal dialog and closes it with the element. */
  function modal(node: HTMLDialogElement) {
    if (!node.open) node.showModal();
    return {
      destroy() {
        if (node.open) node.close();
      },
    };
  }
  $effect(() => {
    if (markers.length === 0) listOpen = false;
  });
  /** Goes to a highlight from the list: the window closes and its panel opens on the highlight. */
  async function openFromList(index: number) {
    listOpen = false;
    await tick();
    const mark = box?.querySelector<HTMLElement>(`mark[data-i="${index}"]`);
    mark?.scrollIntoView?.({ block: "center" });
    if (mark) openPanel(index, mark.getBoundingClientRect());
  }

  // Where the buttons float, and the panel of a highlight when `index` is given.
  let pop = $state<{ x: number; y: number; bottom: number; below: boolean; index?: number; overlapping?: number[]; every?: number; text?: string } | null>(null);
  let draft = $state("");
  let pickingColor = $state(false);
  let colorBox = $state<HTMLElement>();
  // What the last change replaced, kept for ten seconds so Undo can put it back.
  let undo = $state<{ body: string; wrote: string; count: number; kind: "removed" | "added" | "changed"; notes: HighlightNote[] } | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;
  let ticked = $state<Set<number>>(new Set());
  let tip = $state<{ x: number; y: number; bottom: number; below: boolean; text: string } | null>(null);
  let tipTimer: ReturnType<typeof setTimeout> | undefined;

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
  /** Whether a highlight shows with the filter: its text or its note has the words typed. */
  const matching = (m: Marker) => {
    const wanted = filter.trim().toLowerCase();
    return !wanted || textOf(m).toLowerCase().includes(wanted) || noteOf(m).toLowerCase().includes(wanted);
  };
  const textOf = (m: Marker) => source.slice(m.textFrom, m.textTo);
  const short = (text: string) => (text.length > 40 ? `${text.slice(0, 39)}…` : text);
  const focusOnMount = (node: HTMLElement) => node.focus({ preventScroll: true });

  /** Keeps the floating buttons inside the window. */
  function fit(node: HTMLElement, where: { bottom: number; below: boolean } | null) {
    let anchor = where;
    const place = () => {
      let rect = node.getBoundingClientRect();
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

  /** The selection cut to the text of this note, or `null` if it has none of it. */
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

  /** The element that holds the rendered Markdown, which the mapping to the source works on. */
  const rendered = () => (box?.querySelector<HTMLElement>(".md") ?? box) as HTMLElement;

  /** What is selected in the note, in whole words, as a range of the source; `null` if it cannot be placed. */
  function selected(): { range: Range; from: number; to: number } | null {
    const live = currentRange();
    if (!live || !box) return null;
    const range = snapToWords(live);
    const where = sourceRange(rendered(), source, range);
    return where ? { range, ...where } : null;
  }

  const placed = (rect: DOMRect, extra: Partial<NonNullable<typeof pop>> = {}) => {
    const below = rect.top < 56;
    const x = Math.min(Math.max(rect.left + rect.width / 2, 100), Math.max(100, window.innerWidth - 100));
    return { x, y: below ? rect.bottom + 8 : rect.top - 8, bottom: rect.bottom, below, ...extra };
  };

  /** What the visible text of a body is: an edit must never change it. */
  function visibleText(body: string): string {
    const holder = document.createElement("div");
    holder.innerHTML = render(body);
    return holder.textContent ?? "";
  }

  const REFUSED: Record<string, string> = {
    none: "phrases.cannotHere",
    limit: "phrases.tooMany",
    touching: "phrases.touching",
    invalid: "phrases.cannotHere",
  };

  /** Stores an edit: refused ones say why, and one that would change the visible text is never stored. */
  async function apply(edit: Edit, kind: "removed" | "added" | "changed", count: number, written: HighlightNote[] = []): Promise<boolean> {
    if (busy) return false;
    problem = null;
    hint = null;
    if (!edit.ok) {
      hint = t(REFUSED[edit.reason] as "phrases.cannotHere");
      return false;
    }
    if ([...edit.body].length > MAX_BODY) {
      hint = t("phrases.tooLarge");
      return false;
    }
    if (edit.body !== source && visibleText(edit.body) !== visibleText(source)) {
      hint = t("phrases.cannotHere");
      return false;
    }
    busy = true;
    const before = source;
    try {
      // An edit made at once waits for the notes to be read, so a cut highlight does not lose its note.
      await loading;
      // A highlight cut in two: the new piece gets a copy of the note, stored before the text that names it.
      const toStore = [...written, ...edit.copies.map((c) => ({ id: c.to, note: notes.get(c.from) ?? "" })).filter((n) => n.note)];
      // What they were, so Undo can put them back.
      // A highlight the edit takes out of the text loses its note when the text is saved, so Undo gets it back too.
      const named = new Set(parseMarkers(edit.body).map((m) => m.id).filter(Boolean));
      const lost = markers.filter((m) => m.id && !named.has(m.id) && notes.get(m.id)).map((m) => ({ id: m.id, note: notes.get(m.id) ?? "" }));
      const wanted = new Map<string, string>();
      for (const n of [...toStore.map((x) => ({ id: x.id, note: notes.get(x.id) ?? "" })), ...lost]) if (!wanted.has(n.id)) wanted.set(n.id, n.note);
      const previous = [...wanted].map(([id, note]) => ({ id, note }));
      await writeNotes(toStore);
      if (edit.body === source) {
        // A note changed and the text did not: Undo puts the old note back.
        if (previous.length > 0) {
          clearTimeout(undoTimer);
          undo = { body: source, wrote: source, count, kind, notes: previous };
          undoTimer = setTimeout(() => (undo = null), 10_000);
        }
        return true;
      }
      await change(edit.body);
      // The result is the thing to look at: a selection left over would hide it.
      window.getSelection()?.removeAllRanges();
      clearTimeout(undoTimer);
      undo = { body: before, wrote: edit.body, count, kind, notes: previous };
      undoTimer = setTimeout(() => (undo = null), 10_000);
      return true;
    } catch (e) {
      problem = failure(e);
      return false;
    } finally {
      busy = false;
    }
  }

  async function undoLast() {
    const last = undo;
    // Only while the note is still as this change left it: older text never replaces a newer change.
    if (!last || busy || last.wrote !== source) return;
    busy = true;
    problem = null;
    try {
      // The notes go back first: the text names them.
      await writeNotes(last.notes);
      if (last.body !== source) await change(last.body);
      clearTimeout(undoTimer);
      undo = null;
    } catch (e) {
      problem = failure(e);
    } finally {
      busy = false;
    }
  }

  /** The highlights that cover or touch the source range [from, to). */
  const overlapping = (from: number, to: number) => markers.flatMap((m, i) => (m.textFrom < to && m.textTo > from ? [i] : []));

  /** Highlight (toggling off what is already highlighted) or Note: add a note to the highlight of the selection. */
  async function act(action: "highlight" | "note") {
    const chosen = selected();
    if (!chosen) {
      hint = t("phrases.cannotHere");
      return;
    }
    const { from, to } = chosen;
    const covering = markers.findIndex((m) => m.textFrom <= from && to <= m.textTo);
    const before = source;
    pop = null;
    if (action === "highlight" && covering >= 0) {
      await apply(erase(source, from, to), "removed", 1);
      return;
    }
    if (covering < 0) {
      const ok = await apply(paint(source, from, to, defaultColor.value), "added", 1);
      if (!ok || action === "highlight") return;
    }
    if (action === "note") {
      await tick();
      // The highlight that now holds the position the selection started at (the markers moved the text on).
      const start = plainPosition(before, from);
      const index = parseMarkers(source).findIndex((m) => plainPosition(source, m.textFrom) <= start && start < plainPosition(source, m.textTo));
      const mark = index >= 0 ? box?.querySelector<HTMLElement>(`mark[data-i="${index}"]`) : null;
      if (mark) openPanel(index, mark.getBoundingClientRect());
    }
  }

  /** Highlights every occurrence of the selected words in the note, in the pen's color. */
  async function highlightEvery() {
    const text = pop?.text;
    pop = null;
    if (!text) return;
    await apply(paintEvery(source, text, defaultColor.value), "added", 1);
  }

  async function eraseSelection() {
    const chosen = selected();
    if (!chosen) return;
    pop = null;
    if (overlapping(chosen.from, chosen.to).length === 0) return;
    await apply(erase(source, chosen.from, chosen.to), "removed", overlapping(chosen.from, chosen.to).length);
  }

  async function removeSelected() {
    const chosen = pop?.overlapping;
    if (!chosen?.length) return;
    if (chosen.some((i) => noteOf(markers[i])) && confirming !== "selection") {
      confirming = "selection";
      return;
    }
    confirming = null;
    pop = null;
    await apply(removeMarkers(source, chosen), "removed", chosen.length);
  }

  /** Shows the buttons next to the selection, or paints or erases at once when the pen or the eraser is on. */
  function refreshPop(event?: Event) {
    if (event instanceof KeyboardEvent && (event.key === "Delete" || event.key === "Backspace")) return;
    if (event?.target instanceof Element && event.target.closest("[role=toolbar]")) return;
    const live = currentRange();
    if (!live) {
      if (pop?.index === undefined) pop = null;
      return;
    }
    const range = snapToWords(live);
    // A selection that ran past the note is cut back to it, so no bar is painted below the card.
    const chosen = window.getSelection();
    if (chosen && chosen.rangeCount > 0) {
      const now = chosen.getRangeAt(0);
      if (now.compareBoundaryPoints(Range.START_TO_START, live) !== 0 || now.compareBoundaryPoints(Range.END_TO_END, live) !== 0) {
        const forward = now.startContainer === chosen.anchorNode && now.startOffset === chosen.anchorOffset;
        if (forward) chosen.setBaseAndExtent(live.startContainer, live.startOffset, live.endContainer, live.endOffset);
        else chosen.setBaseAndExtent(live.endContainer, live.endOffset, live.startContainer, live.startOffset);
      }
    }
    if (!range.toString().trim()) {
      pop = null;
      return;
    }
    if (event?.type === "mouseup" && !(event as MouseEvent).altKey) {
      if (defaultColor.eraser) {
        pop = null;
        void eraseSelection();
        return;
      }
      if (defaultColor.marker) {
        void act("highlight");
        return;
      }
    }
    const where = box ? sourceRange(rendered(), source, range) : null;
    const text = where ? source.slice(where.from, where.to) : "";
    const every = text && !text.includes("\n") ? countOccurrences(source, text) : 0;
    pop = placed(range.getBoundingClientRect(), { overlapping: where ? overlapping(where.from, where.to) : [], every: every > 1 ? every : undefined, text });
  }

  function openPanel(index: number, rect: DOMRect) {
    const m = markers[index];
    if (!m) return;
    draft = noteOf(m);
    confirming = null;
    pop = placed(rect, { index });
  }

  function clicked(event: MouseEvent) {
    const mark = event.target instanceof Element ? event.target.closest<HTMLElement>("mark.hl") : null;
    if (!mark?.dataset.i || !window.getSelection()?.isCollapsed) return;
    openPanel(Number(mark.dataset.i), mark.getBoundingClientRect());
  }

  async function saveNote() {
    const index = pop?.index;
    const text = draft.trim();
    pop = null;
    const marker = index === undefined ? undefined : markers[index];
    if (index === undefined || !marker || text === noteOf(marker)) return;
    if (itemId === undefined) {
      hint = t("phrases.saveNoteFirst");
      return;
    }
    // No note: the highlight forgets its id too. A note: the highlight gets an id the first time.
    if (!text) {
      await apply(changeMarker(source, index, { id: "" }), "changed", 1, [{ id: marker.id, note: "" }]);
      return;
    }
    const id = marker.id || newHighlightId(new Set(markers.map((m) => m.id).filter(Boolean)));
    const edit: Edit = marker.id ? { ok: true, body: source, count: markers.length, copies: [] } : changeMarker(source, index, { id });
    await apply(edit, "changed", 1, [{ id, note: text }]);
  }

  async function setColor(index: number, color: HighlightColor) {
    if (!markers[index] || markers[index].color === color) return;
    const keep = pop;
    if (await apply(changeMarker(source, index, { color }), "changed", 1)) pop = keep;
  }

  async function removeHere(index: number, key = "panel") {
    // A highlight with a note is removed on a second click, so the note is not lost by accident.
    if (noteOf(markers[index]) && confirming !== key) {
      confirming = key;
      return;
    }
    confirming = null;
    pop = null;
    await apply(removeMarker(source, index), "removed", 1);
  }

  async function splitHere(index: number) {
    pop = null;
    const edit = splitMarker(source, index);
    const words = edit.ok ? edit.count - (markers.length - 1) : 0;
    if (await apply(edit, "changed", 1)) hint = t("phrases.splitDone", { count: words });
  }

  async function removeTicked() {
    const list = [...ticked];
    if (list.some((i) => noteOf(markers[i])) && confirming !== "ticked") {
      confirming = "ticked";
      return;
    }
    confirming = null;
    ticked = new Set();
    await apply(removeMarkers(source, list), "removed", list.length);
  }

  function tickRow(index: number, on: boolean) {
    const next = new Set(ticked);
    if (on) next.add(index);
    else next.delete(index);
    ticked = next;
  }

  // "Copied" is a small tooltip on the button for a moment, not a message in the page.
  let copied = $state(false);
  let copiedTimer: ReturnType<typeof setTimeout> | undefined;
  async function copyWithoutNotes() {
    hint = null;
    problem = null;
    try {
      await navigator.clipboard.writeText(stripIds(source));
      copied = true;
      clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => (copied = false), 1600);
    } catch (e) {
      problem = failure(e);
    }
  }

  function useMarker() {
    if (selected()) void act("highlight");
    else {
      defaultColor.marker = !defaultColor.marker;
      if (defaultColor.marker) defaultColor.eraser = false;
    }
  }
  const toggleEraser = () => {
    defaultColor.eraser = !defaultColor.eraser;
    if (defaultColor.eraser) defaultColor.marker = false;
    pickingColor = false;
  };

  // The note of a highlight, shown next to it while the mouse is over it.
  const noted = (event: Event) => (event.target instanceof Element ? event.target.closest<HTMLElement>("mark.hl[data-id]") : null);
  function hover(event: MouseEvent) {
    const mark = noted(event);
    if (!mark) return;
    clearTimeout(tipTimer);
    tipTimer = setTimeout(() => {
      const text = notes.get(mark.dataset.id ?? "");
      if (!text || !mark.isConnected) return;
      const rect = mark.getBoundingClientRect();
      const below = rect.top < 96;
      tip = { x: Math.min(Math.max(rect.left + rect.width / 2, 130), Math.max(130, window.innerWidth - 130)), y: below ? rect.bottom + 8 : rect.top - 8, bottom: rect.bottom, below, text };
    }, 90);
  }
  function unhover(event: MouseEvent) {
    const to = event.relatedTarget instanceof Element ? event.relatedTarget.closest<HTMLElement>("mark.hl[data-id]") : null;
    if (to && to.dataset.id === noted(event)?.dataset.id) return;
    clearTimeout(tipTimer);
    tip = null;
  }
  const hideTip = () => {
    clearTimeout(tipTimer);
    tip = null;
  };

  function colorKey(event: KeyboardEvent, current: HighlightColor, pick: (color: HighlightColor) => void) {
    const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const at = COLOR_CHOICES.indexOf(current);
    pick(COLOR_CHOICES[(at + step + COLOR_CHOICES.length) % COLOR_CHOICES.length]);
  }

  $effect(() => {
    const hideIfEmpty = () => {
      const chosen = window.getSelection();
      if (pop?.index === undefined && (!chosen || chosen.isCollapsed)) pop = null;
      // A selection dragged past the note is pulled back to its edge, so nothing outside is ever painted selected.
      if (!chosen || !box || chosen.rangeCount === 0 || chosen.isCollapsed) return;
      const anchor = chosen.anchorNode;
      const focus = chosen.focusNode;
      if (!anchor || !focus || !box.contains(anchor) || box.contains(focus)) return;
      const edge = document.createRange();
      edge.selectNodeContents(box);
      const range = chosen.getRangeAt(0);
      const forward = range.startContainer === anchor && range.startOffset === chosen.anchorOffset;
      chosen.extend(forward ? edge.endContainer : edge.startContainer, forward ? edge.endOffset : edge.startOffset);
    };
    const away = (event: Event) => {
      if (pop?.index === undefined) return;
      if (event.target instanceof Element && event.target.closest("[role=toolbar], mark.hl, [data-panel-opener]")) return;
      void saveNote();
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && pop) pop = null;
      else if (event.key === "Escape" && (defaultColor.marker || defaultColor.eraser)) {
        defaultColor.marker = false;
        defaultColor.eraser = false;
      }
    };
    const moved = (event?: Event) => (pop?.index !== undefined ? void saveNote() : refreshPop(event));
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

  // Highlights are known by their number in the note, which any change of the text can shift: what was ticked or
  // opened under the old text is let go, so no action lands on another highlight.
  // A color or a note leaves them as they are: only a change in which highlights there are, or their text, counts.
  const signature = $derived(markers.map((m) => source.slice(m.textFrom, m.textTo)).join("\u0000"));
  $effect(() => {
    void signature;
    untrack(() => {
      confirming = null;
      if (ticked.size > 0) ticked = new Set();
      if (pop?.index !== undefined) pop = null;
    });
  });

  const KEYS: Record<string, "highlight" | "note"> = { h: "highlight", n: "note" };
  function onkey(event: KeyboardEvent) {
    if ((event.key === "Delete" || event.key === "Backspace") && pop?.overlapping?.length && pop.index === undefined) {
      if (event.repeat || event.isComposing || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
      event.preventDefault();
      void removeSelected();
      return;
    }
    const action = KEYS[event.key.toLowerCase()];
    if (action === "note" && itemId === undefined) return;
    if (!action || event.repeat || event.isComposing || event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    if (event.target instanceof Element && event.target.closest("input, textarea, select, .cm-editor")) return;
    event.preventDefault();
    void act(action);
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

<div class="mt-2">
  <div class="mb-2 flex flex-wrap items-center gap-2">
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
    {#if markers.length}
      <button class="btn !gap-1.5 !px-2 !py-1.5 text-[.85rem]" aria-haspopup="dialog" onclick={() => (listOpen = true)}>
        <ListIcon size={16} /> {t("phrases.list", { count: markers.length })}
      </button>
    {/if}
    <span class="relative inline-flex">
      <button class="btn !px-2 !py-1.5" aria-label={t("phrases.copyNoNotes")} title={t("phrases.copyNoNotesTitle")} onclick={copyWithoutNotes}>
        <Copy size={16} />
      </button>
      {#if copied}
        <span role="status" class="phrase-tip pointer-events-none absolute bottom-full left-1/2 z-50 mb-1.5 w-max max-w-[16rem] -translate-x-1/2 rounded-lg border border-line px-2.5 py-1 text-[.85rem] shadow-lg" style="background: var(--panel); color: var(--text);">{t("phrases.copied")}</span>
      {/if}
    </span>
  </div>
  <p class="text-muted m-0 text-[.8rem]">{t("phrases.key")}</p>
  {#if hint}<p class="text-muted" role="status">{hint}</p>{/if}
  {#if undo && undo.wrote === source}
    <div
      class="phrase-undo fixed bottom-5 left-1/2 z-50 flex max-w-[calc(100vw-2rem)] -translate-x-1/2 items-center gap-3 rounded-lg border border-line px-4 py-2.5 shadow-lg"
      style="background: var(--panel); color: var(--text);"
      role="status"
    >
      <span>{undo.kind === "removed" ? (undo.count === 1 ? t("phrases.removedOne") : t("phrases.removedN", { count: undo.count })) : undo.kind === "added" ? t("phrases.highlighted") : t("phrases.changed")}</span>
      <button class="btn-primary !px-3 !py-1 text-[.9rem]" onclick={undoLast}>{t("phrases.undo")}</button>
    </div>
  {/if}
  {#if problem}<p class="text-bad" role="alert">{problem.message}</p>{/if}

  <!-- Focusable so the arrow keys scroll it and H and N work while reading. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex, a11y_mouse_events_have_key_events -->
  <div
    role="region"
    aria-label={t("phrases.region")}
    tabindex="0"
    bind:this={box}
    onkeydown={onkey}
    onmousedown={(event) => {
      if (event.altKey && event.target instanceof Element && event.target.closest("mark.hl")) event.preventDefault();
    }}
    onclick={(event) => {
      hideTip();
      const alt = event.altKey && event.target instanceof Element ? event.target.closest<HTMLElement>("mark.hl") : null;
      if (alt?.dataset.i) {
        const i = Number(alt.dataset.i);
        // With a note, its panel opens with the confirmation ready.
        if (noteOf(markers[i])) {
          openPanel(i, alt.getBoundingClientRect());
          confirming = "panel";
          return;
        }
        return void removeHere(i);
      }
      clicked(event);
    }}
    onmouseover={hover}
    onmouseout={unhover}
    onmouseleave={hideTip}
  ><Markdown {source} /></div>

  {#if tip}
    <div
      role="tooltip"
      class="phrase-tip pointer-events-none fixed z-50 w-max max-w-[min(24rem,calc(100vw-2rem))] break-words rounded-lg border border-line px-3 py-2 text-[.95rem] leading-snug shadow-lg"
      use:fit={tip}
      style="left: {tip.x}px; top: {tip.y}px; transform: translate(-50%, {tip.below ? '0' : '-100%'}); background: var(--panel); color: var(--text);"
    >
      <div class="mb-1 flex items-center gap-1.5 text-[.7rem] font-semibold uppercase tracking-wide text-accent"><MessageSquare size={12} aria-hidden="true" /> {t("phrases.noteBtn")}</div>
      <div class="phrase-tip-text whitespace-pre-wrap">{tip.text}</div>
    </div>
  {/if}

  {#if pop}
    <div
      role="toolbar"
      aria-label={t("phrases.popup")}
      class="phrase-toolbar fixed z-50 flex w-max max-w-[calc(100vw-1rem)] gap-1.5 rounded-lg border border-line p-2.5 shadow-lg [&_button]:whitespace-nowrap [&_svg]:shrink-0"
      use:fit={pop}
      style="left: {pop.x}px; top: {pop.y}px; transform: translate(-50%, {pop.below ? '0' : '-100%'}); background: var(--bg);"
    >
      {#if pop.index !== undefined}
        {@const index = pop.index}
        {@const marker = markers[index]}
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
                  void saveNote();
                }
              }}
            />
          </label>
          <div class="text-[.8rem] text-muted" id="phrase-color-label">{t("phrases.colorLabel")}</div>
          {@render swatches(marker?.color ?? "", (color) => setColor(index, color), "phrase-color-label")}
          {#if marker && wordCount(textOf(marker)) > 1}
            <button class="btn w-full justify-start" title={t("phrases.splitTitle")} onclick={() => splitHere(index)}>
              <WholeWord size={16} /> {t("phrases.split")}
            </button>
          {/if}
          <div class="flex gap-1.5">
            <button class="btn-primary" disabled={draft.trim() === noteOf(marker)} onclick={saveNote}><Check size={16} /> {t("common.save")}</button>
            <button
              class="btn ml-auto"
              class:text-bad={confirming === "panel"}
              title={confirming === "panel" ? t("phrases.unmarkConfirm") : t("phrases.remove", { phrase: short(marker ? textOf(marker) : "") })}
              onclick={() => removeHere(index)}
            >
              <X size={16} /> {confirming === "panel" ? t("phrases.confirmShort") : t("phrases.unmarkShort")}
            </button>
          </div>
        </div>
      {:else}
        <button class="btn" title={t("phrases.highlightTitle")} onmousedown={(e) => e.preventDefault()} onclick={() => act("highlight")} aria-keyshortcuts="H">
          <Highlighter size={16} /> {t("phrases.highlight")}
        </button>
        {#if itemId !== undefined}
          <button class="btn" title={t("phrases.noteTitle")} onmousedown={(e) => e.preventDefault()} onclick={() => act("note")} aria-keyshortcuts="N">
            <MessageSquare size={16} /> {t("phrases.noteBtn")}
          </button>
        {/if}
        {#if pop.every}
          <button class="btn" title={t("phrases.everyTitle")} onmousedown={(e) => e.preventDefault()} onclick={highlightEvery}>
            <Highlighter size={16} /> {t("phrases.every", { count: pop.every })}
          </button>
        {/if}
        {#if pop.overlapping?.length}
          {@const noted = pop.overlapping.filter((i) => noteOf(markers[i])).length}
          <button
            class="btn"
            class:text-bad={confirming === "selection"}
            title={confirming === "selection" ? t("phrases.removeInConfirm", { count: pop.overlapping.length, notes: noted }) : t("phrases.removeInTitle", { count: pop.overlapping.length })}
            onmousedown={(e) => e.preventDefault()}
            onclick={removeSelected}
            aria-keyshortcuts="Delete"
          >
            <Eraser size={16} /> {confirming === "selection" ? t("phrases.confirmShort") : pop.overlapping.length === 1 ? t("phrases.removeInOne") : t("phrases.removeIn", { count: pop.overlapping.length })}
          </button>
        {/if}
      {/if}
    </div>
  {/if}

  {#if listOpen}
    <!-- The list of highlights: a window over the note, closed with the X, Escape or a click outside it. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <dialog
      use:modal
      class="w-[min(36rem,92vw)] rounded-xl border border-line bg-panel px-5 py-4 text-ink backdrop:bg-black/45"
      aria-label={t("phrases.list", { count: markers.length })}
      onclose={() => (listOpen = false)}
      onclick={(e) => {
        if (e.target === e.currentTarget) listOpen = false;
      }}
    >
      <div class="flex items-center gap-2">
        <h3 class="m-0 flex-1 text-base">{t("phrases.list", { count: markers.length })}</h3>
        <button class="tool-btn" aria-label={t("phrases.listClose")} onclick={() => (listOpen = false)}><X size={16} /></button>
      </div>
      <div class="mt-1.5 flex flex-wrap items-center gap-2">
        <label class="m-0 inline-flex items-center gap-1.5 text-[.85rem]">
          <input
            type="checkbox"
            checked={ticked.size > 0 && ticked.size === markers.filter(matching).length}
            indeterminate={ticked.size > 0 && ticked.size < markers.filter(matching).length}
            onchange={(e) => (ticked = e.currentTarget.checked ? new Set(markers.flatMap((m, i) => (matching(m) ? [i] : []))) : new Set())}
          />
          {t("phrases.selectAll")}
        </label>
        <input class="field !w-40 !py-0.5 text-[.85rem]" type="search" bind:value={filter} placeholder={t("phrases.filter")} aria-label={t("phrases.filter")} />
        {#if ticked.size > 0}
          <button class="btn !px-2 !py-0.5 text-[.85rem]" class:text-bad={confirming === "ticked"} onclick={removeTicked}>
            <Eraser size={14} /> {confirming === "ticked" ? t("phrases.confirmShort") : t("phrases.removeSelected", { count: ticked.size })}
          </button>
        {/if}
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <ul class="m-0 mt-1.5 flex max-h-[60vh] list-none flex-col overflow-y-auto [scrollbar-gutter:stable] p-0 pr-1" tabindex="0" aria-label={t("phrases.list", { count: markers.length })}>
        {#each markers as marker, index (index)}
          {#if matching(marker)}
          <li class="flex items-center gap-2 border-b border-line py-1.5 last:border-b-0">
            <input type="checkbox" class="shrink-0" checked={ticked.has(index)} aria-label={t("phrases.selectRow", { phrase: short(textOf(marker)) })} onchange={(e) => tickRow(index, e.currentTarget.checked)} />
            <button
              class="m-0 min-w-0 flex-1 cursor-pointer break-words border-0 bg-transparent p-0 text-left text-inherit"
              data-panel-opener
              title={t("phrases.openPanel")}
              onclick={() => openFromList(index)}
            >
              {#if marker.color}<span class="hl-color dot" data-color={marker.color} role="img" aria-label={colorName(marker.color)}></span>{/if}
              {textOf(marker)}
              {#if noteOf(marker)}<span class="text-muted"> — {noteOf(marker)}</span>{/if}
            </button>
            <button
              class="tool-btn shrink-0"
              class:text-bad={confirming === `row${index}`}
              aria-label={t("phrases.remove", { phrase: short(textOf(marker)) })}
              title={confirming === `row${index}` ? t("phrases.unmarkConfirm") : t("phrases.remove", { phrase: textOf(marker) })}
              onclick={() => removeHere(index, `row${index}`)}
            >
              <X size={14} />
            </button>
          </li>
          {/if}
        {/each}
      </ul>
    </dialog>
  {/if}
</div>
