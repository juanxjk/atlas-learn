<script lang="ts">
  import { LanguageDescription, syntaxHighlighting } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Prec } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers } from "@codemirror/view";
  import { classHighlighter } from "@lezer/highlight";
  import { minimalSetup } from "codemirror";
  import { onMount } from "svelte";
  import { t } from "./i18n.svelte";

  let {
    initial,
    language,
    change,
    run,
  }: { initial: string; language: string; change: (text: string) => void; run: () => void } = $props();

  let host: HTMLDivElement;

  // Re-created for each language by the parent, so the props are read once.
  onMount(() => {
    let view: EditorView | undefined;
    let closed = false;
    const description = LanguageDescription.matchLanguageName(languages, language, false);
    Promise.resolve(description?.load()).then((support) => {
      if (closed) return;
      view = new EditorView({
        parent: host,
        doc: initial,
        extensions: [
          Prec.highest(keymap.of([{ key: "Mod-Enter", run: () => (run(), true) }])),
          minimalSetup,
          lineNumbers(),
          support ?? [],
          syntaxHighlighting(classHighlighter),
          EditorView.contentAttributes.of({ "aria-label": t("script.label") }),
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
