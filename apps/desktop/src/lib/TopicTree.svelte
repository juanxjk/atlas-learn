<script lang="ts">
  import type { Topic } from "./api";
  import Tree from "./TopicTree.svelte";

  let { topics, selected, select }: { topics: Topic[]; selected: number | null; select: (id: number) => void } =
    $props();
</script>

<ul class="tree">
  {#each topics as topic (topic.id)}
    <li>
      <button class:active={topic.id === selected} onclick={() => select(topic.id)}>
        <span>{topic.name}</span>
        {#if topic.due}<small title="ready to drill">{topic.due}</small>{/if}
      </button>
      {#if topic.children.length}<Tree topics={topic.children} {selected} {select} />{/if}
    </li>
  {/each}
</ul>
