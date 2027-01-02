<script lang="ts">
  import Code from "@lucide/svelte/icons/code";
  import Terminal from "@lucide/svelte/icons/terminal";
  import WholeWord from "@lucide/svelte/icons/whole-word";
  import type { Component } from "svelte";
  import { t } from "../i18n.svelte";

  /** Each tool opens its own screen; the page only chooses. */
  let { challenges, scratchpad, words }: { challenges: () => void; scratchpad: () => void; words: () => void } =
    $props();

  type Tool = { id: string; name: string; about: string; icon: Component<{ size?: number }>; open: () => void };
  let groups = $derived<{ id: string; title: string; tools: Tool[] }[]>([
    {
      id: "programming",
      title: t("tools.programming"),
      tools: [
        {
          id: "challenges",
          name: t("workspace.challenges"),
          about: t("tools.challengesAbout"),
          icon: Code,
          open: challenges,
        },
        {
          id: "scratchpad",
          name: t("workspace.scratchpad"),
          about: t("tools.scratchpadAbout"),
          icon: Terminal,
          open: scratchpad,
        },
      ],
    },
    {
      id: "languages",
      title: t("tools.languages"),
      tools: [{ id: "words", name: t("workspace.words"), about: t("tools.wordsAbout"), icon: WholeWord, open: words }],
    },
  ]);
</script>

<div class="study-tools">
  <header>
    <h2>{t("workspace.tools")}</h2>
  </header>
  <p class="text-muted">{t("tools.intro")}</p>
  {#each groups as group (group.id)}
    <section aria-labelledby="tools-{group.id}">
      <h3 id="tools-{group.id}" class="mb-2 mt-5 text-[.95rem]">{group.title}</h3>
      <ul class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(min(17rem,100%),1fr))] gap-2.5 p-0">
        {#each group.tools as tool (tool.id)}
          <li class="flex">
            <button
              class="btn h-full w-full flex-col items-start gap-1 p-3 text-left"
              data-tool={tool.id}
              onclick={tool.open}
            >
              <span class="flex items-center gap-2 font-medium"><tool.icon size={16} /> {tool.name}</span>
              <span class="text-[.85rem] font-normal text-muted">{tool.about}</span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>
