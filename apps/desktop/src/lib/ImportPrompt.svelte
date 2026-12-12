<script lang="ts">
  import { appApi, failure } from "./api";
  import { useApi } from "./context";
  import { t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES } from "./locale";
  import { rememberChoices, storedChoices } from "./promptChoices";
  import { DIFFICULTIES, guessKind, LANGUAGES, SCOPES, STARTERS, toOptions, type PromptForm } from "./promptOptions";
  import { paths, type TopicPath } from "./tree";

  const api = useApi();

  /** The topic the screen was opened from, if any. */
  let { topic = null }: { topic?: number | null } = $props();

  let form = $state<PromptForm>(storedChoices());
  /** The id of the chosen topic, or "" for none. */
  // svelte-ignore state_referenced_locally
  let topicId = $state(topic === null ? "" : String(topic));
  let topics = $state<TopicPath[]>([]);
  let preview = $state("");
  let problem = $state<string | null>(null);
  let pending = $state(true);
  let copied = $state(false);
  /** A copy the system refused. The preview stays on screen so it can be selected by hand. */
  let copyError = $state(false);
  /** Once the user picks the kind of material, it is no longer guessed. */
  let kindChosen = $state(false);

  $effect(() => {
    if (!kindChosen) form.kind = guessKind(form.material);
  });

  api.topics().then(
    (found) => {
      topics = paths(found);
      // A topic that is gone cannot stay chosen.
      if (!topics.some((one) => String(one.id) === topicId)) topicId = "";
    },
    () => (topics = []),
  );

  $effect(() => rememberChoices($state.snapshot(form)));

  /** Waits for a pause in typing, and keeps only the answer to the newest question. */
  let latest = 0;
  $effect(() => {
    // Nothing to ask for until there is some material.
    if (!form.material.trim()) {
      latest++;
      preview = "";
      problem = null;
      pending = false;
      copied = false;
      copyError = false;
      return;
    }
    const options = toOptions({ ...form, topic: topics.find((one) => String(one.id) === topicId)?.names ?? null });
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
      } catch (e) {
        if (ask !== latest) return;
        preview = "";
        problem = describe(e);
      }
      pending = false;
      copied = false;
    }, 150);
    return () => clearTimeout(timer);
  });

  /** The message of a refused option names the control in the interface language, not the core's English field. */
  function describe(e: unknown): string {
    const raw = e as { code?: unknown; params?: { field?: unknown } };
    const field = raw?.params?.field;
    if (raw?.code === "prompt_option" && typeof field === "string" && FIELDS[field]) {
      return t("error.prompt_option", { field: t(FIELDS[field]) });
    }
    return failure(e).message;
  }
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
    }
  }
</script>

<article class="panel flex flex-col gap-3">
  <h3 class="m-0">{t("import.promptTitle")}</h3>
  <p class="m-0 text-muted">{t("import.promptIntro")}</p>

  <label>
    {t("import.material")}
    <textarea class="field" bind:value={form.material} rows="6" spellcheck="false" placeholder={t("import.materialHint")} aria-required="true"></textarea>
  </label>

  <label>
    {t("import.kind")}
    <select class="field" bind:value={form.kind} onchange={() => (kindChosen = true)}>
      <option value="subject">{t("import.kind.subject")}</option>
      <option value="text">{t("import.kind.text")}</option>
    </select>
  </label>

  <div role="group" aria-label={t("import.scope")} class="flex flex-wrap gap-2">
    {#each SCOPES as scope (scope)}
      <button class={form.scope === scope ? "btn btn-primary" : "btn"} aria-pressed={form.scope === scope} onclick={() => (form.scope = scope)}>
        {t(`import.scope.${scope}` as Key)}
      </button>
    {/each}
  </div>

  <div class="grid gap-x-4 gap-y-1 sm:grid-cols-2">
    <label>
      {t("import.language")}
      <select class="field" bind:value={form.language}>
        {#each LANGUAGES as language (language)}
          <option value={language}>
            {#if language === "same" || language === "other"}{t(`import.language.${language}` as Key)}{:else}{LOCALES.find((one) => one.id === language)?.name}{/if}
          </option>
        {/each}
      </select>
    </label>
    {#if form.language === "other"}
      <label>
        {t("import.languageName")}
        <input class="field" bind:value={form.other} spellcheck="false" />
      </label>
    {/if}
    <label>
      {t("import.topic")}
      <select class="field" bind:value={topicId}>
        <option value="">{t("import.topic.none")}</option>
        {#each topics as topic (topic.id)}
          <option value={String(topic.id)}>{topic.names.join(" › ")}</option>
        {/each}
      </select>
    </label>
    <label>
      {t("import.quantity")}
      <input class="field" type="number" min="1" max="500" bind:value={form.quantity} placeholder={t("import.any")} />
    </label>
    <label>
      {t("import.difficulty")}
      <select class="field" bind:value={form.difficulty}>
        <option value="">{t("import.any")}</option>
        {#each DIFFICULTIES as level (level)}
          <option value={level}>{t(`difficulty.${level}` as Key)}</option>
        {/each}
      </select>
    </label>
    {#if form.scope === "challenges"}
      <label>
        {t("import.starters")}
        <select class="field" bind:value={form.starters}>
          {#each STARTERS as starters (starters)}
            <option value={starters}>
              {#if starters === "both"}{t("import.starters.both")}{:else if starters === "lua"}Lua{:else}JavaScript{/if}
            </option>
          {/each}
        </select>
      </label>
    {/if}
  </div>

  <h4 class="m-0">{t("import.preview")}</h4>
  {#if !form.material.trim()}
    <p class="m-0 text-muted">{t("import.materialNeeded")}</p>
  {:else if problem}
    <p class="text-bad m-0" role="alert">{problem}</p>
  {:else if pending && !preview}
    <p class="m-0 text-muted">{t("import.loading")}</p>
  {:else}
    <pre class="m-0 max-h-96 overflow-auto" aria-busy={pending}>{preview}</pre>
  {/if}
  {#if copyError}<p class="text-bad m-0" role="alert">{t("import.copyFailed")}</p>{/if}
  <div class="actions m-0">
    <button class="btn" aria-label={t("import.copyLabel", { title: t("import.promptTitle") })} disabled={pending || !!problem || !preview} onclick={copy}>
      {copied ? t("import.copied") : t("import.copy")}
    </button>
  </div>
</article>
