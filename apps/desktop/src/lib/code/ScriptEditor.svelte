<script lang="ts">
  import { foldGutter, LanguageDescription, syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, EditorState, Prec, type Extension } from "@codemirror/state";
  import { EditorView, highlightActiveLineGutter, keymap, lineNumbers } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
  import { onMount, type Snippet } from "svelte";
  import { lineBreak, runLanguage } from "./codeDraft";
  import { byteSize, statusFor, type EditorStatus } from "./codeStatus";
  import { editorPrefs, setFontSize, SIZE_DEFAULT } from "./editorPrefs.svelte";
  import { editorPhrases, editorSetup, leaveHint } from "../ui/editorSetup";
  import { t } from "../i18n.svelte";
  import { sandboxCompletion } from "./sandboxCompletion";

  let {
    initial,
    language = "",
    filename = "",
    label,
    change,
    run,
    active = true,
    wrap = false,
    status,
    below,
    ready,
  }: {
    initial: string;
    /** The language to highlight, or else a file name to guess it from. A new file name changes the highlighting in place. */
    language?: string;
    filename?: string;
    /** The editor's accessible name; the scratchpad's by default. */
    label?: string;
    change: (text: string) => void;
    run?: () => void;
    /** False while the editor is kept out of sight, as for another file's tab. Showing it again re-measures it. */
    active?: boolean;
    /** Long lines wrap instead of scrolling sideways. It can change while the editor is open. */
    wrap?: boolean;
    /** Told the cursor, the size and the line break whenever they change, for a status bar. */
    status?: (status: EditorStatus) => void;
    /** Shown between the editor and the hint under it, such as a status bar. */
    below?: Snippet;
    /** Told once, when the editor is there: `getText` and `replaceText` work from then on. */
    ready?: () => void;
  } = $props();

  const hintId = $props.id();
  const noteId = `${hintId}-locked`;
  let host: HTMLDivElement;

  // The text, cursor and undo history live as long as this component. The label and language follow their props.
  const words = new Compartment();
  const syntax = new Compartment();
  const sandbox = new Compartment();
  const wrapping = new Compartment();
  // One source per language for the life of the editor: completion matches sources by identity, and a new one each time would close the list.
  const sources = { lua: sandboxCompletion("lua"), javascript: sandboxCompletion("javascript") };
  /** The names the runner really has, for a script by its language or for a file by its name; nothing for a file it cannot run. */
  const completion = (): Extension => {
    const runs = filename ? runLanguage(filename) : language === "lua" ? "lua" : "javascript";
    return runs ? EditorState.languageData.of(() => [{ autocomplete: sources[runs] }]) : [];
  };
  let view: EditorView | undefined;
  /** The line break the text is read back with. The editor's own document holds lines only. */
  let separator: "\r\n" | "\n" = "\n";
  /** A code file with mixed or lone-carriage-return line breaks is only shown: saving it would change every break. */
  let locked = $state(false);
  const wording = () => [
    EditorView.contentAttributes.of({
      "aria-label": label ?? t("script.label"),
      "aria-describedby": locked ? `${noteId} ${hintId}` : hintId,
    }),
    editorPhrases(),
  ];

  /** The language for a file name, or else a language name. One that fails to load leaves the text plain. */
  async function support(name: string, tag: string): Promise<Extension> {
    const description = name
      ? LanguageDescription.matchFilename(languages, name)
      : LanguageDescription.matchLanguageName(languages, tag, false);
    try {
      return (await description?.load()) ?? [];
    } catch {
      return [];
    }
  }

  /** The text as it is saved or run: with the file's own line break. */
  export function getText(): string {
    return view ? view.state.doc.sliceString(0, view.state.doc.length, locked ? "\n" : separator) : "";
  }

  /** True when the focus was asked for before the editor was there. */
  let wanted = false;

  /** Puts the cursor in the editor, once it is there when it is still loading. */
  export function focus() {
    wanted = !view;
    view?.focus();
  }

  /**
   * Puts `text` in place of everything, as one undoable change that leaves the cursor at the start.
   * The editor keeps lines only, so the text comes back out with the file's own line break. False when it cannot: no editor yet, or a locked file.
   */
  export function replaceText(text: string): boolean {
    if (!view || locked) return false;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: text },
      selection: { anchor: 0 },
      scrollIntoView: true,
      userEvent: "input.example",
    });
    return true;
  }

  $effect(() => {
    const next = wording();
    view?.dispatch({ effects: words.reconfigure(next) });
  });

  let latest = 0;
  $effect(() => {
    const name = filename;
    const asked = ++latest;
    if (!view) return;
    const target = view;
    void support(name, language).then((next) => {
      if (asked === latest && view === target) target.dispatch({ effects: syntax.reconfigure(next) });
    });
  });

  // The file name can change under an open editor, and with it what can be run and completed.
  $effect(() => {
    const next = completion();
    view?.dispatch({ effects: sandbox.reconfigure(next) });
  });

  $effect(() => {
    const next = wrap ? EditorView.lineWrapping : [];
    view?.dispatch({ effects: wrapping.reconfigure(next) });
  });

  // A new size changes every line's height, so the editor measures itself again.
  $effect(() => {
    void editorPrefs.fontSize;
    view?.requestMeasure();
  });

  $effect(() => {
    if (active) view?.requestMeasure();
  });

  onMount(() => {
    // Only saved code files (those with a name) must keep every byte; scripts and solutions may have their breaks made even.
    const exact = lineBreak(initial);
    locked = filename !== "" && exact === null;
    separator = (exact ?? (initial.includes("\r\n") ? "\r\n" : "\n")) as "\r\n" | "\n";
    let closed = false;
    // The size is measured when the text changes, not on every move of the cursor.
    let bytes = 0;
    const report = (doc: EditorView["state"]["doc"], head: number) =>
      status?.(statusFor(doc, head, bytes, locked ? null : separator));
    void support(filename, language).then((loaded) => {
      if (closed) return;
      view = new EditorView({
        parent: host,
        doc: initial,
        extensions: [
          // Zoom works only inside an editor, so the fields around it are left alone. Both plus keys, as keyboards differ.
          Prec.high(
            keymap.of([
              { key: "Mod-=", run: () => (setFontSize(editorPrefs.fontSize + 1), true) },
              { key: "Mod-+", run: () => (setFontSize(editorPrefs.fontSize + 1), true) },
              { key: "Mod--", run: () => (setFontSize(editorPrefs.fontSize - 1), true) },
              { key: "Mod-0", run: () => (setFontSize(SIZE_DEFAULT), true) },
            ]),
          ),
          // Read when pressed: a screen can start offering Run, or stop, while the editor stays open.
          Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (run ? (run(), true) : false) }])),
          editorSetup({ words: true }),
          lineNumbers(),
          highlightActiveLineGutter(),
          foldGutter({ openText: "⌄", closedText: "›" }),
          syntax.of(loaded),
          sandbox.of(completion()),
          wrapping.of(wrap ? EditorView.lineWrapping : []),
          syntaxHighlighting(classHighlighter),
          words.of(wording()),
          locked ? EditorState.readOnly.of(true) : [],
          EditorView.updateListener.of((update) => {
            const { doc } = update.state;
            if (update.docChanged) {
              const text = doc.sliceString(0, doc.length, locked ? "\n" : separator);
              bytes = byteSize(text);
              if (!locked) change(text);
            }
            if (update.docChanged || update.selectionSet) report(update.state.doc, update.state.selection.main.head);
          }),
        ],
      });
      bytes = byteSize(view.state.doc.sliceString(0, view.state.doc.length, locked ? "\n" : separator));
      report(view.state.doc, view.state.selection.main.head);
      // Not when something else has taken the focus since: only from nowhere, or from an editor now out of sight.
      const held = document.activeElement;
      if (wanted && active && (held === document.body || held?.closest("[hidden]"))) view.focus();
      ready?.();
    });
    return () => {
      closed = true;
      view?.destroy();
    };
  });
</script>

{#if locked}
  <p id={noteId} class="mt-0 mb-1 text-[.85rem]" role="note">{t("script.mixedBreaks")}</p>
{/if}
<div class="editor code" style="--code-size: {editorPrefs.fontSize}px" bind:this={host}></div>
{@render below?.()}
<p id={hintId} class="mt-1 mb-0 text-[.8rem] text-muted">{leaveHint()}</p>
