// The Run and Open buttons under the code blocks of the notes of a Browse page. One run at a time for the whole page;
// nothing runs unless Run is pressed, and Open only hands the text to an editor. The buttons sit in the rendered note, in a `data-note-ui` subtree that the highlight code skips,
// and are drawn again after every render; what they show (a run, its output, the tick) lives here, by block.
import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { mount, unmount } from "svelte";
import type { Outcome } from "./api";
import { checkFileName, runLanguage } from "./codeDraft";
import { byteSize, MAX_RUN_BYTES } from "./codeStatus";
import { formatNumber, t } from "./i18n.svelte";
import { codeBlocks, pairCodeBlocks, type CodeBlock } from "./markdown";
import { createOwnership, hasRead, noteConsentKey, setRead } from "./noteConsent.svelte";
import NoteCodeTools from "./NoteCodeTools.svelte";
import { createRunSession } from "./runSession.svelte";

/** A run shorter than this never shows as running. */
export const SLOW_RUN_MS = 200;

/** A saved note, by its id and the revision on show. */
export type NoteRef = { id: number; revision: number };

/** Why a block cannot run, in words for the reader, or nothing. The runner takes at most `MAX_RUN_BYTES` of source. */
export function runBlocked(block: Pick<CodeBlock, "run" | "text">): string {
  if (!block.run) return t("run.notRunnable");
  return byteSize(block.text) > MAX_RUN_BYTES ? t("status.tooBigToRun", { limit: formatNumber(MAX_RUN_BYTES) }) : "";
}

/** The name of a block's language as the app knows it ("Lua", "Python"), or null: the word after the fence is never shown. */
export function languageName(block: Pick<CodeBlock, "lang" | "run">): string | null {
  if (block.run === "lua") return "Lua";
  if (block.run === "javascript") return "JavaScript";
  return block.lang ? (LanguageDescription.matchLanguageName(languages, block.lang, false)?.name ?? null) : null;
}

/** Extensions a language is better known by than the first one language-data lists for it. */
const PREFERRED: Record<string, string> = { Python: "py", LaTeX: "tex" };

/**
 * The name a block gets as a new file: `example.<extension>` for a language the app knows, from a fixed choice per
 * language, or `snippet.txt`. Never made from the word after the fence. A block Run refuses never becomes a file that
 * runs: `node` and `ecmascript`, which language-data reads as JavaScript, get `snippet.txt`.
 */
export function fileNameFor(block: Pick<CodeBlock, "lang" | "run">): string {
  if (block.run) return block.run === "lua" ? "example.lua" : "example.js";
  const language = block.lang ? LanguageDescription.matchLanguageName(languages, block.lang, false) : null;
  const extension = language
    ? (PREFERRED[language.name] ??
      language.extensions.find((e) => /^[a-z0-9]{1,10}$/.test(e) && LanguageDescription.matchFilename(languages, `example.${e}`) === language))
    : undefined;
  const name = extension ? `example.${extension}` : "snippet.txt";
  return checkFileName(name, [], -1) === null && runLanguage(name) === null ? name : "snippet.txt";
}

/** What the buttons of one block show. */
export type BlockView = {
  /** This block's run is going on: its button is Stop. */
  running: boolean;
  /** A run is going on somewhere on the page: every other Run waits. */
  busy: boolean;
  /** The tick is asked for: Run was pressed on code that did not start in the app. */
  gate: boolean;
  ticked: boolean;
  result: { outcome: Outcome | null; error: string } | null;
};

/**
 * Call while a component starts (it holds a run session); `dispose` when the page is left. `open` takes a block to an
 * editor; the page is left for it, so a run going on stops.
 */
export function createNoteCode(options: {
  noteOwn: (id: number, revision: number) => Promise<boolean>;
  profile: () => string;
  open?: (block: CodeBlock) => void;
}) {
  const session = createRunSession();
  const ownership = createOwnership(options.noteOwn);
  /** The block whose run is going on, by `stateKey`. */
  let running = $state<string | null>(null);
  /** The run has lasted long enough to be shown: a quick one swaps only the output, so nothing flickers. */
  let slow = $state(false);
  let slowTimer: ReturnType<typeof setTimeout> | undefined;
  const results = $state<Record<string, { outcome: Outcome | null; error: string }>>({});
  const gates = $state<Record<string, boolean>>({});
  /** The blocks now drawn, by note: a result is kept only for a block still there. */
  const shown = new Map<number, Set<string>>();
  /** Which tool had the focus, so a new render can give it back. */
  let focused: { note: number; key: string; part: string } | null = null;
  let ticket = 0;
  let closed = false;

  // A block is its note, its place among the code blocks, its language and its exact text: a change to any of them is
  // another block, so what was shown for the old one goes.
  const stateKey = (note: number, block: CodeBlock) => `${note}\u0000${block.index}\u0000${block.lang}\u0000${block.text}`;
  const consentKey = (note: NoteRef, block: CodeBlock) => noteConsentKey(options.profile(), note.id, block);
  const allowed = (note: NoteRef, block: CodeBlock) => ownership.own(note.id, note.revision) || hasRead(consentKey(note, block));

  /** Runs a block, on its Run button only. "gated" when the tick is asked for first. */
  async function run(note: NoteRef, block: CodeBlock): Promise<"ran" | "gated" | "refused"> {
    if (closed || !block.run || runBlocked(block) || session.running) return "refused";
    const key = stateKey(note.id, block);
    if (!allowed(note, block)) {
      gates[key] = true;
      return "gated";
    }
    const mine = ++ticket;
    running = key;
    slow = false;
    clearTimeout(slowTimer);
    slowTimer = setTimeout(() => {
      slow = true;
      delete results[key];
    }, SLOW_RUN_MS);
    const outcome = await session.script(block.run, block.text);
    const error = session.error;
    session.clearError();
    // Left meanwhile, or the block changed: a late result is dropped.
    if (mine !== ticket || closed) return "ran";
    clearTimeout(slowTimer);
    running = null;
    if (shown.get(note.id)?.has(key)) results[key] = { outcome: outcome ?? null, error };
    return "ran";
  }

  /** Draws the tools of a note's code blocks into `root`, which holds `render(source)`, and takes them away again. */
  function attach(root: HTMLElement, note: NoteRef, source: string): () => void {
    const pairs = pairCodeBlocks(root, codeBlocks(source)).filter(({ block }) => block.fenced);
    const keys = new Set(pairs.map(({ block }) => stateKey(note.id, block)));
    // What belonged to blocks of this note that are gone (its text was saved changed) goes with them.
    const prefix = `${note.id}\u0000`;
    for (const list of [results, gates]) for (const key of Object.keys(list)) if (key.startsWith(prefix) && !keys.has(key)) delete list[key];
    // A run of a block that is gone can no longer be seen or stopped.
    if (running?.startsWith(prefix) && !keys.has(running)) leave();
    shown.set(note.id, keys);
    if (pairs.length > 0) ownership.want(note.id, note.revision);
    const hosts: HTMLElement[] = [];
    const tools: ReturnType<typeof mount>[] = [];
    for (const { block, code } of pairs) {
      const key = stateKey(note.id, block);
      const host = document.createElement("div");
      host.dataset.noteUi = "";
      host.addEventListener("focusin", (event) => {
        const part = partOf(event.target);
        if (part) focused = { note: note.id, key, part };
      });
      host.addEventListener("focusout", (event) => {
        // A tool that a new render took away is gone from the page by then: its place is kept. One still there lost the
        // focus to the user (another element, or none, as a click on the text), so a later render must not take it back.
        const was = focused;
        const left = event.target as Node;
        queueMicrotask(() => {
          if (focused === was && left.isConnected) focused = null;
        });
      });
      code.parentElement!.after(host);
      hosts.push(host);
      tools.push(mount(NoteCodeTools, { target: host, props: { code: controller, note, block } }));
    }
    // The render took the focused tool away: the same tool of the same block gets it back.
    const lost = !document.activeElement || document.activeElement === document.body;
    if (focused && focused.note === note.id && lost) {
      const at = pairs.findIndex(({ block }) => stateKey(note.id, block) === focused!.key);
      if (at >= 0) find(hosts[at], focused.part)?.focus();
    }
    return () => {
      for (const tool of tools) void unmount(tool);
      for (const host of hosts) host.remove();
      if (shown.get(note.id) === keys) shown.delete(note.id);
    };
  }

  /** The list of notes was left for an editor: a run stops, and its result is dropped when it comes. */
  function leave() {
    if (running === null) return;
    ticket++;
    clearTimeout(slowTimer);
    running = null;
    session.stop();
  }

  /** Takes a block to an editor, on its Open button only; nothing runs. "gated" when the tick is asked for first. */
  function open(note: NoteRef, block: CodeBlock): "opened" | "gated" | "refused" {
    if (closed || !block.fenced || !options.open) return "refused";
    if (!allowed(note, block)) {
      gates[stateKey(note.id, block)] = true;
      return "gated";
    }
    leave();
    options.open(block);
    return "opened";
  }

  const controller = {
    attach,
    run,
    open,
    view(note: NoteRef, block: CodeBlock): BlockView {
      const key = stateKey(note.id, block);
      const gate = gates[key] === true && !ownership.own(note.id, note.revision);
      return {
        running: slow && session.running && running === key,
        busy: slow && session.running,
        gate,
        // Only a shown gate has a tick to read: the blocks of an own note never build its key, which holds their whole text.
        ticked: gate && hasRead(consentKey(note, block)),
        result: results[key] ?? null,
      };
    },
    /** The tick, or taking it back. Kept in memory for this profile, note, language and text only. */
    read(note: NoteRef, block: CodeBlock, value: boolean) {
      setRead(consentKey(note, block), value);
    },
    stop() {
      session.stop();
    },
    leave,
    /** The page was left: the run stops, and nothing that arrives later is shown. */
    dispose() {
      closed = true;
      ticket++;
      clearTimeout(slowTimer);
      session.dispose();
      ownership.dispose();
    },
  };
  return controller;
}

export type NoteCode = ReturnType<typeof createNoteCode>;

/** The part of a block's tools an element is: a button by its `data-part`, or the tick. */
function partOf(target: EventTarget | null): string | null {
  if (!(target instanceof Element)) return null;
  if (target.matches("input[type=checkbox]")) return "tick";
  return target.closest<HTMLElement>("[data-part]")?.dataset.part ?? null;
}

function find(host: HTMLElement, part: string): HTMLElement | null {
  return part === "tick" ? host.querySelector<HTMLElement>("input[type=checkbox]") : host.querySelector<HTMLElement>(`[data-part="${part}"]`);
}
