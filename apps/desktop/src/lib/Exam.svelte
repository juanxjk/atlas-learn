<script lang="ts">
  import { failure, type Exam, type ExamResult, type Topic } from "./api";
  import { useApi } from "./context";
  import Markdown from "./Markdown.svelte";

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

  async function begin() {
    try {
      exam = await api.startExam(picked, Math.max(1, Math.floor(count || 1)));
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
    <p>{result.correct} of {result.total} correct</p>
    <div class="actions"><button class="btn" onclick={() => { exam = null; result = null; }}>New exam</button></div>
  </article>
  {#each result.review as q, i}
    <article class="panel">
      <small class={q.correct ? "text-good" : "text-bad"}>
        {i + 1}. {q.correct ? "Correct" : q.chosen === null ? "Not answered" : "Wrong"}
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
    <p class="text-muted">Only {exam.questions.length} questions are available.</p>
  {/if}
  {#each exam.questions as q, i}
    <article class="panel">
      <small>Question {i + 1}</small>
      <Markdown source={q.prompt} />
      {#each q.options as option (option.index)}
        <button class="option" class:picked={answers[i] === option.index} onclick={() => (answers[i] = option.index)}>
          <Markdown source={option.text} />
        </button>
      {/each}
    </article>
  {/each}
  <div class="actions">
    {#if unanswered}<span class="text-muted">{unanswered} unanswered</span>{/if}
    <button class="btn-primary" onclick={submit} disabled={busy}>Submit exam</button>
  </div>
{:else}
  <article class="panel">
    <h3>New exam</h3>
    {#each flatten(topics) as { topic, depth } (topic.id)}
      <label style:padding-left="{depth}rem">
        <input type="checkbox" value={topic.id} bind:group={picked} />
        {topic.name} <span class="text-muted">({topic.questions})</span>
      </label>
    {/each}
    <label>Number of questions <input class="w-20 rounded-md border border-line bg-bg px-2 py-1 text-ink" type="number" min="1" bind:value={count} /></label>
    <div class="actions"><button class="btn-primary" onclick={begin} disabled={!picked.length}>Start</button></div>
  </article>
{/if}
