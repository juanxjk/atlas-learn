<script lang="ts">
  import { failure, type Exam, type ExamResult, type Pool, type Topic } from "../api";
  import { useApi } from "../context";
  import { t } from "../i18n.svelte";
  import Markdown from "../markdown/Markdown.svelte";
  import { unsaved } from "../unsaved.svelte";

  const api = useApi();

  let { topics, start, done }: { topics: Topic[]; start: number; done: () => void } = $props();

  const flatten = (list: Topic[], depth = 0): { topic: Topic; depth: number }[] =>
    list.flatMap((topic) => [{ topic, depth }, ...flatten(topic.children, depth + 1)]);

  // svelte-ignore state_referenced_locally
  let picked = $state<number[]>([start]);
  let count = $state(10);
  let exam = $state<Exam | null>(null);
  let answers = $state<(number | null)[]>([]);
  let result = $state<ExamResult | null>(null);
  let busy = $state(false);
  let error = $state("");
  let unanswered = $derived(answers.filter((a) => a === null).length);
  /** The questions the chosen topics offer, and the learned ones left out unless included. */
  let pool = $state<Pool | null>(null);
  let includeLearned = $state(false);
  let drawable = $derived(pool ? pool.available + (includeLearned ? pool.learned_excluded : 0) : 0);

  // Started and not submitted: leaving asks first.
  $effect(() => {
    void unsaved.discards;
    unsaved.exam = exam !== null && result === null;
  });
  $effect(() => () => {
    unsaved.exam = false;
    unsaved.pending = null;
  });

  /** Counts requests, so an older answer never replaces a newer one. */
  let asked = 0;

  $effect(() => {
    const chosen = $state.snapshot(picked);
    const mine = ++asked;
    if (!chosen.length) {
      pool = null;
      return;
    }
    api.examPool(chosen).then(
      (p) => {
        if (mine !== asked) return;
        pool = p;
        error = "";
      },
      (e) => {
        if (mine === asked) error = failure(e).message;
      },
    );
  });

  async function begin() {
    try {
      exam = await api.startExam(picked, Math.max(1, Math.floor(count || 1)), includeLearned);
      answers = exam.questions.map(() => null);
      error = "";
    } catch (e) {
      error = failure(e).message;
    }
  }

  async function submit() {
    busy = true;
    try {
      result = await api.submitExam(exam!.id, $state.snapshot(answers));
      error = "";
      // Nothing is left to lose, so a question about leaving has no point.
      unsaved.pending = null;
      done();
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }
</script>

{#if error}<p class="text-bad">{error}</p>{/if}

{#if result}
  <article class="panel">
    <h3>{result.percent}%</h3>
    <p>{t("exam.score", { correct: result.correct, total: result.total })}</p>
    <div class="actions">
      <button
        class="btn"
        onclick={() => {
          exam = null;
          result = null;
        }}
      >
        {t("exam.new")}
      </button>
    </div>
  </article>
  {#each result.review as q, i}
    <article class="panel">
      <small class={q.correct ? "text-good" : "text-bad"}>
        {i + 1}. {q.correct ? t("exam.correct") : q.chosen === null ? t("exam.notAnswered") : t("exam.wrong")}
      </small>
      <Markdown source={q.prompt} />
      {#each q.options as option, j}
        <div class="option" class:right={option.correct} class:wrong={j === q.chosen && !option.correct}>
          <Markdown source={option.text} />
          {#if option.explanation && (j === q.chosen || option.correct)}
            <div class="text-muted"><Markdown source={option.explanation} /></div>
          {/if}
        </div>
      {/each}
    </article>
  {/each}
{:else if exam}
  {#if exam.questions.length < exam.requested}
    <p class="text-muted">{t("exam.few", { count: exam.questions.length })}</p>
  {/if}
  {#each exam.questions as q, i}
    <article class="panel">
      <small>{t("exam.question", { n: i + 1 })}</small>
      <Markdown source={q.prompt} />
      {#each q.options as option (option.index)}
        <button class="option" class:picked={answers[i] === option.index} onclick={() => (answers[i] = option.index)}>
          <Markdown source={option.text} />
        </button>
      {/each}
    </article>
  {/each}
  <div class="actions">
    {#if unanswered}<span class="text-muted">{t("exam.unanswered", { count: unanswered })}</span>{/if}
    <button class="btn-primary" onclick={submit} disabled={busy}>{t("exam.submit")}</button>
  </div>
{:else}
  <article class="panel">
    <h3>{t("exam.new")}</h3>
    {#each flatten(topics) as { topic, depth } (topic.id)}
      <label style:padding-left="{depth}rem">
        <input type="checkbox" value={topic.id} bind:group={picked} />
        {topic.name} <span class="text-muted">({topic.questions})</span>
      </label>
    {/each}
    <label>
      {t("exam.count")}
      <input
        class="w-20 rounded-md border border-line bg-bg px-2 py-1 text-ink"
        type="number"
        min="1"
        bind:value={count}
      />
    </label>
    {#if pool}
      <p>
        {includeLearned
          ? t("review.poolIncluded", { count: drawable })
          : t("review.pool", { count: pool.available, learned: pool.learned_excluded })}
      </p>
      {#if !pool.available && pool.learned_excluded && !includeLearned}<p class="text-muted">
          {t("review.allLearned")}
        </p>{/if}
      <label><input type="checkbox" bind:checked={includeLearned} /> {t("review.include")}</label>
    {/if}
    <div class="actions">
      <button class="btn-primary" onclick={begin} disabled={!picked.length || (pool !== null && !drawable)}>
        {t("exam.start")}
      </button>
    </div>
  </article>
{/if}
