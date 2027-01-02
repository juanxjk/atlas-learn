<script lang="ts">
  import { t } from "../i18n.svelte";

  /** The text is built by the core when the refusal happens, so copying waits for nothing. */
  let { text }: { text: string } = $props();

  let copied = $state(false);
  /** A copy the system refused: the text is then shown to be selected by hand. */
  let failed = $state(false);

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      failed = false;
    } catch {
      failed = true;
    }
  }
</script>

<div class="flex flex-col gap-2">
  <div class="actions m-0">
    <button type="button" class="btn" onclick={copy}>{copied ? t("import.copied") : t("import.copyFix")}</button>
  </div>
  {#if failed}
    <p class="m-0 text-bad" role="alert">{t("import.copyFailed")}</p>
    <pre class="m-0 max-h-48 overflow-auto text-ink">{text}</pre>
  {/if}
</div>
