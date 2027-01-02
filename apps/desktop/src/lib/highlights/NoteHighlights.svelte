<script lang="ts">
  import FormulaText from "./FormulaText.svelte";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import Check from "@lucide/svelte/icons/check";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import CircleDashed from "@lucide/svelte/icons/circle-dashed";
  import Eraser from "@lucide/svelte/icons/eraser";
  import Highlighter from "@lucide/svelte/icons/highlighter";
  import Layers from "@lucide/svelte/icons/layers";
  import ListIcon from "@lucide/svelte/icons/list";
  import MessageSquare from "@lucide/svelte/icons/message-square";
  import WholeWord from "@lucide/svelte/icons/whole-word";
  import X from "@lucide/svelte/icons/x";
  import { tick, untrack } from "svelte";
  import {
    failure,
    HIGHLIGHT_COLORS,
    type Failure,
    type HighlightChange,
    type HighlightColor,
    type HighlightStatus,
  } from "../api";
  import { closing } from "../closeGuard.svelte";
  import { useApi } from "../context";
  import { defaultColor, setDefaultColor } from "./defaultColor.svelte";
  import {
    type Edit,
    changeMarker,
    countOccurrences,
    erase,
    paint,
    paintEvery,
    paintWords,
    plainPosition,
    plainSpans,
    removeMarker,
    removeMarkers,
    setIds,
    splitMarker,
    wordCount,
  } from "./highlightEdits";
  import HighlightCardsDialog from "./HighlightCardsDialog.svelte";
  import { type CardWord, cardWords, countByStatus } from "./highlightWords";
  import { sentencesOfMarks } from "./sentences";
  import { MAX_NOTE, type Marker, namedIds, newHighlightId, parseMarkers } from "../markdown/highlightSyntax";
  import { t } from "../i18n.svelte";
  import Markdown from "../markdown/Markdown.svelte";
  import { render } from "../markdown/markdown";
  import type { NoteCode } from "../code/noteCode.svelte";
  import { formulaSources, sourceRange } from "../markdown/sourceMap";
  import { holdPanel } from "../unsaved.svelte";

  // A note's text with its highlights. A highlight is part of the Markdown (`==text==`), so every change here is
  // a new text for the note, which `change` stores (and the parent then gives back as `source`).
  // `itemId` is the saved note: its highlights' notes are kept in the database under the ids in the text, so they never
  // leave with the text. `readonly` (the editor's preview, also of a note not saved yet) only shows the highlights, their
  // notes and statuses: nothing there makes, changes or removes one.
  let {
    source,
    change,
    itemId,
    readonly = false,
    code,
    revision = 0,
  }: {
    source: string;
    change?: (body: string) => Promise<void>;
    itemId?: number;
    readonly?: boolean;
    /** The Run button under the code blocks, for a saved note in Browse only: the editor's preview has none. */
    code?: NoteCode;
    /** The revision of the saved note on show. */
    revision?: number;
  } = $props();
  const api = useApi();

  /** The most highlights one write changes (`MAX_HIGHLIGHT_NOTES_PER_CALL` in core). */
  const PER_CALL = 500;
  /** The most characters a note has (`MAX_TEXT` in core): markers and notes count. */
  const MAX_BODY = 20_000;

  let box = $state<HTMLDivElement>();
  let root = $state<HTMLDivElement>();
  let problem = $state<Failure | null>(null);
  // Why an action was refused: a short tooltip next to the selection for a few seconds, never a line that moves the text.
  let warn = $state<{ x: number; y: number; bottom: number; below: boolean; text: string } | null>(null);
  let warnTimer: ReturnType<typeof setTimeout> | undefined;
  // What a finished action did, when there is nothing to undo: shown in the pill where Undo shows.
  let notice = $state<string | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  // Set while a change is stored: the buttons that change highlights wait, so a quick second click is not lost.
  let busy = $state(false);
  // Settles when the write that runs now has ended.
  let writing: Promise<void> = Promise.resolve();
  /** Marks a write as running, for the buttons and for what waits for it. Returns what ends it. */
  function startWrite(): () => void {
    let ended = () => {};
    writing = new Promise((resolve) => (ended = resolve));
    busy = true;
    return () => {
      busy = false;
      ended();
    };
  }
  const markers = $derived(parseMarkers(source));
  // The tools are drawn into the rendered note after each render. They sit in a `data-note-ui` subtree that every handler
  // here, the mapping to the source and the sentences of cards skip, so they never change a highlight.
  // Through deriveds of their own, so a list read again with the same note keeps its tools as they are.
  const noteId = $derived(itemId);
  const noteRevision = $derived(revision);
  const noteText = $derived(source);
  const tools = $derived.by(() => {
    const id = noteId;
    const note = { id: id ?? 0, revision: noteRevision };
    const text = noteText;
    return code && id !== undefined ? (root: HTMLElement) => code.attach(root, note, text) : undefined;
  });
  /** The tools under a code block, which are not the note's text. */
  const inTools = (target: EventTarget | null) => target instanceof Element && !!target.closest("[data-note-ui]");
  // What is kept for each highlight by its id (note, learning status, whether a card was made), read when the note opens
  // and kept in step with what is stored.
  type Kept = { note: string; status: HighlightStatus; card: boolean };
  let stored = $state<Map<string, Kept>>(new Map());
  /** The rows with some changes over them: a field left out stays, and a row left with nothing goes. */
  function merged(base: ReadonlyMap<string, Kept>, changes: Iterable<HighlightChange>): Map<string, Kept> {
    const all = new Map(base);
    for (const c of changes) {
      const was = all.get(c.id) ?? { note: "", status: "" as HighlightStatus, card: false };
      const next = { note: c.note ?? was.note, status: c.status ?? was.status, card: was.card };
      if (next.note || next.status || next.card) all.set(c.id, next);
      else all.delete(c.id);
    }
    return all;
  }
  const notes = $derived(new Map([...stored].filter(([, k]) => k.note).map(([id, k]) => [id, k.note])));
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
        if (current)
          stored = new Map(list.map((n) => [n.id, { note: n.note ?? "", status: n.status ?? "", card: !!n.card }]));
      })
      .catch((e) => {
        if (current) problem = failure(e);
      });
    return () => {
      current = false;
    };
  });
  // The badge of a highlight is for the ones whose note exists, and its learning status is drawn from what is kept,
  // which only this component knows: neither is in the text.
  $effect(() => {
    void source;
    void stored;
    void tick().then(() => {
      for (const m of box?.querySelectorAll<HTMLElement>("mark.hl") ?? []) {
        const row = stored.get(m.dataset.id ?? "");
        if (row?.note) m.setAttribute("data-note", "");
        else m.removeAttribute("data-note");
        if (row?.status) m.setAttribute("data-status", row.status);
        else m.removeAttribute("data-status");
      }
    });
  });
  /** Stores notes and statuses. */
  async function writeNotes(list: HighlightChange[]) {
    if (itemId === undefined || list.length === 0) return;
    // At most 500 a call, as the core takes them: a restore by Undo can be larger. Each part is kept as soon as it is stored.
    for (let at = 0; at < list.length; at += PER_CALL) {
      const part = list.slice(at, at + PER_CALL);
      await api.setHighlightNotes(itemId, part);
      stored = merged(stored, part);
    }
  }
  const noteOf = (m: Marker | undefined) => (m?.id ? (notes.get(m.id) ?? "") : "");
  const statusOf = (m: Marker | undefined): HighlightStatus => (m?.id ? (stored.get(m.id)?.status ?? "") : "");
  /** Whether anything is kept for a highlight besides `except`, so its id must stay in the text. */
  const holds = (m: Marker | undefined, except: "note" | "status") => {
    const row = m?.id ? stored.get(m.id) : undefined;
    return !!row && (row.card || (except !== "note" && !!row.note) || (except !== "status" && !!row.status));
  };
  // Known and to learn, by word: a word counts once, as known if any of its highlights is.
  const counts = $derived(
    countByStatus(markers.map((m) => ({ text: source.slice(m.textFrom, m.textTo), status: statusOf(m) }))),
  );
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
    if (mark) void openPanel(index, mark.getBoundingClientRect());
  }

  // A panel's highlight as it was opened: the note it had, and where it is in the text without marker syntax.
  type Opened = { note: string; a: number; b: number; text: string };
  // Where the buttons float, and the panel of a highlight when `index` is given.
  let pop = $state<{
    x: number;
    y: number;
    bottom: number;
    below: boolean;
    index?: number;
    opened?: Opened;
    overlapping?: number[];
    every?: number;
    text?: string;
    words?: boolean;
    status?: HighlightStatus;
    inside?: boolean;
    merge?: { lost: number; source: string; range: Range | undefined; run: () => void };
  } | null>(null);
  let draft = $state("");
  let pickingColor = $state(false);
  // What the last change replaced, kept for ten seconds so Undo can put it back.
  // `label` says what the change did, when it says more than the kind.
  let undo = $state<{
    body: string;
    wrote: string;
    count: number;
    kind: "removed" | "added" | "changed";
    notes: HighlightChange[];
    label?: string;
  } | null>(null);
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
  const STATUS_CHOICES: HighlightStatus[] = ["", "study", "known"];
  const statusName = (status: HighlightStatus) =>
    status === "study"
      ? t("phrases.statusStudy")
      : status === "known"
        ? t("phrases.knownBtn")
        : t("phrases.statusNone");
  // Which highlights the list shows, by status.
  let statusFilter = $state<"all" | HighlightStatus>("all");
  const colorName = (color: HighlightColor) => (color === "" ? t("phrases.colorNone") : t(COLOR_NAMES[color]));
  /** Whether a highlight shows with the filter: its text or its note has the words typed. */
  const matching = (m: Marker) => {
    const wanted = filter.trim().toLowerCase();
    if (statusFilter !== "all" && statusOf(m) !== statusFilter) return false;
    return !wanted || textOf(m).toLowerCase().includes(wanted) || noteOf(m).toLowerCase().includes(wanted);
  };
  const textOf = (m: Marker) => source.slice(m.textFrom, m.textTo);
  // The ticked rows the list shows: an action never reaches a row the filters hide.
  const tickedShown = $derived([...ticked].filter((i) => markers[i] && matching(markers[i])));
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
    if (clipped.compareBoundaryPoints(Range.START_TO_START, inner) < 0)
      clipped.setStart(inner.startContainer, inner.startOffset);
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

  // Where the last toolbar or panel was placed, for a refusal said after it closed.
  let anchor: DOMRect | undefined;
  const placed = (rect: DOMRect, extra: Partial<NonNullable<typeof pop>> = {}) => {
    anchor = rect;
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

  /** Says why an action was refused, in a tooltip by the selection (or the last toolbar), gone after a few seconds. */
  function refuse(text: string) {
    const chosen = window.getSelection();
    const range =
      chosen && chosen.rangeCount > 0 && !chosen.isCollapsed && box && chosen.getRangeAt(0).intersectsNode(box)
        ? chosen.getRangeAt(0)
        : null;
    const rect =
      range?.getBoundingClientRect() ??
      anchor ??
      box?.getBoundingClientRect() ??
      new DOMRect(window.innerWidth / 2, 80, 0, 0);
    const below = rect.top < 56;
    warn = {
      x: Math.min(Math.max(rect.left + rect.width / 2, 130), Math.max(130, window.innerWidth - 130)),
      y: below ? rect.bottom + 8 : rect.top - 8,
      bottom: rect.bottom,
      below,
      text,
    };
    clearTimeout(warnTimer);
    warnTimer = setTimeout(() => (warn = null), 4000);
  }

  /** Says what an action did in the pill, with no Undo; it goes after a few seconds. */
  function tell(text: string) {
    clearTimeout(undoTimer);
    undo = null;
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = null), 6000);
  }

  const REFUSED: Record<string, string> = {
    none: "phrases.cannotHere",
    limit: "phrases.tooMany",
    touching: "phrases.touching",
    invalid: "phrases.cannotHere",
  };

  /** The ids something is kept for: a note, a status or a card. */
  const heldIds = () =>
    new Set(markers.flatMap((m) => (noteOf(m) || statusOf(m) || stored.get(m.id)?.card ? [m.id] : [])).filter(Boolean));

  /**
   * Painting over several highlights that keep something keeps one of them: before the others are lost, asks, and runs
   * `run` only when confirmed. Returns whether it asked.
   */
  function asked(edit: Edit, rect: DOMRect | undefined, run: () => void, range?: Range): boolean {
    if (!edit.ok || !rect) return false;
    const named = new Set(parseMarkers(edit.body).map((m) => m.id));
    const lost = [...heldIds()].filter((id) => !named.has(id)).length;
    if (lost === 0) return false;
    pop = placed(rect, { merge: { lost, source, range: range?.cloneRange(), run } });
    return true;
  }

  /** Stores an edit: refused ones say why, and one that would change the visible text is never stored. */
  async function apply(
    edit: Edit,
    kind: "removed" | "added" | "changed",
    count: number,
    written: HighlightChange[] = [],
  ): Promise<boolean> {
    if (busy) return false;
    problem = null;
    warn = null;
    if (!edit.ok) {
      refuse(t(REFUSED[edit.reason] as "phrases.cannotHere"));
      return false;
    }
    if ([...edit.body].length > MAX_BODY) {
      refuse(t("phrases.tooLarge"));
      return false;
    }
    if (edit.body !== source && visibleText(edit.body) !== visibleText(source)) {
      refuse(t("phrases.cannotHere"));
      return false;
    }
    const ended = startWrite();
    const before = source;
    // What was written before the text, and what it replaced: if the text then fails, the rows are put back.
    let toStore: HighlightChange[] = [];
    let previous: HighlightChange[] = [];
    try {
      // An edit made at once waits for the notes to be read, so a cut highlight does not lose its note.
      await loading;
      // A highlight cut in two: the new piece gets a copy of the note and the status (never of the card), stored before
      // the text that names it.
      const copies = edit.copies.flatMap((c) => {
        const row = stored.get(c.from);
        return row && (row.note || row.status) ? [{ id: c.to, note: row.note, status: row.status }] : [];
      });
      // What is being set goes last: it wins over the copy made for a repeated id.
      toStore = [...copies, ...written];
      // What they were, so Undo can put them back.
      // A highlight the edit takes out of the text loses its note and status when the text is saved, so Undo gets them back too.
      const named = new Set(
        parseMarkers(edit.body)
          .map((m) => m.id)
          .filter(Boolean),
      );
      const lost = markers
        .filter((m) => m.id && !named.has(m.id) && (stored.get(m.id)?.note || stored.get(m.id)?.status))
        .map((m) => m.id);
      previous = [...new Set([...toStore.map((x) => x.id), ...lost])].map((id) => ({
        id,
        note: stored.get(id)?.note ?? "",
        status: stored.get(id)?.status ?? ("" as HighlightStatus),
      }));
      await writeNotes(toStore);
      if (edit.body === source) {
        // A note changed and the text did not: Undo puts the old note back.
        if (previous.length > 0) {
          clearTimeout(undoTimer);
          notice = null;
          undo = { body: source, wrote: source, count, kind, notes: previous };
          undoTimer = setTimeout(() => (undo = null), 10_000);
        }
        return true;
      }
      await change?.(edit.body);
      // What was left out is said where the selection was.
      const chosen = window.getSelection();
      if (edit.partial && chosen && chosen.rangeCount > 0 && !chosen.isCollapsed)
        anchor = chosen.getRangeAt(0).getBoundingClientRect();
      // The result is the thing to look at: a selection left over would hide it.
      // Only one in this note: WebKit would also take the caret from a field being typed in elsewhere.
      if (currentRange()) window.getSelection()?.removeAllRanges();
      clearTimeout(undoTimer);
      notice = null;
      undo = { body: before, wrote: edit.body, count, kind, notes: previous };
      undoTimer = setTimeout(() => (undo = null), 10_000);
      if (edit.partial) refuse(t("phrases.partly"));
      return true;
    } catch (e) {
      problem = failure(e);
      // The text was not stored, so the rows written for it go back as they were: a new id's row goes, and no stray
      // note or status is left under an id the text never got.
      const ids = new Set(toStore.map((x) => x.id));
      if (ids.size > 0) await writeNotes(previous.filter((p) => ids.has(p.id))).catch(() => {});
      return false;
    } finally {
      ended();
    }
  }

  async function undoLast() {
    const last = undo;
    // Only while the note is still as this change left it: older text never replaces a newer change.
    if (!last || busy || last.wrote !== source) return;
    // Undo would take away the highlight a note is being typed for: the note is stored, and nothing is undone.
    const opened = pop?.opened;
    if (opened && typed() && !plainSpans(last.body).some((s) => s.a === opened.a && s.b === opened.b))
      return void (await saveNote());
    const ended = startWrite();
    problem = null;
    try {
      // The notes go back first: the text names them.
      await writeNotes(last.notes);
      if (last.body !== source) await change?.(last.body);
      clearTimeout(undoTimer);
      undo = null;
    } catch (e) {
      problem = failure(e);
    } finally {
      ended();
    }
  }

  /** The highlights that cover or touch the source range [from, to). */
  const overlapping = (from: number, to: number) =>
    markers.flatMap((m, i) => (m.textFrom < to && m.textTo > from ? [i] : []));

  /** Highlight (toggling off what is already highlighted) or Note: add a note to the highlight of the selection. */
  async function act(action: "highlight" | "note") {
    const chosen = selected();
    if (!chosen) {
      refuse(t("phrases.cannotHere"));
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
    if (covering >= 0) {
      if (action === "note") await noteAt(before, from);
      return;
    }
    await loading;
    // The positions were read in the text as it was.
    if (source !== before) return refuse(t("phrases.cannotHere"));
    const painted = paint(source, from, to, defaultColor.value, heldIds());
    const run = async () => {
      if ((await apply(painted, "added", 1)) && action === "note") await noteAt(before, from);
    };
    if (!asked(painted, chosen.range.getBoundingClientRect(), () => void run(), chosen.range)) await run();
  }

  /** Opens the panel of the highlight that holds the source position `from` of the text `before` a change. */
  async function noteAt(before: string, from: number) {
    await tick();
    // The highlight that now holds the position the selection started at (the markers moved the text on), or else the
    // first one after it: a selection that starts with inline code is highlighted from after the code.
    const start = plainPosition(before, from);
    const index = plainSpans(source).findIndex((s) => start < s.b);
    const mark = index >= 0 ? box?.querySelector<HTMLElement>(`mark[data-i="${index}"]`) : null;
    if (mark) void openPanel(index, mark.getBoundingClientRect());
  }

  /**
   * To learn or Known on a selection: the highlight it is in gets that status (pressing the one it has takes it off, the
   * highlight stays); a selection outside any highlight is highlighted with that status, in one change.
   */
  async function actStatus(status: "study" | "known") {
    const chosen = selected();
    if (!chosen) return refuse(t("phrases.cannotHere"));
    pop = null;
    const { from, to } = chosen;
    const covering = markers.findIndex((m) => m.textFrom <= from && to <= m.textTo);
    if (covering >= 0) {
      await setStatus([covering], statusOf(markers[covering]) === status ? "" : status);
      return;
    }
    const before = source;
    await loading;
    if (source !== before) return refuse(t("phrases.cannotHere"));
    const painted = paint(source, from, to, defaultColor.value, heldIds());
    if (!painted.ok) return void (await apply(painted, "added", 1));
    const after = parseMarkers(painted.body);
    const shown = plainSpans(painted.body);
    // One selection is several highlights when lines, code or a link address cut it: each one gets the status. A piece
    // that is only punctuation (the full stop after a link) is no word to learn.
    const all = [...new Set((painted.starts ?? []).map((at) => shown.findIndex((s) => s.a <= at && at < s.b)))].filter(
      (i) => i >= 0,
    );
    const words = all.filter((i) =>
      /[\p{L}\p{N}\p{S}]/u.test(painted.body.slice(after[i].textFrom, after[i].textTo).replace(/&#?\w+;|~/g, " ")),
    );
    const indexes = words.length ? words : all;
    // The selection is highlights that are there already, whatever their color: this is pressing on each of them.
    const was = plainSpans(source);
    if (
      indexes.length > 0 &&
      painted.copies.length === 0 &&
      was.length === shown.length &&
      was.every((s, i) => s.a === shown[i].a && s.b === shown[i].b)
    ) {
      return void (await setStatus(indexes, indexes.every((i) => statusOf(markers[i]) === status) ? "" : status));
    }
    // Before the question about what painting would lose: a selection too large is refused either way.
    if (indexes.length > PER_CALL) return refuse(t("phrases.wordsTooMany", { max: PER_CALL }));
    const run = async () => {
      if (indexes.length === 0) return void (await apply(painted, "added", 1));
      const taken = new Set(after.map((m) => m.id).filter(Boolean));
      const ids = new Map<number, string>();
      const written: HighlightChange[] = [];
      for (const i of indexes) {
        // It may have taken over the id of one it painted over.
        let id = after[i].id;
        if (!id) {
          id = newHighlightId(taken);
          taken.add(id);
          ids.set(i, id);
        }
        written.push({ id, status });
      }
      const edit = ids.size ? setIds(painted.body, ids) : painted;
      await apply(
        edit.ok ? { ...edit, copies: painted.copies, partial: painted.partial } : edit,
        "added",
        indexes.length,
        written,
      );
    };
    if (!asked(painted, chosen.range.getBoundingClientRect(), () => void run(), chosen.range)) await run();
  }

  /** Highlights every occurrence of the selected words in the note, in the pen's color. */
  async function highlightEvery() {
    const text = pop?.text;
    pop = null;
    if (!text) return;
    const before = source;
    await loading;
    if (source !== before) return refuse(t("phrases.cannotHere"));
    const painted = paintEvery(source, text, defaultColor.value, heldIds());
    const run = () => void apply(painted, "added", 1);
    if (!asked(painted, anchor, run)) run();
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

  /** The number a panel's highlight has now, or -1 when it is not in the note as it was. */
  const whereIs = (opened: Opened) =>
    plainSpans(source).findIndex((s, i) => s.a === opened.a && s.b === opened.b && textOf(markers[i]) === opened.text);

  /** Whether the open panel holds a note that was typed and not stored. */
  const typed = () => pop?.index !== undefined && draft.trim() !== pop.opened?.note;

  /** The note's text nodes, without the tools under the code blocks and the videos, whose own text changes as they load. */
  function noteTexts(): Text[] {
    const walker = document.createTreeWalker(rendered(), NodeFilter.SHOW_TEXT);
    const found: Text[] = [];
    for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null)
      if (!n.parentElement?.closest("[data-note-ui], .md-video")) found.push(n);
    return found;
  }

  /** Where the two ends of a range are, counted in the characters the note shows: a new render keeps them. */
  function shownOffsets(range: Range): [number, number] {
    const texts = noteTexts();
    const offset = (node: Node, at: number) => {
      const point = document.createRange();
      point.setStart(node, at);
      let seen = 0;
      for (const n of texts) {
        if (n === node) return seen + at;
        if (point.comparePoint(n, 0) >= 0) break;
        seen += n.length;
      }
      return seen;
    };
    return [offset(range.startContainer, range.startOffset), offset(range.endContainer, range.endOffset)];
  }

  /** Selects again what {@link shownOffsets} counted. */
  function reselect([from, to]: [number, number]) {
    const point = (offset: number, end: boolean) => {
      let seen = 0;
      for (const n of noteTexts()) {
        if (offset < seen + n.length || (end && offset === seen + n.length)) return [n, offset - seen] as const;
        seen += n.length;
      }
    };
    const a = point(from, false);
    const b = point(to, true);
    if (a && b) window.getSelection()?.setBaseAndExtent(a[0], a[1], b[0], b[1]);
  }

  /**
   * A selection made while the panel holds a typed note: the note is stored first, then the selection, which storing may
   * have dropped with a new render, is made again and shown the buttons.
   */
  async function saveThenPop(range: Range, event?: Event) {
    const offsets = shownOffsets(range);
    if (!(await saveNote())) return;
    await tick();
    // Something else was opened or selected meanwhile.
    if (pop || !box?.isConnected) return;
    // A selection made meanwhile is the one to act on.
    if (window.getSelection()?.isCollapsed !== false) reselect(offsets);
    refreshPop(event);
  }

  /** Shows the buttons next to the selection, or paints or erases at once when the pen or the eraser is on. */
  function refreshPop(event?: Event) {
    // A question waits for its answer: releasing the key that asked it, or scrolling, leaves it while the selection stays.
    if (pop?.merge && event?.type !== "mouseup") {
      const chosen = window.getSelection();
      const now = chosen && chosen.rangeCount > 0 && !chosen.isCollapsed ? chosen.getRangeAt(0) : undefined;
      const asked = pop.merge.range;
      if (
        !now ||
        !asked ||
        (now.compareBoundaryPoints(Range.START_TO_START, asked) === 0 &&
          now.compareBoundaryPoints(Range.END_TO_END, asked) === 0)
      )
        return;
    }
    if (event instanceof KeyboardEvent && (event.key === "Delete" || event.key === "Backspace")) return;
    if (event?.target instanceof Element && event.target.closest("[role=toolbar]")) return;
    // A press on Run is not a selection to highlight, with or without the pen.
    if (inTools(event?.target ?? null)) return;
    const live = currentRange();
    if (!live) {
      if (pop?.index === undefined) pop = null;
      return;
    }
    if (typed()) return void saveThenPop(live, event);
    const range = snapToWords(live);
    // A selection that ran past the note is cut back to it, so no bar is painted below the card.
    const chosen = window.getSelection();
    if (chosen && chosen.rangeCount > 0) {
      const now = chosen.getRangeAt(0);
      if (
        now.compareBoundaryPoints(Range.START_TO_START, live) !== 0 ||
        now.compareBoundaryPoints(Range.END_TO_END, live) !== 0
      ) {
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
    const touching = where ? overlapping(where.from, where.to) : [];
    // The status of the highlight the selection is in, which To learn and Known show as pressed.
    const inside = where ? markers.find((m) => m.textFrom <= where.from && where.to <= m.textTo) : undefined;
    pop = placed(range.getBoundingClientRect(), {
      overlapping: touching,
      every: every > 1 ? every : undefined,
      text,
      words: !!where && touching.length === 0 && wordCount(source.slice(where.from, where.to)) > 1,
      status: statusOf(inside),
      inside: !!inside,
    });
  }

  /** Opens a highlight's panel; a note typed in another one is stored first. `ask`: with the removal to confirm. */
  async function openPanel(index: number, rect: DOMRect, ask = false) {
    // Not while a write runs: it would end over this panel, with what was typed here.
    if (busy) return;
    if (typed()) {
      // The same highlight again: what was typed stays.
      if (pop?.index === index) {
        if (ask) confirming = "panel";
        return;
      }
      if (!(await saveNote())) return;
      await tick();
      if (pop) return;
      rect = box?.querySelector<HTMLElement>(`mark[data-i="${index}"]`)?.getBoundingClientRect() ?? rect;
    }
    const m = markers[index];
    if (!m) return;
    const { a, b } = plainSpans(source)[index];
    draft = noteOf(m);
    confirming = ask ? "panel" : null;
    pop = placed(rect, { index, opened: { note: draft, a, b, text: textOf(m) } });
  }

  function clicked(event: MouseEvent) {
    const mark = event.target instanceof Element ? event.target.closest<HTMLElement>("mark.hl") : null;
    if (!mark?.dataset.i || !window.getSelection()?.isCollapsed) return;
    void openPanel(Number(mark.dataset.i), mark.getBoundingClientRect());
  }

  /** `pop` as it is after a wait, which the type checker does not see. */
  const shownPop = () => pop;

  /** Stores the panel's note and closes it. False when it could not be: the panel stays, or comes back, with what was typed. */
  async function saveNote(): Promise<boolean> {
    // The note cannot be stored while another write runs.
    if (busy) return false;
    const was = pop;
    const index = was?.index;
    const written = draft;
    const text = written.trim();
    pop = null;
    const marker = index === undefined ? undefined : markers[index];
    if (index === undefined || !marker || text === was?.opened?.note || text === noteOf(marker)) return true;
    const run = storeNote(index, marker, text).then((stored) => {
      if (!stored) restore(was, written);
      return stored;
    });
    saving = run;
    try {
      return await run;
    } finally {
      if (saving === run) saving = null;
    }
  }

  // The note being stored, which leaving the note waits for.
  let saving = $state.raw<Promise<boolean> | null>(null);

  /** Puts back a panel whose note could not be stored. */
  function restore(was: typeof pop, written: string) {
    // It comes back over the buttons of a selection made meanwhile, on the highlight it was typed for.
    if (was?.opened && shownPop()?.index === undefined) {
      const at = whereIs(was.opened);
      if (at < 0) tell(t("phrases.noteDropped"));
      else {
        pop = { ...was, index: at };
        draft = written;
      }
    }
  }

  /** Stores what the panel holds, after any write that runs now: for the ways out that are not a click on the page. */
  async function storePanel(): Promise<boolean> {
    if (saving && !(await saving)) return false;
    while (busy) await writing;
    return typed() ? saveNote() : true;
  }
  $effect(() => {
    const release = untrack(() => holdPanel({ pending: () => saving !== null || typed(), store: storePanel }));
    // A note off the page while it is being stored is still waited for.
    return () => void (saving ? saving.finally(release) : release());
  });

  async function storeNote(index: number, marker: Marker, text: string): Promise<boolean> {
    // No note: the highlight forgets its id too, unless it still has a status or a card. A note: the highlight gets an
    // id the first time.
    if (!text) {
      const edit: Edit = holds(marker, "note")
        ? { ok: true, body: source, count: markers.length, copies: [] }
        : changeMarker(source, index, { id: "" });
      return apply(edit, "changed", 1, [{ id: marker.id, note: "" }]);
    }
    const id = marker.id || newHighlightId(new Set(markers.map((m) => m.id).filter(Boolean)));
    const edit: Edit = marker.id
      ? { ok: true, body: source, count: markers.length, copies: [] }
      : changeMarker(source, index, { id });
    return apply(edit, "changed", 1, [{ id, note: text }]);
  }

  async function setColor(index: number, color: HighlightColor) {
    if (!markers[index] || markers[index].color === color) return;
    const keep = pop;
    if ((await apply(changeMarker(source, index, { color }), "changed", 1)) && (!pop || pop.index === index))
      pop = keep;
  }

  /**
   * Gives highlights a learning status, or takes it off with "". A status needs an id, which the text gets the first time;
   * a highlight left with nothing kept loses its id again. One change of the text and one write, all or none.
   */
  async function setStatus(indexes: number[], status: HighlightStatus): Promise<boolean> {
    const chosen = indexes.filter((i) => markers[i] && statusOf(markers[i]) !== status);
    if (chosen.length === 0) return true;
    // One write, all or none, so never more than the core takes at once.
    if (chosen.length > PER_CALL) {
      refuse(t("phrases.wordsTooMany", { max: PER_CALL }));
      return false;
    }
    const taken = new Set(markers.map((m) => m.id).filter(Boolean));
    const ids = new Map<number, string>();
    const written: HighlightChange[] = [];
    for (const i of chosen) {
      const m = markers[i];
      let id = m.id;
      if (status && !id) {
        id = newHighlightId(taken);
        taken.add(id);
        ids.set(i, id);
      } else if (!status && !holds(m, "status")) ids.set(i, "");
      written.push({ id, status });
    }
    const edit: Edit = ids.size ? setIds(source, ids) : { ok: true, body: source, count: markers.length, copies: [] };
    return apply(edit, "changed", chosen.length, written);
  }

  async function removeHere(index: number, key = "panel") {
    // A highlight with a note is removed on a second click, so the note is not lost by accident.
    if (noteOf(markers[index]) && confirming !== key) {
      confirming = key;
      return;
    }
    // A note typed for another highlight is stored first; one typed for this highlight goes with it.
    if (pop?.index !== index && typed() && !(await saveNote())) return;
    if (busy) return;
    confirming = null;
    pop = null;
    await apply(removeMarker(source, index), "removed", 1);
  }

  async function splitHere(index: number) {
    if (typed() && !(await saveNote())) return;
    if (busy) return;
    pop = null;
    let edit = splitMarker(source, index);
    const words = edit.ok ? edit.count - (markers.length - 1) : 0;
    // Each word keeps the status of the highlight it came from, so each needs an id of its own.
    const status = statusOf(markers[index]);
    const written: HighlightChange[] = [];
    if (edit.ok && status) {
      const after = parseMarkers(edit.body);
      const taken = new Set(after.map((m) => m.id).filter(Boolean));
      const ids = new Map<number, string>();
      for (let i = index; i < index + words; i++) {
        if (after[i].id) continue;
        const id = newHighlightId(taken);
        taken.add(id);
        ids.set(i, id);
        written.push({ id, status });
      }
      if (ids.size) edit = setIds(edit.body, ids);
    }
    if ((await apply(edit, "changed", 1, written)) && undo) undo.label = t("phrases.splitDone", { count: words });
  }

  // The cards dialog, with the words it was opened for.
  let cardsFor = $state<CardWord[] | null>(null);
  /** Opens the cards dialog for every highlighted word, or for the word of one highlight. */
  async function openCards(index?: number) {
    listOpen = false;
    await tick();
    // Every mark at once, and each block cut into sentences once: a long note with many highlights stays quick.
    const marks = new Map<number, Element>();
    for (const mark of box?.querySelectorAll<HTMLElement>("mark.hl[data-i]") ?? [])
      if (!marks.has(Number(mark.dataset.i))) marks.set(Number(mark.dataset.i), mark);
    const found = [...marks.values()];
    const sentence = new Map(
      sentencesOfMarks(found, box ? formulaSources(rendered(), source) : new Map()).map((text, k) => [found[k], text]),
    );
    cardsFor = cardWords(
      markers.map((m, i) => {
        const mark = marks.get(i);
        return {
          text: textOf(m),
          id: m.id,
          note: noteOf(m),
          status: statusOf(m),
          sentence: mark ? (sentence.get(mark) ?? "") : "",
        };
      }),
      index === undefined ? undefined : new Set([index]),
    );
  }
  /** Gives the highlights chosen for cards an id and stores the notes typed for them: one change of the text, with Undo. */
  async function prepareCards(
    chosen: { index: number; note: string }[],
  ): Promise<{ ids: string[] } | { error: string }> {
    const taken = new Set(markers.map((m) => m.id).filter(Boolean));
    const ids = new Map<number, string>();
    const out: string[] = [];
    const written: HighlightChange[] = [];
    for (const { index, note } of chosen) {
      const m = markers[index];
      if (!m) return { error: t("phrases.cannotHere") };
      let id = m.id;
      if (!id) {
        id = newHighlightId(taken);
        taken.add(id);
        ids.set(index, id);
      }
      out.push(id);
      if (note !== noteOf(m)) written.push({ id, note });
    }
    const edit: Edit = ids.size ? setIds(source, ids) : { ok: true, body: source, count: markers.length, copies: [] };
    if (await apply(edit, "changed", chosen.length, written)) return { ids: out };
    // The dialog says why, so the tooltip behind it is not needed.
    const why = problem?.message ?? warn?.text ?? t("phrases.cannotHere");
    warn = null;
    return { error: why };
  }
  function cardsClosed(report: { added: number; skipped: number } | null) {
    cardsFor = null;
    // Undo would take back the ids and notes but not the cards, so the result is said with no Undo.
    if (report) tell(report.skipped ? t("phrases.cardsDoneSkipped", report) : t("phrases.cardsDone", report));
  }

  /** Marks every word of the selection as something to learn: one highlight per word. */
  async function markWords() {
    const chosen = selected();
    pop = null;
    if (!chosen) return refuse(t("phrases.cannotHere"));
    const taken = new Set(markers.map((m) => m.id).filter(Boolean));
    const written: HighlightChange[] = [];
    const edit = paintWords(source, chosen.from, chosen.to, defaultColor.value, () => {
      const id = newHighlightId(taken);
      taken.add(id);
      written.push({ id, status: "study" });
      return id;
    });
    // A word left out of the edit has no highlight for its status.
    const named = edit.ok ? namedIds(edit.body) : new Set<string>();
    const used = edit.ok ? written.filter((w) => named.has(w.id)) : written;
    if (used.length > PER_CALL) return refuse(t("phrases.wordsTooMany", { max: PER_CALL }));
    if ((await apply(edit, "added", used.length, used)) && undo)
      undo.label = t("phrases.wordsDone", { count: used.length });
  }

  async function removeTicked() {
    const list = tickedShown;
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
  const noted = (event: Event) =>
    event.target instanceof Element ? event.target.closest<HTMLElement>("mark.hl[data-id]") : null;
  function hover(event: MouseEvent) {
    const mark = noted(event);
    if (!mark) return;
    clearTimeout(tipTimer);
    tipTimer = setTimeout(() => {
      const text = notes.get(mark.dataset.id ?? "");
      if (!text || !mark.isConnected) return;
      const rect = mark.getBoundingClientRect();
      const below = rect.top < 96;
      tip = {
        x: Math.min(Math.max(rect.left + rect.width / 2, 130), Math.max(130, window.innerWidth - 130)),
        y: below ? rect.bottom + 8 : rect.top - 8,
        bottom: rect.bottom,
        below,
        text,
      };
    }, 90);
  }
  function unhover(event: MouseEvent) {
    const to =
      event.relatedTarget instanceof Element ? event.relatedTarget.closest<HTMLElement>("mark.hl[data-id]") : null;
    if (to && to.dataset.id === noted(event)?.dataset.id) return;
    clearTimeout(tipTimer);
    tip = null;
  }
  const hideTip = () => {
    clearTimeout(tipTimer);
    tip = null;
  };

  function colorKey(event: KeyboardEvent, current: HighlightColor, pick: (color: HighlightColor) => void) {
    const step =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    if (!step) return;
    event.preventDefault();
    const at = COLOR_CHOICES.indexOf(current);
    pick(COLOR_CHOICES[(at + step + COLOR_CHOICES.length) % COLOR_CHOICES.length]);
  }

  function statusKey(event: KeyboardEvent, index: number) {
    const step =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    if (!step) return;
    event.preventDefault();
    const at = STATUS_CHOICES.indexOf(statusOf(markers[index]));
    void pickStatus(index, STATUS_CHOICES[(at + step + STATUS_CHOICES.length) % STATUS_CHOICES.length]);
  }

  /** A status chosen in the panel: stored at once, and the panel stays open on the same highlight. */
  async function pickStatus(index: number, status: HighlightStatus) {
    const keep = pop;
    // Not over a popup opened meanwhile.
    if ((await setStatus([index], status)) && (!pop || pop.index === index)) {
      pop = keep;
      await tick();
      document.querySelector<HTMLElement>(`[data-status-choice="${status}"]`)?.focus();
    }
  }

  /** A status switched in a row of the list; the toggle keeps the focus, which it lost while it waited. */
  async function toggleStatus(index: number, status: HighlightStatus, button: "study" | "known") {
    if (!(await setStatus([index], status))) return;
    await tick();
    document.querySelector<HTMLElement>(`li[data-row="${index}"] [data-status-toggle="${button}"]`)?.focus();
  }

  /** The status chosen for the ticked rows of the list. */
  async function statusTicked(status: HighlightStatus) {
    if (await setStatus(tickedShown, status)) ticked = new Set();
  }

  $effect(() => {
    if (readonly) return;
    const hideIfEmpty = () => {
      const chosen = window.getSelection();
      // Not while a question waits: focusing its button may empty the selection.
      if (pop?.index === undefined && !pop?.merge && (!chosen || chosen.isCollapsed)) pop = null;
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
    // A click elsewhere closes the panel. It is taken before the thing clicked acts, as that may close the note or save
    // it: a typed note is stored first, and the click is then made again. It stays unmade when storing fails.
    const away = (event: MouseEvent) => {
      // The question about closing the window has its own buttons, which must not be held back.
      if (pop?.index === undefined || closing.asked) return;
      const target = event.target instanceof Element ? event.target : null;
      const own =
        target &&
        root?.contains(target) &&
        target.closest("[role=toolbar], mark.hl, [data-panel-opener], .phrase-undo");
      if (own || target?.closest("[data-note-ui]")) return;
      if (!target || !typed()) return void saveNote();
      event.preventDefault();
      event.stopPropagation();
      void saveNote().then(async (stored) => {
        if (!stored) return;
        await tick();
        if (target.isConnected) target.dispatchEvent(new MouseEvent("click", event));
      });
    };
    const escape = (event: KeyboardEvent) => {
      // Escape in the question about closing, or in a dialog over the note, answers that: it discards nothing.
      const target = event.target instanceof Element ? event.target : null;
      if (closing.asked || (target?.closest("dialog") && !root?.contains(target))) return;
      if (event.key === "Escape" && pop) pop = null;
      else if (event.key === "Escape" && (defaultColor.marker || defaultColor.eraser)) {
        defaultColor.marker = false;
        defaultColor.eraser = false;
      }
    };
    // After a failure, scrolling does not try again: a click or Save does.
    const moved = (event?: Event) =>
      pop?.index === undefined ? refreshPop(event) : problem || closing.asked ? undefined : void saveNote();
    // Typing somewhere else, reached with the keyboard, may take the note off the page (the filter of a topic): store it
    // while it is still there.
    const elsewhere = (event: FocusEvent) => {
      const field =
        event.target instanceof Element &&
        event.target.matches("input:not([type=checkbox], [type=radio]), textarea, select, .cm-content");
      if (field && typed() && !closing.asked && !root?.contains(event.target as Node)) void storePanel();
    };
    document.addEventListener("click", away, true);
    document.addEventListener("keydown", escape);
    document.addEventListener("focusin", elsewhere);
    document.addEventListener("mouseup", refreshPop);
    document.addEventListener("keyup", refreshPop);
    document.addEventListener("selectionchange", hideIfEmpty);
    window.addEventListener("scroll", moved, true);
    window.addEventListener("resize", moved);
    return () => {
      document.removeEventListener("click", away, true);
      document.removeEventListener("keydown", escape);
      document.removeEventListener("focusin", elsewhere);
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
      // The panel closes too, unless a note typed in it can stay with its highlight under its new number.
      if (pop?.index !== undefined) {
        const opened = pop.opened;
        const at = opened && typed() ? whereIs(opened) : -1;
        if (opened && typed() && at < 0) tell(t("phrases.noteDropped"));
        pop = at < 0 ? null : { ...pop, index: at };
      }
      // The cards dialog knows its words by their number too: it closes rather than act on other words.
      cardsFor = null;
    });
  });

  // The panel's note can change under it: notes read after it opened, or an Undo. What is typed is measured against what
  // is stored now, and an untouched panel shows it.
  $effect(() => {
    const index = pop?.index;
    const now = index === undefined ? undefined : noteOf(markers[index]);
    untrack(() => {
      if (now === undefined || !pop?.opened || pop.opened.note === now) return;
      if (draft.trim() === pop.opened.note) draft = now;
      pop.opened.note = now;
    });
  });

  const KEYS: Record<string, "highlight" | "note" | "study" | "known" | "words"> = {
    h: "highlight",
    n: "note",
    l: "study",
    k: "known",
    w: "words",
  };
  function onkey(event: KeyboardEvent) {
    // Keys pressed on the tools under a code block are theirs.
    if (inTools(event.target)) return;
    if ((event.key === "Delete" || event.key === "Backspace") && pop?.overlapping?.length && pop.index === undefined) {
      if (
        event.repeat ||
        event.isComposing ||
        event.defaultPrevented ||
        event.ctrlKey ||
        event.metaKey ||
        event.altKey ||
        event.shiftKey
      )
        return;
      event.preventDefault();
      void removeSelected();
      return;
    }
    const action = KEYS[event.key.toLowerCase()];
    if (action === "words" && !pop?.words) return;
    if (!action || event.repeat || event.isComposing || event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    if (event.target instanceof Element && event.target.closest("input, textarea, select, .cm-editor")) return;
    event.preventDefault();
    if (action === "words") void markWords();
    else if (action === "study" || action === "known") void actStatus(action);
    else void act(action);
  }
</script>

<!-- The colors to choose from: none and the palette, one checked; arrows move the choice. -->
{#snippet swatches(current: HighlightColor, pick: (color: HighlightColor) => void, labelledby: string)}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div
    class="flex flex-wrap gap-1.5"
    role="radiogroup"
    aria-labelledby={labelledby}
    onkeydown={(e) => colorKey(e, current, pick)}
  >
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

<div class="mt-2" class:hl-readonly={readonly} bind:this={root}>
  {#if !readonly}
    <div class="mb-2 flex flex-wrap items-center gap-2">
      <div class="relative inline-flex">
        <button
          class="btn !gap-1 !rounded-r-none !px-2 !py-1.5"
          class:active={defaultColor.marker}
          aria-pressed={defaultColor.marker}
          aria-label={t("phrases.marker")}
          title={t("phrases.markerTitle")}
          onmousedown={(e) => e.preventDefault()}
          onclick={useMarker}
        >
          <span class="hl-color pen" data-color={defaultColor.value || undefined} aria-hidden="true">
            <Highlighter size={16} />
          </span>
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
            {@render swatches(
              defaultColor.value,
              (color) => {
                setDefaultColor(color);
                pickingColor = false;
              },
              "default-color-label",
            )}
          </div>
        {/if}
      </div>
      {#if markers.length}
        <button
          class="btn !gap-1.5 !px-2 !py-1.5 text-[.85rem]"
          aria-haspopup="dialog"
          onclick={() => (listOpen = true)}
        >
          <ListIcon size={16} />
          {t("phrases.list", { count: markers.length })}
        </button>
      {/if}
    </div>
    {#if markers.length === 0}<p class="text-muted m-0 text-[.8rem]">{t("phrases.key")}</p>{/if}
    {#if counts.known || counts.study}
      <!-- Your own highlights, counted by word: never a share of the text, which would call everything not highlighted unknown. -->
      <p class="m-0 mt-1 text-[.85rem]" role="status" aria-live="polite">
        {t("phrases.known", { count: counts.known })} · {t("phrases.toLearn", { count: counts.study })}
      </p>
    {/if}
  {/if}
  {#if notice || (undo && undo.wrote === source)}
    <div
      class="phrase-undo fixed bottom-5 left-1/2 z-50 flex max-w-[calc(100vw-2rem)] -translate-x-1/2 items-center gap-3 rounded-lg border border-line px-4 py-2.5 shadow-lg"
      style="background: var(--panel); color: var(--text);"
      role="status"
    >
      {#if notice || !undo}
        <span>{notice}</span>
      {:else}
        <span>
          {undo.label ??
            (undo.kind === "removed"
              ? undo.count === 1
                ? t("phrases.removedOne")
                : t("phrases.removedN", { count: undo.count })
              : undo.kind === "added"
                ? t("phrases.highlighted")
                : t("phrases.changed"))}
        </span>
        <button class="btn-primary !px-3 !py-1 text-[.9rem]" onclick={undoLast}>{t("phrases.undo")}</button>
      {/if}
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
    onkeydown={readonly ? undefined : onkey}
    onmousedown={(event) => {
      if (!readonly && event.altKey && event.target instanceof Element && event.target.closest("mark.hl"))
        event.preventDefault();
    }}
    onclick={(event) => {
      hideTip();
      if (readonly) return;
      const alt = event.altKey && event.target instanceof Element ? event.target.closest<HTMLElement>("mark.hl") : null;
      if (alt?.dataset.i) {
        const i = Number(alt.dataset.i);
        // With a note, its panel opens with the confirmation ready.
        if (noteOf(markers[i])) {
          return void openPanel(i, alt.getBoundingClientRect(), true);
        }
        return void removeHere(i);
      }
      clicked(event);
    }}
    onmouseover={hover}
    onmouseout={unhover}
    onmouseleave={hideTip}
  >
    <Markdown {source} {itemId} videos after={tools} />
  </div>

  {#if warn && !listOpen}
    <div
      role="status"
      class="phrase-tip phrase-warn pointer-events-none fixed z-50 w-max max-w-[min(20rem,calc(100vw-2rem))] rounded-lg border border-line px-2.5 py-1.5 text-[.85rem] leading-snug shadow-lg"
      use:fit={warn}
      style="left: {warn.x}px; top: {warn.y}px; transform: translate(-50%, {warn.below
        ? '0'
        : '-100%'}); background: var(--panel); color: var(--text);"
    >
      {warn.text}
    </div>
  {/if}

  {#if tip}
    <div
      role="tooltip"
      class="phrase-tip pointer-events-none fixed z-50 w-max max-w-[min(24rem,calc(100vw-2rem))] break-words rounded-lg border border-line px-3 py-2 text-[.95rem] leading-snug shadow-lg"
      use:fit={tip}
      style="left: {tip.x}px; top: {tip.y}px; transform: translate(-50%, {tip.below
        ? '0'
        : '-100%'}); background: var(--panel); color: var(--text);"
    >
      <div class="mb-1 flex items-center gap-1.5 text-[.7rem] font-semibold uppercase tracking-wide text-accent">
        <MessageSquare size={12} aria-hidden="true" />
        {t("phrases.noteBtn")}
      </div>
      <div class="phrase-tip-text whitespace-pre-wrap">{tip.text}</div>
    </div>
  {/if}

  {#if pop}
    <div
      role="toolbar"
      aria-label={t("phrases.popup")}
      class="phrase-toolbar fixed z-50 flex w-max max-w-[calc(100vw-1rem)] gap-1.5 rounded-lg border border-line p-2.5 shadow-lg [&_button]:whitespace-nowrap [&_svg]:shrink-0"
      use:fit={pop}
      style="left: {pop.x}px; top: {pop.y}px; transform: translate(-50%, {pop.below
        ? '0'
        : '-100%'}); background: var(--bg);"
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
              maxlength={MAX_NOTE}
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
          <div class="text-[.8rem] text-muted" id="phrase-status-label">{t("phrases.statusLabel")}</div>
          <!-- svelte-ignore a11y_interactive_supports_focus -->
          <div
            class="flex flex-wrap gap-1.5"
            role="radiogroup"
            aria-labelledby="phrase-status-label"
            onkeydown={(e) => statusKey(e, index)}
          >
            {#each STATUS_CHOICES as choice (choice)}
              {@const on = statusOf(marker) === choice}
              <button
                class="btn !px-2 !py-1 text-[.85rem]"
                class:active={on}
                disabled={busy}
                role="radio"
                aria-checked={on}
                data-status-choice={choice}
                tabindex={on ? 0 : -1}
                title={choice === "study"
                  ? t("phrases.studyTitle")
                  : choice === "known"
                    ? t("phrases.knownTitle")
                    : t("phrases.statusNoneTitle")}
                onclick={() => pickStatus(index, choice)}
              >
                {#if choice === "study"}<BookOpen size={14} />{:else if choice === "known"}<CircleCheck
                    size={14}
                  />{:else}<CircleDashed size={14} />{/if}
                {statusName(choice)}
              </button>
            {/each}
          </div>
          <div class="text-[.8rem] text-muted" id="phrase-color-label">{t("phrases.colorLabel")}</div>
          {@render swatches(marker?.color ?? "", (color) => void setColor(index, color), "phrase-color-label")}
          {#if marker && wordCount(textOf(marker)) > 1}
            <button class="btn w-full justify-start" title={t("phrases.splitTitle")} onclick={() => splitHere(index)}>
              <WholeWord size={16} />
              {t("phrases.split")}
            </button>
          {/if}
          <div class="flex gap-1.5">
            <button class="btn-primary" disabled={busy || draft.trim() === pop.opened?.note} onclick={saveNote}>
              <Check size={16} />
              {t("common.save")}
            </button>
            <button
              class="btn ml-auto"
              class:text-bad={confirming === "panel"}
              title={confirming === "panel"
                ? t("phrases.unmarkConfirm")
                : t("phrases.remove", { phrase: short(marker ? textOf(marker) : "") })}
              onclick={() => removeHere(index)}
            >
              <X size={16} />
              {confirming === "panel" ? t("phrases.confirmShort") : t("phrases.unmarkShort")}
            </button>
          </div>
        </div>
      {:else if pop.merge}
        {@const merge = pop.merge}
        <span class="max-w-[18rem] self-center px-1 text-[.85rem]" role="alert">
          {t("phrases.mergeWarn", { count: merge.lost })}
        </span>
        <button
          class="btn text-bad"
          {@attach (button) => button.focus()}
          disabled={busy}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => {
            // Read before the popup goes: `merge` follows it.
            const { run, source: asked } = merge;
            pop = null;
            // The edit was made from the text as it was.
            if (source !== asked) return refuse(t("phrases.cannotHere"));
            run();
          }}
        >
          {t("phrases.confirmShort")}
        </button>
      {:else}
        <button
          class="btn"
          disabled={busy}
          class:active={pop.inside}
          aria-pressed={!!pop.inside}
          title={t("phrases.withKey", { action: t("phrases.highlightTitle"), key: "H" })}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => act("highlight")}
          aria-keyshortcuts="H"
        >
          <Highlighter size={16} />
          {t("phrases.highlight")}
        </button>
        <button
          class="btn"
          disabled={busy}
          title={t("phrases.withKey", { action: t("phrases.noteTitle"), key: "N" })}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => act("note")}
          aria-keyshortcuts="N"
        >
          <MessageSquare size={16} />
          {t("phrases.noteBtn")}
        </button>
        <span class="mx-0.5 w-px self-stretch bg-line" aria-hidden="true"></span>
        <button
          class="btn"
          disabled={busy}
          class:active={pop.status === "study"}
          aria-pressed={pop.status === "study"}
          title={t("phrases.withKey", { action: t("phrases.studyTitle"), key: "L" })}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => actStatus("study")}
          aria-keyshortcuts="L"
        >
          <BookOpen size={16} />
          {t("phrases.statusStudy")}
        </button>
        <button
          class="btn"
          disabled={busy}
          class:active={pop.status === "known"}
          aria-pressed={pop.status === "known"}
          title={t("phrases.withKey", { action: t("phrases.knownTitle"), key: "K" })}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => actStatus("known")}
          aria-keyshortcuts="K"
        >
          <CircleCheck size={16} />
          {t("phrases.knownBtn")}
        </button>
        {#if pop.words}
          <button
            class="btn"
            disabled={busy}
            title={t("phrases.withKey", { action: t("phrases.wordsTitle"), key: "W" })}
            onmousedown={(e) => e.preventDefault()}
            onclick={markWords}
            aria-keyshortcuts="W"
          >
            <WholeWord size={16} />
            {t("phrases.words")}
          </button>
        {/if}
        {#if pop.every}
          <button
            class="btn"
            disabled={busy}
            title={t("phrases.everyTitle")}
            onmousedown={(e) => e.preventDefault()}
            onclick={highlightEvery}
          >
            <Highlighter size={16} />
            {t("phrases.every", { count: pop.every })}
          </button>
        {/if}
        {#if pop.overlapping?.length}
          {@const noted = pop.overlapping.filter((i) => noteOf(markers[i])).length}
          <button
            class="btn"
            disabled={busy}
            class:text-bad={confirming === "selection"}
            title={confirming === "selection"
              ? t("phrases.removeInConfirm", { count: pop.overlapping.length, notes: noted })
              : t("phrases.removeInTitle", { count: pop.overlapping.length })}
            onmousedown={(e) => e.preventDefault()}
            onclick={removeSelected}
            aria-keyshortcuts="Delete"
          >
            <Eraser size={16} />
            {confirming === "selection"
              ? t("phrases.confirmShort")
              : pop.overlapping.length === 1
                ? t("phrases.removeInOne")
                : t("phrases.removeIn", { count: pop.overlapping.length })}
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
        <button class="btn !px-2 !py-0.5 text-[.85rem]" title={t("phrases.cardsAll")} onclick={() => openCards()}>
          <Layers size={14} />
          {t("phrases.cardsAllShort")}
        </button>
        <button class="tool-btn" aria-label={t("phrases.listClose")} onclick={() => (listOpen = false)}>
          <X size={16} />
        </button>
      </div>
      <div class="relative mt-1.5 flex flex-wrap items-center gap-2">
        {#if warn}
          <div
            role="status"
            class="phrase-tip pointer-events-none absolute right-0 top-full z-20 mt-1 w-max max-w-[min(20rem,80vw)] rounded-lg border border-line px-2.5 py-1.5 text-[.85rem] leading-snug shadow-lg"
            style="background: var(--panel); color: var(--text);"
          >
            {warn.text}
          </div>
        {/if}
        <label class="m-0 inline-flex items-center gap-1.5 text-[.85rem]">
          <input
            type="checkbox"
            checked={tickedShown.length > 0 && tickedShown.length === markers.filter(matching).length}
            indeterminate={tickedShown.length > 0 && tickedShown.length < markers.filter(matching).length}
            onchange={(e) =>
              (ticked = e.currentTarget.checked
                ? new Set(markers.flatMap((m, i) => (matching(m) ? [i] : [])))
                : new Set())}
          />
          {t("phrases.selectAll")}
        </label>
        <input
          class="field !w-40 !py-0.5 text-[.85rem]"
          type="search"
          bind:value={filter}
          oninput={() => (ticked = new Set())}
          placeholder={t("phrases.filter")}
          aria-label={t("phrases.filter")}
        />
        <select
          class="field !w-auto !py-0.5 text-[.85rem]"
          bind:value={statusFilter}
          aria-label={t("phrases.statusFilter")}
          onchange={() => (ticked = new Set())}
        >
          <option value="all">{t("phrases.statusAll")}</option>
          {#each STATUS_CHOICES as choice (choice)}<option value={choice}>{statusName(choice)}</option>{/each}
        </select>
        {#if tickedShown.length > 0}
          <select
            class="field !w-auto !py-0.5 text-[.85rem]"
            disabled={busy}
            aria-label={t("phrases.statusTicked", { count: tickedShown.length })}
            value="-"
            onchange={(e) => {
              const value = e.currentTarget.value;
              e.currentTarget.value = "-";
              if (value !== "-") void statusTicked(value as HighlightStatus);
            }}
          >
            <option value="-" disabled>{t("phrases.statusTicked", { count: tickedShown.length })}</option>
            {#each STATUS_CHOICES as choice (choice)}<option value={choice}>{statusName(choice)}</option>{/each}
          </select>
        {/if}
        {#if tickedShown.length > 0}
          <button
            class="btn !px-2 !py-0.5 text-[.85rem]"
            disabled={busy}
            class:text-bad={confirming === "ticked"}
            onclick={removeTicked}
          >
            <Eraser size={14} />
            {confirming === "ticked"
              ? t("phrases.confirmShort")
              : t("phrases.removeSelected", { count: tickedShown.length })}
          </button>
        {/if}
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <ul
        class="m-0 mt-1.5 flex max-h-[60vh] list-none flex-col overflow-y-auto [scrollbar-gutter:stable] p-0 pr-1"
        tabindex="0"
        aria-label={t("phrases.list", { count: markers.length })}
      >
        {#each markers as marker, index (index)}
          {#if matching(marker)}
            <!-- The card and remove buttons show on hover or focus, so a row reads as its words; they stay in the tab order. -->
            <li class="group flex items-center gap-2 border-b border-line py-1.5 last:border-b-0" data-row={index}>
              <input
                type="checkbox"
                class="shrink-0"
                checked={ticked.has(index)}
                aria-label={t("phrases.selectRow", { phrase: short(textOf(marker)) })}
                onchange={(e) => tickRow(index, e.currentTarget.checked)}
              />
              <button
                class="m-0 min-w-0 flex-1 cursor-pointer break-words border-0 bg-transparent p-0 text-left text-inherit"
                data-panel-opener
                title={t("phrases.openPanel")}
                onclick={() => openFromList(index)}
              >
                <span class="block">
                  {#if marker.color}<span
                      class="hl-color dot"
                      data-color={marker.color}
                      role="img"
                      aria-label={colorName(marker.color)}
                    ></span>{/if}
                  <FormulaText source={textOf(marker)} />
                </span>
                {#if noteOf(marker)}<span
                    class="row-note text-muted line-clamp-2 block text-[.8rem] leading-snug"
                    title={noteOf(marker)}
                  >
                    {noteOf(marker)}
                  </span>{/if}
              </button>
              <button
                class="tool-btn shrink-0 opacity-0 focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100"
                aria-label={t("phrases.cardOne", { phrase: short(textOf(marker)) })}
                title={t("phrases.cardOne", { phrase: textOf(marker) })}
                onclick={() => openCards(index)}
              >
                <Layers size={14} />
              </button>
              <div
                class="relative inline-grid shrink-0 grid-cols-2 rounded-full border border-line bg-bg p-0.5"
                role="group"
                aria-label={t("phrases.statusRow", { phrase: short(textOf(marker)) })}
              >
                <span
                  class="pointer-events-none absolute inset-y-0.5 left-0.5 w-[calc(50%-2px)] rounded-full border border-accent bg-accent/15 transition-[transform,opacity] duration-150 motion-reduce:transition-none {statusOf(
                    marker,
                  ) === 'known'
                    ? 'translate-x-full'
                    : ''} {statusOf(marker) ? 'opacity-100' : 'opacity-0'}"
                  aria-hidden="true"
                ></span>
                {#each ["study", "known"] as const as choice (choice)}
                  <button
                    class="relative z-10 inline-flex cursor-pointer items-center justify-center gap-1 whitespace-nowrap rounded-full border-0 bg-transparent px-2 py-1 text-[.8rem] transition-colors hover:text-accent {statusOf(
                      marker,
                    ) === choice
                      ? 'font-medium text-accent'
                      : 'text-muted'}"
                    aria-pressed={statusOf(marker) === choice}
                    disabled={busy}
                    data-status-toggle={choice}
                    title={statusOf(marker) === choice
                      ? t("phrases.statusNoneTitle")
                      : choice === "study"
                        ? t("phrases.studyTitle")
                        : t("phrases.knownTitle")}
                    onclick={() => toggleStatus(index, statusOf(marker) === choice ? "" : choice, choice)}
                  >
                    {#if choice === "study"}<BookOpen size={14} />{:else}<CircleCheck size={14} />{/if}
                    {statusName(choice)}
                  </button>
                {/each}
              </div>
              <button
                class="tool-btn shrink-0 focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100 {confirming ===
                `row${index}`
                  ? ''
                  : 'opacity-0'}"
                class:text-bad={confirming === `row${index}`}
                aria-label={t("phrases.remove", { phrase: short(textOf(marker)) })}
                title={confirming === `row${index}`
                  ? t("phrases.unmarkConfirm")
                  : t("phrases.remove", { phrase: textOf(marker) })}
                onclick={() => removeHere(index, `row${index}`)}
              >
                <X size={14} />
              </button>
            </li>
          {/if}
        {/each}
      </ul>
      {#if !markers.some(matching)}<p class="text-muted m-0 mt-2 text-[.85rem]">{t("phrases.noMatch")}</p>{/if}
    </dialog>
  {/if}
  {#if cardsFor && itemId !== undefined}
    <HighlightCardsDialog {itemId} words={cardsFor} prepare={prepareCards} close={cardsClosed} />
  {/if}
</div>
