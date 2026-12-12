<script lang="ts">
  import { markdown } from "@codemirror/lang-markdown";
  import { syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, EditorState } from "@codemirror/state";
  import { EditorView, placeholder } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
    import { onMount } from "svelte";
  import { fenceCompletion } from "./fenceCompletion";
  import { editorPhrases, editorSetup } from "./editorSetup";
  import { t } from "./i18n.svelte";

  let {
    value = $bindable(),
    view = $bindable(),
    label,
  }: { value: string; view?: EditorView; label: string } = $props();

  let host: HTMLDivElement;
  // The texts are read again when the language or label changes, so an open editor follows the picker.
  const words = new Compartment();
  const wording = () => [
    placeholder(t("note.placeholder")),
    EditorView.contentAttributes.of({ "aria-label": label, "aria-description": t("editor.leaveHint") }),
    editorPhrases(),
  ];

  $effect(() => {
    const next = wording();
    view?.dispatch({ effects: words.reconfigure(next) });
  });

  onMount(() => {
    view = new EditorView({
      parent: host,
      doc: value,
      extensions: [
        editorSetup({ words: false }),
        // Each language is loaded from the app's own files when a code block first names it.
        markdown({ codeLanguages: languages, completeHTMLTags: false }),
        syntaxHighlighting(classHighlighter),
        EditorState.languageData.of(() => [{ autocomplete: fenceCompletion }]),
        EditorView.lineWrapping,
        words.of(wording()),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) value = update.state.doc.toString();
        }),
      ],
    });
    return () => view?.destroy();
  });
</script>

<div class="editor" bind:this={host}></div>
<p class="muted small">{t("editor.leaveHint")}</p>
