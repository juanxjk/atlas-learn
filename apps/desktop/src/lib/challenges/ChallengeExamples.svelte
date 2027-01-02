<script lang="ts">
  // The visible tests of a challenge, on its page and on its card in a topic.
  import type { Example } from "../api";
  import CallText from "./CallText.svelte";
  import { t } from "../i18n.svelte";

  let {
    fn,
    examples,
    anyOrder,
    hiddenNote,
    level,
  }: {
    fn: string;
    examples: Example[];
    anyOrder: boolean;
    /** What to say about the hidden tests, which only the screen around knows. */
    hiddenNote: string;
    /** The level of the heading, under the title of the challenge. */
    level: 3 | 4;
  } = $props();

  // A long value scrolls inside its box, and the macOS webview gives such a box no focus by
  // itself. Short values stay out of the Tab order.
  const reach = (length: number) => (length > 200 ? 0 : undefined);
</script>

{#if anyOrder}<p class="text-muted">{t("runner.anyOrder")}</p>{/if}
<svelte:element this={`h${level}`}>{t("runner.examples")}</svelte:element>
{#each examples as example}
  <dl class="example-list">
    <dt>{t("runner.call")}</dt>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <dd tabindex={reach(example.args.join().length)}><code><CallText {fn} args={example.args} /></code></dd>
    <dt>{t("runner.returns")}</dt>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <dd tabindex={reach(example.expected.length)}><code><bdi>{example.expected}</bdi></code></dd>
  </dl>
{/each}
<p class="text-muted">{hiddenNote}</p>
