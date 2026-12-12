<script lang="ts">
  import { LanguageDescription, syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, EditorState, Prec, type Extension } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
  import { onMount } from "svelte";
  import { lineBreak } from "./codeDraft";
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
  let host: HTMLDivElement;

  // The text, cursor and undo history live as long as this component. The label and language follow their props.
  const words = new Compartment();
  const syntax = new Compartment();
  let view: EditorView | undefined;
  const wording = () => [
    EditorView.contentAttributes.of({ "aria-label": label ?? t("script.label"), "aria-describedby": hintId }),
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

  $effect(() => {
    if (active) view?.requestMeasure();
  });

  onMount(() => {
    const separator = lineBreak(initial);
    let closed = false;
    // One source for the life of the editor: completion matches sources by identity, and a new one each time would close the list.
    const names = sandboxCompletion(language === "lua" ? "lua" : "javascript");
    support(filename, language).then((loaded) => {
      if (closed) return;
      view = new EditorView({
        parent: host,
        doc: initial,
        extensions: [
          run ? Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (run?.(), true) }])) : [],
          editorSetup({ words: true }),
          lineNumbers(),
          syntax.of(loaded),
          // Sandbox globals only make sense for scripts the runner runs, not for saved code files.
          filename ? [] : EditorState.languageData.of(() => [{ autocomplete: names }]),
          syntaxHighlighting(classHighlighter),
          words.of(wording()),
          EditorView.updateListener.of((update) => {
            const { doc } = update.state;
            if (update.docChanged) change(doc.sliceString(0, doc.length, separator));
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

<div class="editor" bind:this={host}></div>
<p id={hintId} class="mt-1 mb-0 text-[.8rem] text-muted">{leaveHint()}</p>
