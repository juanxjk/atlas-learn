<script lang="ts">
  /**
   * The note over code that did not come from the user: it runs only after they say they read it.
   * The tick is the screen's to keep, in memory; nothing here is saved.
   */
  let {
    heading,
    body,
    label,
    accepted,
    accept,
    warning = "",
    focus = false,
  }: {
    heading: string;
    body: string;
    label: string;
    accepted: boolean;
    accept: (value: boolean) => void;
    /** One more line, for code whose characters the reader may not see as they run. */
    warning?: string;
    /** The tick takes the focus when the note appears, as when it appears because Run was pressed. */
    focus?: boolean;
  } = $props();

  const focusOnMount = (node: HTMLInputElement) => {
    if (focus) node.focus();
  };
</script>

<div class="mb-3 rounded-xl border-2 border-bad px-4 py-2 [&_p]:my-1" role="note">
  <p>
    <strong>{heading}</strong> {body}
  </p>
  {#if warning}<p class="text-bad" data-warning>{warning}</p>{/if}
  <label>
    <input type="checkbox" checked={accepted} onchange={(event) => accept(event.currentTarget.checked)} use:focusOnMount />
    {label}
  </label>
</div>
