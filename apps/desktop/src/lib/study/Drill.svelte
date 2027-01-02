<script lang="ts">
  import { onMount } from "svelte";
  import { failure, type Feedback, type Pool, type Prompt } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import LearnedButton from "../ui/LearnedButton.svelte";
  import Markdown from "../markdown/Markdown.svelte";
  import { drillKey, surroundings } from "../shortcuts";

  const api = useApi();

  let { topic, done }: { topic: number; done: () => void } = $props();

  let queue = $state<Prompt[] | null>(null);
  let position = $state(0);
  let revealed = $state(false);
  let chosen = $state<number | null>(null);
  let feedback = $state<Feedback | null>(null);
  let busy = $state(false);
  let error = $state("");
  let shownAt = Date.now();
  let current = $derived(queue?.[position]);
  /** Items marked or unmarked during this session. A marked item stays in the session. */
  let changed = $state<Record<number, boolean>>({});
  const isLearned = (p: Prompt) => changed[p.id] ?? p.learned;

  async function toggleLearned(p: Prompt) {
    await once(async () => {
      const next = !isLearned(p);
      await api.setLearned([p.id], next);
      changed[p.id] = next;
      done();
    });
  }

  /** What a session would serve. With learned items to leave out, the user chooses first. */
  let pool = $state<Pool | null>(null);
  let includeLearned = $state(false);
  let started = $state(false);

  function begin() {
    started = true;
    api.drill(topic, includeLearned).then(
      (v) => {
        queue = v;
        shownAt = Date.now();
      },
      (e) => (error = failure(e).message),
    );
  }

  // Once per session: an $effect would reload, and skip items, each time the topic counts refresh.
  onMount(() => {
    api.drillPool(topic).then(
      (p) => {
        pool = p;
        if (!p.learned_excluded) begin();
      },
      (e) => (error = failure(e).message),
    );
  });

  async function once(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    const acted = current?.id;
    try {
      await action();
      error = "";
    } catch (e) {
      // Deleted while the session was open: it leaves the session, which could not end otherwise.
      if ((e as { code?: unknown }).code === "in_trash" && current?.id === acted) drop();
      error = failure(e).message;
    }
    busy = false;
  }

  function drop() {
    queue?.splice(position, 1);
    revealed = false;
    chosen = null;
    feedback = null;
    shownAt = Date.now();
  }

  function next() {
    position += 1;
    revealed = false;
    chosen = null;
    feedback = null;
    shownAt = Date.now();
    done();
  }

  /** Another item is left, so this one can go to the end of the session. */
  let canSkip = $derived(!!queue && position < queue.length - 1);

  /** Records nothing: the item keeps its schedule and comes back later in this session. */
  function skip() {
    if (!queue || !canSkip || busy || feedback) return;
    const [item] = queue.splice(position, 1);
    queue.push(item);
    revealed = false;
    chosen = null;
    shownAt = Date.now();
    // A clicked button keeps focus in some webviews, and Space or Enter would then press it again.
    if (document.activeElement instanceof HTMLButtonElement) document.activeElement.blur();
  }

  const rate = (remembered: boolean) =>
    once(async () => {
      await api.answerCard(current!.id, remembered, Date.now() - shownAt);
      next();
    });

  const answer = (guessed: boolean) =>
    once(async () => {
      feedback = await api.answerChoice(current!.id, chosen!, guessed, Date.now() - shownAt);
    });

  // The keys do what the buttons do; shortcuts.ts decides when.
  function onkey(event: KeyboardEvent) {
    if (!current) return;
    const options = current.kind === "multiple_choice" ? current.options : [];
    const action = drillKey(
      event,
      {
        kind: current.kind,
        busy,
        revealed,
        options: options.length,
        picked: chosen !== null,
        answered: !!feedback,
        canSkip,
      },
      surroundings(event.target),
    );
    if (!action) return;
    event.preventDefault();
    if (action.do === "reveal") revealed = true;
    else if (action.do === "again") void rate(false);
    else if (action.do === "good") void rate(true);
    else if (action.do === "pick") chosen = options[action.position].index;
    else if (action.do === "answer") void answer(false);
    else if (action.do === "guess") void answer(true);
    else if (action.do === "skip") skip();
    else next();
  }
</script>

<!-- Capture, so an open menu is still on the page when its own listener has not closed it yet. -->
<svelte:window onkeydowncapture={onkey} />

{#if error}<p class="text-bad">{error}</p>{/if}
{#if !started && pool}
  <article class="panel">
    <p>
      {includeLearned
        ? t("review.poolIncluded", { count: pool.available + pool.learned_excluded })
        : t("review.pool", { count: pool.available, learned: pool.learned_excluded })}
    </p>
    {#if !pool.available && !includeLearned}<p class="text-muted">{t("review.allLearned")}</p>{/if}
    <label><input type="checkbox" bind:checked={includeLearned} /> {t("review.include")}</label>
    <div class="actions">
      <button class="btn-primary" onclick={begin} disabled={!pool.available && !includeLearned}>
        {t("drill.start")}
      </button>
    </div>
  </article>
{:else if current}
  <p class="text-muted">{t("drill.progress", { position: position + 1, total: queue!.length })}</p>
  <article class="panel relative pr-12">
    <LearnedButton learned={isLearned(current)} toggle={() => toggleLearned(current)} />
    {#if current.kind === "card"}
      <Markdown source={current.front} />
      {#if revealed}
        <hr />
        <Markdown source={current.back} />
        <div class="actions">
          {#if canSkip}<button class="btn" onclick={skip} disabled={busy} aria-keyshortcuts="S">
              {t("drill.skip")}
            </button>{/if}
          <button class="btn" onclick={() => rate(false)} disabled={busy} aria-keyshortcuts="1">
            {t("drill.again")}
          </button>
          <button class="btn-primary" onclick={() => rate(true)} disabled={busy} aria-keyshortcuts="2">
            {t("drill.good")}
          </button>
        </div>
      {:else}
        <div class="actions">
          {#if canSkip}<button class="btn" onclick={skip} disabled={busy} aria-keyshortcuts="S">
              {t("drill.skip")}
            </button>{/if}
          <button class="btn-primary" onclick={() => (revealed = true)} aria-keyshortcuts="Space Enter">
            {t("drill.show")}
          </button>
        </div>
      {/if}
    {:else}
      <Markdown source={current.prompt} />
      {#each current.options as option (option.index)}
        <button
          class="option"
          class:picked={chosen === option.index}
          class:right={feedback && option.index === feedback.correct_index}
          class:wrong={feedback && !feedback.correct && option.index === chosen}
          disabled={!!feedback}
          onclick={() => (chosen = option.index)}
        >
          <Markdown source={option.text} />
        </button>
      {/each}
      {#if feedback}
        <p class={feedback.correct ? "text-good" : "text-bad"}>
          {feedback.correct ? t("drill.correct") : t("drill.notQuite")}
        </p>
        {#if feedback.explanation}<Markdown source={feedback.explanation} />{/if}
        <div class="actions">
          <button class="btn-primary" onclick={next} aria-keyshortcuts="Enter">{t("drill.next")}</button>
        </div>
      {:else}
        <div class="actions">
          {#if canSkip}<button class="btn" onclick={skip} disabled={busy} aria-keyshortcuts="S">
              {t("drill.skip")}
            </button>{/if}
          <button class="btn" onclick={() => answer(true)} disabled={chosen === null || busy} aria-keyshortcuts="G">
            {t("drill.guessed")}
          </button>
          <button
            class="btn-primary"
            onclick={() => answer(false)}
            disabled={chosen === null || busy}
            aria-keyshortcuts="Enter"
          >
            {t("drill.answer")}
          </button>
        </div>
      {/if}
    {/if}
  </article>
  <p class="text-muted text-[.8rem]">
    {#if current.kind === "card"}
      {revealed ? t("drill.keys.rate") : t("drill.keys.reveal")}
    {:else if feedback}
      {t("drill.keys.next")}
    {:else}
      {t("drill.keys.choice", { count: current.options.length })}
    {/if}
    {#if canSkip && !feedback}{t("drill.keys.skip")}{/if}
  </p>
{:else if queue}
  <p>{queue.length ? t("drill.finished") : t("drill.nothing")}</p>
{/if}
