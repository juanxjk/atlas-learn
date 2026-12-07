<script lang="ts">
  import { LanguageDescription, syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, EditorState, Prec } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
  import { onMount } from "svelte";
  import { lineBreak } from "./codeDraft";
  import { editorPhrases, editorSetup } from "./editorSetup";
  import { t } from "./i18n.svelte";
  import { sandboxCompletion } from "./sandboxCompletion";

  let {
    initial,
    language = "",
    filename = "",
    label,
    change,
    run,
  }: {
    initial: string;
    /** The language to highlight, or else a file name to guess it from. */
    language?: string;
    filename?: string;
    /** The editor's accessible name; the scratchpad's by default. */
    label?: string;
    change: (text: string) => void;
    run?: () => void;
  } = $props();

  let host: HTMLDivElement;

  // Re-created for each language by the parent, so the props are read once. The label follows the picker.
  const words = new Compartment();
  let view: EditorView | undefined;
  const wording = () => [
    EditorView.contentAttributes.of({ "aria-label": label ?? t("script.label"), "aria-description": t("editor.leaveHint") }),
    editorPhrases(),
  ];

  $effect(() => {
    const next = wording();
    view?.dispatch({ effects: words.reconfigure(next) });
  });

  onMount(() => {
    const separator = lineBreak(initial);
    let closed = false;
    const description = filename
      ? LanguageDescription.matchFilename(languages, filename)
      : LanguageDescription.matchLanguageName(languages, language, false);
    // A language that fails to load leaves the text plain.
    Promise.resolve(description?.load()).catch(() => undefined).then((support) => {
      if (closed) return;
      view = new EditorView({
        parent: host,
        doc: initial,
        extensions: [
          run ? Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (run?.(), true) }])) : [],
          editorSetup({ words: true }),
          lineNumbers(),
          support ?? [],
          // Sandbox globals only make sense for scripts the runner runs, not for saved code files.
          filename
            ? []
            : EditorState.languageData.of(() => [{ autocomplete: sandboxCompletion(language === "lua" ? "lua" : "javascript") }]),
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
<p class="muted small">{t("editor.leaveHint")}</p>
