<script lang="ts">
  import { markdown } from "@codemirror/lang-markdown";
  import { EditorView, placeholder } from "@codemirror/view";
  import { minimalSetup } from "codemirror";
  import { onMount } from "svelte";

  let {
    value = $bindable(),
    view = $bindable(),
    label,
  }: { value: string; view?: EditorView; label: string } = $props();

  let host: HTMLDivElement;

  onMount(() => {
    view = new EditorView({
      parent: host,
      doc: value,
      extensions: [
        minimalSetup,
        markdown(),
        EditorView.lineWrapping,
        placeholder("Write in Markdown. Formulas go between $ signs."),
        EditorView.contentAttributes.of({ "aria-label": label }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) value = update.state.doc.toString();
        }),
      ],
    });
    return () => view?.destroy();
  });
</script>

<div class="editor" bind:this={host}></div>
