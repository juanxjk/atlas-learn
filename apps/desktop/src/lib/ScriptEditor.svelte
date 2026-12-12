<script lang="ts">
  import { LanguageDescription, syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, EditorState, Prec } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
  import { onMount } from "svelte";
  import { editorPhrases, editorSetup, leaveHint } from "./editorSetup";
  import { t } from "./i18n.svelte";
  import { sandboxCompletion } from "./sandboxCompletion";

  let {
    initial,
    language,
    change,
    run,
  }: { initial: string; language: string; change: (text: string) => void; run: () => void } = $props();

  const hintId = $props.id();
  let host: HTMLDivElement;

  // Re-created for each language by the parent, so the props are read once. The label follows the picker.
  const words = new Compartment();
  let view: EditorView | undefined;
  const wording = () => [
    EditorView.contentAttributes.of({ "aria-label": t("script.label"), "aria-describedby": hintId }),
    editorPhrases(),
  ];

  $effect(() => {
    const next = wording();
    view?.dispatch({ effects: words.reconfigure(next) });
  });

  onMount(() => {
    let closed = false;
    // One source for the life of the editor: completion matches sources by identity, and a new one each time would close the list.
    const names = sandboxCompletion(language === "lua" ? "lua" : "javascript");
    const description = LanguageDescription.matchLanguageName(languages, language, false);
    Promise.resolve(description?.load()).then((support) => {
      if (closed) return;
      view = new EditorView({
        parent: host,
        doc: initial,
        extensions: [
          Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (run(), true) }])),
          editorSetup({ words: true }),
          lineNumbers(),
          support ?? [],
          EditorState.languageData.of(() => [{ autocomplete: names }]),
          syntaxHighlighting(classHighlighter),
          words.of(wording()),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) change(update.state.doc.toString());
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
