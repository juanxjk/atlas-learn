<script module lang="ts">
  export type Attempt = { count: number } | { error: string };
</script>

<script lang="ts">
  import { onMount, tick as rendered } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { failure, type ExampleChallenge } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import { difficultyText } from "../judging";
  import Tag from "../ui/Tag.svelte";

  // The challenges that ship with the app, to choose which to add. Only their keys are sent back: the core adds its
  // own copy of each.
  let {
    attempted,
    close,
  }: {
    /** Called after every try to add. `shown` is false when the dialog was closed before the answer came. */
    attempted: (attempt: Attempt, shown: boolean) => void;
    close: () => void;
  } = $props();
  const api = useApi();

  let rows = $state<ExampleChallenge[] | null>(null);
  let loadError = $state("");
  let error = $state("");
  let busy = $state(false);
  let closed = false;
  const ticked = new SvelteSet<string>();
  let dialog: HTMLDialogElement;
  let submit = $state<HTMLButtonElement>();

  onMount(() => {
    dialog.showModal();
    api.exampleChallenges().then(
      (v) => (rows = v),
      (e) => (loadError = failure(e).message),
    );
  });

  const open = $derived((rows ?? []).filter((r) => !r.added));
  const chosen = $derived(open.filter((r) => ticked.has(r.key)));
  const groups = $derived.by(() => {
    const byTopic = new Map<string, ExampleChallenge[]>();
    for (const row of rows ?? []) byTopic.set(row.topic, [...(byTopic.get(row.topic) ?? []), row]);
    return [...byTopic];
  });

  const all = (list: ExampleChallenge[]) => list.length > 0 && list.every((r) => ticked.has(r.key));
  const some = (list: ExampleChallenge[]) => !all(list) && list.some((r) => ticked.has(r.key));

  function tick(list: ExampleChallenge[], on: boolean) {
    for (const row of list) {
      if (on) ticked.add(row.key);
      else ticked.delete(row.key);
    }
  }

  async function add(event: Event) {
    event.preventDefault();
    if (busy || chosen.length === 0) return;
    busy = true;
    error = "";
    try {
      const count = await api.addExampleChallenges(chosen.map((r) => r.key));
      attempted({ count }, !closed);
      if (!closed) dialog.close();
    } catch (e) {
      error = failure(e).message;
      attempted({ error }, !closed);
      // Part of it may be saved: show what is in the library now, and keep the ticks that can still be added.
      try {
        rows = await api.exampleChallenges();
        for (const row of rows) if (row.added) ticked.delete(row.key);
      } catch {
        // The list on screen stays, with the error of the attempt.
      }
      busy = false;
      // The disabled button lost the focus while adding.
      await rendered();
      submit?.focus();
    }
  }

  const LEVEL: Record<string, string> = { easy: "text-good", medium: "text-accent", hard: "text-bad" };
</script>

<dialog
  class="w-[min(40rem,92vw)] rounded-xl border border-line bg-panel px-6 py-5 text-ink backdrop:bg-black/45"
  bind:this={dialog}
  onclose={() => {
    closed = true;
    close();
  }}
  oncancel={(e) => busy && e.preventDefault()}
  aria-labelledby="challenge-picker-title"
>
  <form onsubmit={add}>
    <h3 class="mt-0" id="challenge-picker-title">{t("challenges.addExamples")}</h3>
    <p class="m-0 text-[.85rem] text-muted">{t("challenges.pickHelp")}</p>
    {#if loadError}
      <p class="text-bad" role="alert">{loadError}</p>
    {:else if !rows}
      <p class="text-muted" role="status">{t("challenges.pickLoading")}</p>
    {:else}
      {#if open.length}
        <label class="mb-0 mt-3 flex items-center gap-2">
          <input
            type="checkbox"
            class="check"
            disabled={busy}
            checked={all(open)}
            indeterminate={some(open)}
            onchange={(e) => tick(open, e.currentTarget.checked)}
            onkeydown={(e) => e.key === "Enter" && e.preventDefault()}
          />
          {t("challenges.pickSelectAll", { count: open.length })}
        </label>
      {:else}
        <p>{t("challenges.pickHaveAll")}</p>
      {/if}
      <!-- Focusable so the arrow keys scroll it, also when every row is disabled. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="mt-2 max-h-[55vh] overflow-auto pr-1"
        role="region"
        aria-label={t("challenges.pickList")}
        tabindex="0"
      >
        {#each groups as [topic, entries] (topic)}
          {@const left = entries.filter((r) => !r.added)}
          <div class="mt-2 flex items-center justify-between gap-3 border-b border-line pb-1">
            <h4 class="m-0 text-[.9rem] [overflow-wrap:anywhere]">{topic}</h4>
            {#if left.length}
              <label class="m-0 flex flex-none items-center gap-1.5 text-[.85rem] text-muted">
                <input
                  type="checkbox"
                  class="check"
                  aria-label={t("challenges.pickGroupLabel", { topic })}
                  disabled={busy}
                  checked={all(left)}
                  indeterminate={some(left)}
                  onchange={(e) => tick(left, e.currentTarget.checked)}
                  onkeydown={(e) => e.key === "Enter" && e.preventDefault()}
                />
                {t("challenges.pickGroup")}
              </label>
            {/if}
          </div>
          <ul class="m-0 list-none p-0">
            {#each entries as row (row.key)}
              <li>
                <label
                  class={[
                    "m-0 flex flex-wrap items-center gap-x-2 gap-y-0.5 rounded-md px-1 py-1.5",
                    !row.added && !busy && "cursor-pointer hover:bg-accent/10",
                  ]}
                >
                  <!-- Enter would add at once, and items cannot be deleted: only the button submits. -->
                  <input
                    type="checkbox"
                    class="check"
                    disabled={row.added || busy}
                    checked={ticked.has(row.key)}
                    onchange={(e) => tick([row], e.currentTarget.checked)}
                    onkeydown={(e) => e.key === "Enter" && e.preventDefault()}
                  />
                  <span class={["min-w-0 flex-[1_1_9rem] [overflow-wrap:anywhere]", row.added && "text-muted"]}>
                    {row.title}
                  </span>
                  <span class={["text-xs", LEVEL[row.difficulty]]}>{difficultyText(row.difficulty)}</span>
                  {#each row.tags as tag}<Tag label={tag} />{/each}
                  {#if row.added}<small class="text-muted">{t("challenges.pickAdded")}</small>{/if}
                </label>
              </li>
            {/each}
          </ul>
        {/each}
      </div>
    {/if}
    {#if error}<p class="text-bad" role="alert">{error}</p>{/if}
    <div class="actions mt-3">
      <button class="btn" type="button" disabled={busy} onclick={() => dialog.close()}>
        {loadError ? t("challenges.pickClose") : t("common.cancel")}
      </button>
      {#if !loadError}
        <button class="btn-primary" bind:this={submit} disabled={busy || chosen.length === 0}>
          {t("challenges.pickAdd", { count: chosen.length })}
        </button>
      {/if}
    </div>
  </form>
</dialog>
