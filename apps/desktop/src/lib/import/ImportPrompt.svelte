<script lang="ts">
  import { appApi, failure } from "../api";
  import { t } from "../i18n.svelte";
  import type { Key } from "../i18n/en";
  import { LOCALES } from "../locale";
  import { rememberChoices, storedChoices } from "./promptChoices";
  import { DIFFICULTIES, guessKind, LANGUAGES, SCOPES, STARTERS, toOptions, type PromptForm } from "./promptOptions";
  import { paths } from "../topics/tree";
  import type { Topic } from "../api";
  import { newTopic } from "../topics/newTopic";
  import TopicPicker from "../topics/TopicPicker.svelte";

  /** The topic the screen was opened from, if any, and the topic tree as it is now. */
  let {
    topic = null,
    topics: tree = [],
    chosen = $bindable(null),
    scope = null,
  }: {
    topic?: number | null;
    topics?: Topic[];
    chosen?: string[] | null;
    scope?: PromptForm["scope"] | null;
  } = $props();

  const remembered = storedChoices();
  // svelte-ignore state_referenced_locally
  let form = $state<PromptForm>({ ...remembered, scope: scope ?? remembered.scope });
  /** A category the screen was opened with is not the user's choice, so it is not remembered. */
  let scopeChosen = false;
  /** The id of the chosen topic, or "" for none. */
  // svelte-ignore state_referenced_locally
  let topicId = $state(topic === null ? "" : String(topic));
  let topics = $derived(paths(tree));
  /** For a new topic: its name, and the id of the topic it goes in, or "" for the top level. */
  let newName = $state("");
  let parentId = $state("");
  const namesOf = (id: string) => topics.find((one) => String(one.id) === id)?.names;
  let made = $derived(topicId === "new" ? newTopic(topics, namesOf(parentId) ?? [], newName) : null);
  let names = $derived(topicId === "new" ? (Array.isArray(made) ? made : null) : (namesOf(topicId) ?? null));
  // For the check to say when the reply goes elsewhere.
  $effect(() => {
    chosen = names;
  });
  let preview = $state("");
  let problem = $state<string | null>(null);
  /** The option the core refused, to show the message beside it. */
  let refused = $state<string | null>(null);
  let moreOpen = $state(false);
  let promptOpen = $state(false);
  let pending = $state(true);
  let copied = $state(false);
  /** A copy the system refused. The preview stays on screen so it can be selected by hand. */
  let copyError = $state(false);
  /** Once the user picks the kind of material, it is no longer guessed. */
  let kindChosen = $state(false);

  $effect(() => {
    if (!kindChosen) form.kind = guessKind(form.material);
  });

  $effect(() => {
    const now = $state.snapshot(form);
    rememberChoices(scope === null || scopeChosen ? now : { ...now, scope: remembered.scope });
  });

  /** Waits for a pause in typing, and keeps only the answer to the newest question. */
  let latest = 0;
  $effect(() => {
    // Nothing to ask for until there is some material.
    if (!form.material.trim()) {
      latest++;
      preview = "";
      problem = null;
      refused = null;
      pending = false;
      copied = false;
      copyError = false;
      return;
    }
    const options = toOptions({ ...form, topic: names });
    const ask = ++latest;
    pending = true;
    copied = false;
    copyError = false;
    const timer = setTimeout(async () => {
      try {
        const text = await appApi.importPrompt(options);
        if (ask !== latest) return;
        preview = text;
        problem = null;
        refused = null;
      } catch (e) {
        if (ask !== latest) return;
        preview = "";
        problem = describe(e);
        refused = fieldOf(e);
        if (refused && MORE.includes(refused)) moreOpen = true;
      }
      pending = false;
      copied = false;
    }, 150);
    return () => clearTimeout(timer);
  });

  const fieldOf = (e: unknown): string | null => {
    const raw = e as { code?: unknown; params?: { field?: unknown } };
    return raw?.code === "prompt_option" && typeof raw.params?.field === "string" ? raw.params.field : null;
  };

  /** The message of a refused option names the control in the interface language, not the core's English field. */
  function describe(e: unknown): string {
    const field = fieldOf(e);
    return field && FIELDS[field] ? t("error.prompt_option", { field: t(FIELDS[field]) }) : failure(e).message;
  }
  /** The options that sit under More options. */
  const MORE = ["language", "quantity", "starters"];
  const FIELDS: Record<string, Key> = {
    language: "import.language",
    topic: "import.topic",
    quantity: "import.quantity",
    starters: "import.starters",
    material: "import.material",
  };

  async function copy() {
    try {
      await navigator.clipboard.writeText(preview);
      copied = true;
      copyError = false;
    } catch {
      copyError = true;
      promptOpen = true;
    }
  }

  const languageName = (language: PromptForm["language"]) =>
    language === "same" || language === "other"
      ? t(`import.language.${language}` as Key)
      : (LOCALES.find((one) => one.id === language)?.name ?? language);
  const starterName = (starters: PromptForm["starters"]) =>
    starters === "both" ? t("import.starters.both") : starters === "lua" ? "Lua" : "JavaScript";

  /** What More options holds now, so it can stay closed. */
  let summary = $derived(
    [
      t(`import.kind.${form.kind}`),
      form.language === "other" && form.other.trim() ? form.other.trim() : languageName(form.language),
      form.quantity ? t("import.upTo", { count: form.quantity }) : null,
      form.difficulty ? t(`difficulty.${form.difficulty}`) : null,
      form.scope === "challenges" ? `${t("import.starters")}: ${starterName(form.starters)}` : null,
    ]
      .filter(Boolean)
      .join(" · "),
  );
</script>

{#snippet chips(
  name: string,
  options: readonly { value: string; label: string }[],
  value: string,
  choose: (value: string) => void,
)}
  <div role="group" aria-label={name} class="flex flex-wrap items-center gap-1.5">
    {#each options as option (option.value)}
      <button type="button" class="chip" aria-pressed={value === option.value} onclick={() => choose(option.value)}>
        {option.label}
      </button>
    {/each}
  </div>
{/snippet}

{#snippet refusedMessage(field: string)}
  {#if problem && refused === field}<p class="text-bad m-0" role="alert">{problem}</p>{/if}
{/snippet}

<article class="panel flex flex-col gap-3">
  <h3 class="m-0">{t("import.step1")}</h3>
  <p class="m-0 text-muted">{t("import.promptIntro")}</p>

  <label>
    {t("import.material")}
    <textarea
      class="field"
      bind:value={form.material}
      rows="6"
      spellcheck="false"
      placeholder={t("import.materialHint")}
      aria-required="true"></textarea>
  </label>

  {@render chips(
    t("import.scope"),
    SCOPES.map((scope) => ({ value: scope, label: t(`import.scope.${scope}`) })),
    form.scope,
    (value) => {
      scopeChosen = true;
      form.scope = value as PromptForm["scope"];
    },
  )}

  <TopicPicker {topics} bind:value={topicId} label={t("import.topic")} none={t("import.topic.none")} allowNew />
  {#if topicId === "new"}
    <div class="grid gap-x-4 gap-y-2 sm:grid-cols-2">
      <label class="m-0">
        {t("import.topic.name")}
        <input class="field" bind:value={newName} spellcheck="false" autocomplete="off" />
      </label>
      <TopicPicker {topics} bind:value={parentId} label={t("import.topic.inside")} none={t("import.topic.top")} />
    </div>
    {#if made === "deep"}<p class="m-0 text-bad" role="alert">{t("import.topic.deep")}</p>{/if}
  {/if}
  {@render refusedMessage("topic")}

  <details class="rounded-lg border border-line px-3 py-2" bind:open={moreOpen}>
    <summary class="cursor-pointer">
      <strong>{t("import.more")}</strong> <span class="text-muted">{summary}</span>
    </summary>
    <div class="mt-3 flex flex-col gap-3">
      <div class="flex flex-col gap-1">
        <span>{t("import.kind")}</span>
        {@render chips(
          t("import.kind"),
          (["subject", "text"] as const).map((kind) => ({ value: kind, label: t(`import.kind.${kind}`) })),
          form.kind,
          (value) => {
            form.kind = value as PromptForm["kind"];
            kindChosen = true;
          },
        )}
      </div>
      <div class="flex flex-col gap-1">
        <span>{t("import.language")}</span>
        {@render chips(
          t("import.language"),
          LANGUAGES.map((language) => ({ value: language, label: languageName(language) })),
          form.language,
          (value) => (form.language = value as PromptForm["language"]),
        )}
        {#if form.language === "other"}
          <label>
            {t("import.languageName")}
            <input class="field" bind:value={form.other} spellcheck="false" />
          </label>
        {/if}
        {@render refusedMessage("language")}
      </div>
      <label>
        {t("import.quantity")}
        <input
          class="field !w-40"
          type="number"
          min="1"
          max="500"
          bind:value={form.quantity}
          placeholder={t("import.any")}
        />
      </label>
      {@render refusedMessage("quantity")}
      <div class="flex flex-col gap-1">
        <span>{t("import.difficulty")}</span>
        {@render chips(
          t("import.difficulty"),
          [
            { value: "", label: t("import.any") },
            ...DIFFICULTIES.map((level) => ({ value: level, label: t(`difficulty.${level}`) })),
          ],
          form.difficulty,
          (value) => (form.difficulty = value as PromptForm["difficulty"]),
        )}
      </div>
      {#if form.scope === "challenges"}
        <div class="flex flex-col gap-1">
          <span>{t("import.starters")}</span>
          {@render chips(
            t("import.starters"),
            STARTERS.map((starters) => ({ value: starters, label: starterName(starters) })),
            form.starters,
            (value) => (form.starters = value as PromptForm["starters"]),
          )}
          {@render refusedMessage("starters")}
        </div>
      {/if}
    </div>
  </details>

  {#if !form.material.trim()}
    <p class="m-0 text-muted">{t("import.materialNeeded")}</p>
  {:else if problem && (!refused || ![...MORE, "topic"].includes(refused))}
    <p class="text-bad m-0" role="alert">{problem}</p>
  {/if}
  <div class="actions m-0">
    <button type="button" class="btn-primary" disabled={pending || !!problem || !preview} onclick={copy}>
      {copied ? t("import.copied") : t("import.copyInstructions")}
    </button>
  </div>
  {#if copyError}<p class="text-bad m-0" role="alert">{t("import.copyFailed")}</p>{/if}
  {#if form.material.trim() && !problem}
    <details bind:open={promptOpen}>
      <summary class="cursor-pointer">{t("import.preview")}</summary>
      {#if pending && !preview}
        <p class="m-0 text-muted">{t("import.loading")}</p>
      {:else}
        <pre class="m-0 max-h-96 overflow-auto" aria-busy={pending}>{preview}</pre>
      {/if}
    </details>
  {/if}
</article>
