<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Circle from "@lucide/svelte/icons/circle";
  import Plus from "@lucide/svelte/icons/plus";
  import Upload from "@lucide/svelte/icons/upload";
  import { untrack } from "svelte";
  import { failure, type ChallengeSummary } from "../api";
  import ChallengePicker, { type Attempt } from "./ChallengePicker.svelte";
  import { useApi } from "../context";
  import { drafts } from "../drafts.svelte";
  import { t } from "../i18n.svelte";
  import { difficultyText, grouped } from "../judging";
  import { outside } from "../outside.svelte";
  import TagList from "../ui/TagList.svelte";

  const api = useApi();

  let { open, added, importNew }: { open: (id: number) => void; added: () => void; importNew: () => void } = $props();

  let list = $state<ChallengeSummary[] | null>(null);
  let error = $state("");
  /** A failed read of the list, apart from `error` so a later read that works clears only this. */
  let loadError = $state("");
  let notice = $state("");
  let picking = $state(false);

  let groups = $derived(grouped(list ?? [], drafts.filter));
  let solved = $derived((list ?? []).filter((c) => c.solved).length);

  const load = () =>
    api.challenges().then(
      (v) => {
        list = v;
        loadError = "";
      },
      (e) => (loadError = failure(e).message),
    );
  // Read on arrival, and again each time an AI agent writes while the list is on screen.
  $effect(() => {
    void outside.count;
    void untrack(load);
  });

  function pick() {
    error = "";
    notice = "";
    picking = true;
  }

  // The app's own writes do not refresh the screens, so both lists are read again after every attempt, failed ones
  // included: part of it may be saved.
  function attempted(attempt: Attempt, shown: boolean) {
    if ("count" in attempt)
      notice = attempt.count ? t("challenges.added", { count: attempt.count }) : t("challenges.addedNone");
    else if (!shown) error = attempt.error;
    added();
    void load();
  }
  const LEVEL: Record<string, string> = { easy: "text-good", medium: "text-accent", hard: "text-bad" };
</script>

<div class="challenge-list">
  <header class="flex flex-wrap items-center justify-between gap-4">
    <h2>{t("workspace.challenges")}</h2>
    <div class="flex flex-wrap gap-2">
      <button class="btn" onclick={importNew}>
        <Upload size={16} aria-hidden="true" />
        {t("challenges.importNew")}
      </button>
      <button class="btn" onclick={pick}><Plus size={16} /> {t("challenges.addExamples")}</button>
    </div>
  </header>
  <p class="text-muted">{t("challenges.intro")}</p>
  <p class="text-muted">{t("challenges.fromAgents")}</p>
  {#if error || loadError}<p class="text-bad" role="alert">{error || loadError}</p>{/if}
  {#if notice}<p class="text-good" role="status">{notice}</p>{/if}
  {#if list?.length}
    <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
      <span>{t("challenges.solvedCount", { solved, total: list.length })}</span>
      <label>
        {t("challenges.difficulty")}
        <select class="select-field ml-1.5" bind:value={drafts.filter.difficulty}>
          <option value="all">{difficultyText("all")}</option>
          <option value="easy">{difficultyText("easy")}</option>
          <option value="medium">{difficultyText("medium")}</option>
          <option value="hard">{difficultyText("hard")}</option>
        </select>
      </label>
      <label><input type="checkbox" bind:checked={drafts.filter.unsolved} /> {t("challenges.unsolvedOnly")}</label>
    </div>
    {#each groups as [topic, entries] (topic)}
      <h3 class="mb-2 mt-5 text-[.95rem]">{topic}</h3>
      <ul class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(min(17rem,100%),1fr))] gap-2.5 p-0">
        {#each entries as c (c.id)}
          <li class="flex">
            <button
              class="grid w-full cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] content-start items-center gap-x-2 gap-y-0.5 rounded-lg border border-line bg-panel px-3 py-2.5 text-left text-ink transition-colors hover:border-accent"
              onclick={() => open(c.id)}
            >
              <span class={["inline-flex", c.solved ? "text-good" : "text-muted"]}>
                {#if c.solved}<Check size={16} aria-label={t("challenges.solved")} />{:else}<Circle
                    size={16}
                    aria-label={t("challenges.notSolved")}
                  />{/if}
              </span>
              <span class="font-semibold [overflow-wrap:anywhere]">{c.title}</span>
              <span class={["rounded-full border border-current px-2 text-xs", LEVEL[c.difficulty]]}>
                {difficultyText(c.difficulty)}
              </span>
              <small class="col-start-2 -col-end-1 flex flex-wrap items-center gap-1 text-muted">
                <TagList tags={c.tags} />{#if !c.shipped}<span>{t("challenges.imported")}</span>{/if}
              </small>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="text-muted">{t("challenges.noMatch")}</p>
    {/each}
  {:else if list}
    <p>{t("challenges.none")}</p>
  {/if}
  {#if picking}<ChallengePicker {attempted} close={() => (picking = false)} />{/if}
</div>
