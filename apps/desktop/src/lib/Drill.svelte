<script lang="ts">
  import { onMount } from "svelte";
  import { failure, type Feedback, type Prompt } from "./api";
  import { useApi } from "./context";
  import Markdown from "./Markdown.svelte";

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

  // Once per session: an $effect would reload, and skip items, each time the topic counts refresh.
  onMount(() => {
    api.drill(topic).then(
      (v) => { queue = v; shownAt = Date.now(); },
      (e) => (error = failure(e).message),
    );
  });

  async function once(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await action();
      error = "";
    } catch (e) {
      error = failure(e).message;
    }
    busy = false;
  }

  function next() {
    position += 1;
    revealed = false;
    chosen = null;
    feedback = null;
    shownAt = Date.now();
    done();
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
</script>

{#if error}<p class="bad">{error}</p>{/if}
{#if current}
  <p class="muted">{position + 1} of {queue!.length}</p>
  <article class="panel">
    {#if current.kind === "card"}
      <Markdown source={current.front} />
      {#if revealed}
        <hr />
        <Markdown source={current.back} />
        <div class="actions">
          <button onclick={() => rate(false)} disabled={busy}>Again</button>
          <button class="primary" onclick={() => rate(true)} disabled={busy}>Good</button>
        </div>
      {:else}
        <div class="actions"><button class="primary" onclick={() => (revealed = true)}>Show answer</button></div>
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
        <p class={feedback.correct ? "good" : "bad"}>{feedback.correct ? "Correct" : "Not quite"}</p>
        {#if feedback.explanation}<Markdown source={feedback.explanation} />{/if}
        <div class="actions"><button class="primary" onclick={next}>Next</button></div>
      {:else}
        <div class="actions">
          <button onclick={() => answer(true)} disabled={chosen === null || busy}>I guessed</button>
          <button class="primary" onclick={() => answer(false)} disabled={chosen === null || busy}>Answer</button>
        </div>
      {/if}
    {/if}
  </article>
{:else if queue}
  <p>{queue.length ? "Session finished." : "Nothing to drill right now."}</p>
{/if}
