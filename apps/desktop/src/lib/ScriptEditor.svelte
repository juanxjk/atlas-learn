<script lang="ts">
  import { foldGutter, LanguageDescription, syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, EditorState, Prec, type Extension } from "@codemirror/state";
  import { EditorView, highlightActiveLineGutter, keymap, lineNumbers } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
  import { onMount } from "svelte";
  import { lineBreak, runLanguage } from "./codeDraft";
  import { editorPhrases, editorSetup, leaveHint } from "./editorSetup";
  import { t } from "./i18n.svelte";
  import { sandboxCompletion } from "./sandboxCompletion";

  let {
    initial,
    language = "",
    filename = "",
    label,
    change,
    run,
    active = true,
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
  } = $props();

  const hintId = $props.id();
  const noteId = `${hintId}-locked`;
  let host: HTMLDivElement;

  // The text, cursor and undo history live as long as this component. The label and language follow their props.
  const words = new Compartment();
  const syntax = new Compartment();
  const sandbox = new Compartment();
  // One source per language for the life of the editor: completion matches sources by identity, and a new one each time would close the list.
  const sources = { lua: sandboxCompletion("lua"), javascript: sandboxCompletion("javascript") };
  /** The names the runner really has, for a script by its language or for a file by its name; nothing for a file it cannot run. */
  const completion = (): Extension => {
    const runs = filename ? runLanguage(filename) : language === "lua" ? "lua" : "javascript";
    return runs ? EditorState.languageData.of(() => [{ autocomplete: sources[runs] }]) : [];
  };
  let view: EditorView | undefined;
  /** A code file with mixed or lone-carriage-return line breaks is only shown: saving it would change every break. */
  let locked = $state(false);
  const wording = () => [
    EditorView.contentAttributes.of({ "aria-label": label ?? t("script.label"), "aria-describedby": locked ? `${noteId} ${hintId}` : hintId }),
    editorPhrases(),
  ];

  /** The language for a file name, or else a language name. One that fails to load leaves the text plain. */
  async function support(name: string, tag: string): Promise<Extension> {
    const description = name ? LanguageDescription.matchFilename(languages, name) : LanguageDescription.matchLanguageName(languages, tag, false);
    try {
      return (await description?.load()) ?? [];
    } catch {
      return [];
    }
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
    support(name, language).then((next) => {
      if (asked === latest && view === target) target.dispatch({ effects: syntax.reconfigure(next) });
    });
  });

  // The file name can change under an open editor, and with it what can be run and completed.
  $effect(() => {
    const next = completion();
    view?.dispatch({ effects: sandbox.reconfigure(next) });
  });

  $effect(() => {
    if (active) view?.requestMeasure();
  });

  onMount(() => {
    // Only saved code files (those with a name) must keep every byte; scripts and solutions may have their breaks made even.
    const exact = lineBreak(initial);
    locked = filename !== "" && exact === null;
    const separator = exact ?? (initial.includes("\r\n") ? "\r\n" : "\n");
    let closed = false;
    support(filename, language).then((loaded) => {
      if (closed) return;
      view = new EditorView({
        parent: host,
        doc: initial,
        extensions: [
          // Read when pressed: a screen can start offering Run, or stop, while the editor stays open.
          Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (run ? (run(), true) : false) }])),
          editorSetup({ words: true }),
          lineNumbers(),
          highlightActiveLineGutter(),
          foldGutter({ openText: "⌄", closedText: "›" }),
          syntax.of(loaded),
          sandbox.of(completion()),
          syntaxHighlighting(classHighlighter),
          words.of(wording()),
          locked ? EditorState.readOnly.of(true) : [],
          EditorView.updateListener.of((update) => {
            const { doc } = update.state;
            if (update.docChanged && !locked) change(doc.sliceString(0, doc.length, separator));
          }),
        ],
      });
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
<div class="editor code" bind:this={host}></div>
<p id={hintId} class="mt-1 mb-0 text-[.8rem] text-muted">{leaveHint()}</p>
