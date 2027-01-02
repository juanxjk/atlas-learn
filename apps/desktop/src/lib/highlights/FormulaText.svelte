<script lang="ts">
  // The text of a highlight, or of the sentence around it, as a list shows it: formulas drawn, inline formatting marks
  // and escapes left out. Everything that is not a formula is plain text.
  import { plainWord } from "./highlightWords";
  import { splitFormulas } from "../markdown/highlightSyntax";
  import { renderFormula } from "../markdown/markdown";

  const { source }: { source: string } = $props();
  // `plainWord` trims: the spaces that part a stretch of text from a formula are put back.
  const spaced = (text: string) => {
    const plain = plainWord(text);
    return plain ? (/^\s/.test(text) ? " " : "") + plain + (/\s$/.test(text) ? " " : "") : /\s/.test(text) ? " " : "";
  };
</script>

<!-- One line, so that no space is added between the parts. -->
<!-- eslint-disable-next-line svelte/no-at-html-tags -- `renderFormula` returns KaTeX output passed through DOMPurify -->
{#each splitFormulas(source) as part, i (i)}{#if part.tex}{@html renderFormula(part.text.slice(1, -1))}{:else}{spaced(
      part.text,
    )}{/if}{/each}
