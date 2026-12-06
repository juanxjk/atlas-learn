<script lang="ts">
  import { api, failure, type Item } from "./api";
  import Markdown from "./Markdown.svelte";

  let { topic }: { topic: number } = $props();
  let items = $state<Item[] | null>(null);
  let error = $state("");

  $effect(() => {
    api.items(topic).then((v) => (items = v), (e) => (error = failure(e).message));
  });
</script>

{#if error}<p class="bad">{error}</p>{/if}
{#each items ?? [] as { id, content } (id)}
  <article class="panel">
    {#if content.type === "note"}
      <small>Note</small>
      <h3>{content.title}</h3>
      <Markdown source={content.body} />
    {:else if content.type === "card"}
      <small>Card</small>
      <Markdown source={content.front} />
      <details><summary>Answer</summary><Markdown source={content.back} /></details>
    {:else}
      <small>Question</small>
      <Markdown source={content.prompt} />
      <details>
        <summary>Options and answer</summary>
        {#each content.options as option}
          <div class="option" class:right={option.correct}>
            <Markdown source={option.text} />
            {#if option.explanation}<div class="why"><Markdown source={option.explanation} /></div>{/if}
          </div>
        {/each}
      </details>
    {/if}
  </article>
{/each}
{#if items && !items.length}<p>This topic has no content yet.</p>{/if}
