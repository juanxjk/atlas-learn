<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Check from "@lucide/svelte/icons/check";
  import Send from "@lucide/svelte/icons/send";
  import { onDestroy, onMount } from "svelte";
  import { failure, type Challenge, type ChallengeRun, type Language } from "../api";
  import { useApi } from "../context";
  import { draftKey, drafts, dropDraft, earlierDraft, markEdited, useEarlier } from "../drafts.svelte";
  import { codeSpans, t } from "../i18n.svelte";
  import { difficultyText, formatTime, statusText, summary } from "../judging";
  import CallText from "./CallText.svelte";
  import ChallengeExamples from "./ChallengeExamples.svelte";
  import Markdown from "../markdown/Markdown.svelte";
  import { createRunSession, runnerError } from "../code/runSession.svelte";
  import CodeWorkbench from "../code/CodeWorkbench.svelte";
  import ConsentGate from "../code/ConsentGate.svelte";
  import { hasHiddenCharacters } from "../code/noteConsent.svelte";

  const api = useApi();

  let { profile, id, back }: { profile: string; id: number; back: () => void } = $props();

  const names: Record<Language, string> = { lua: "Lua", javascript: "JavaScript" };

  let challenge = $state<Challenge | null>(null);
  const session = createRunSession();
  let mode = $state<"run" | "submit" | null>(null);
  let running = $derived(session.slow ? mode : null);
  let result = $state<{ run: ChallengeRun; submitted: boolean } | null>(null);
  let error = $state("");
  /** Bumped to rebuild the editor after a reset. */
  let version = $state(0);
  let resetting = $state(false);

  let offered = $derived((Object.keys(names) as Language[]).filter((l) => challenge?.starter[l] !== undefined));
  let language = $derived(offered.includes(drafts.language) ? drafts.language : (offered[0] ?? "lua"));
  let starter = $derived(challenge?.starter[language] ?? "");
  let key = $derived(challenge ? draftKey(profile, challenge.id, challenge.revision, language, starter) : "");
  let source = $derived(drafts.source[key] ?? starter);
  /** Code from outside the app runs only after the user says they read it. */
  let foreign = $derived(challenge !== null && (!challenge.shipped || drafts.foreign[key] === true));
  let allowed = $derived(challenge !== null && (!foreign || drafts.accepted[key] === true));
  let hiddenCharacters = $derived(hasHiddenCharacters(starter) || (foreign && hasHiddenCharacters(source)));
  /** Code typed before the challenge was replaced, kept for the user to take back. */
  let earlier = $derived(challenge ? earlierDraft(profile, challenge.id, key, language, offered) : null);
  let discarding = $state(false);
  let headline = $derived(result ? summary(result.run, result.submitted) : null);

  onMount(() => {
    api.challenge(id).then(
      (v) => {
        challenge = v;
      },
      (e) => (error = failure(e).message),
    );
  });

  // Leaving the screen does not leave a script behind.
  onDestroy(() => session.dispose());

  async function run(submit: boolean) {
    if (session.running || !challenge || !allowed) return;
    mode = submit ? "submit" : "run";
    error = "";
    resetting = false;
    const done = await session.start(
      () => api.runChallenge(challenge!.id, challenge!.revision, language, source, submit),
      () => (result = null),
    );
    if (!done) return void (result = null);
    result = { run: done, submitted: submit };
    if (submit && !done.unsaved && summary(done, true).good) challenge!.solved = true;
  }

  function choose(next: Language) {
    // The editor and its toolbar are rebuilt, so the choice gets the focus back.
    setTimeout(() => document.getElementById("challenge-language")?.focus(), 0);
    drafts.language = next;
    result = null;
    resetting = false;
    discarding = false;
  }

  function reset() {
    if (!resetting) return void (resetting = true);
    dropDraft(key);
    resetting = false;
    version += 1;
    // The Reset button is rebuilt (and off now), so the code gets the focus.
    setTimeout(() => document.querySelector<HTMLElement>(".solution .cm-content")?.focus(), 0);
  }

  function takeEarlier() {
    if (!earlier) return;
    useEarlier(earlier.key, key, starter);
    result = null;
    discarding = false;
    resetting = false;
    version += 1;
    setTimeout(() => document.querySelector<HTMLElement>(".solution .cm-content")?.focus(), 0);
  }

  function discardEarlier() {
    if (!discarding) return void (discarding = true);
    if (earlier) dropDraft(earlier.key);
    discarding = false;
  }

  const LEVEL: Record<string, string> = { easy: "text-good", medium: "text-accent", hard: "text-bad" };
  const VERDICT: Record<string, string> = {
    passed: "text-good",
    failed: "text-bad",
    error: "text-bad",
    timed_out: "text-bad",
    not_run: "text-muted",
  };
</script>

<div class="challenge-page min-[900px]:flex min-[900px]:h-[max(32rem,calc(100vh-4rem))] min-[900px]:flex-col">
  <header class="flex items-center justify-start gap-4">
    <button class="btn flex-none" onclick={back}><ArrowLeft size={16} /> {t("runner.all")}</button>
    {#if challenge}
      <h2 class="my-2 min-w-0 leading-[1.3] [overflow-wrap:anywhere]">{challenge.title}</h2>
      <span class={["flex-none rounded-full border border-current px-2 text-xs", LEVEL[challenge.difficulty]]}>
        {difficultyText(challenge.difficulty)}
      </span>
      {#if challenge.solved}<span class="inline-flex flex-none items-center gap-1.5 text-good">
          <Check size={16} />
          {t("challenges.solved")}
        </span>{/if}
    {/if}
  </header>
  {#if earlier}
    <div class="panel m-0 mb-3 flex flex-wrap items-center gap-3" role="status">
      <p class="m-0 flex-1">{t("runner.earlier", { language: names[earlier.language] })}</p>
      <button class="btn-sm" onclick={takeEarlier} disabled={running !== null}>{t("runner.earlierUse")}</button>
      <button class="btn-sm" onclick={discardEarlier} onblur={() => (discarding = false)} disabled={running !== null}>
        {discarding ? t("runner.discard") : t("runner.earlierDiscard")}
      </button>
    </div>
  {/if}
  {#if challenge && foreign}
    <ConsentGate
      heading={t("runner.foreign")}
      body={t("runner.foreignBody")}
      label={t("runner.accept", { language: names[language] })}
      accepted={drafts.accepted[key] === true}
      accept={(v) => (drafts.accepted[key] = v)}
      warning={hiddenCharacters ? t("runner.hiddenCharacters") : ""}
    />
  {/if}
  {#if !challenge && error}<p class="text-bad">{error}</p>{/if}

  {#if challenge}
    <div
      class="grid grid-cols-[minmax(0,1fr)] gap-3 min-[900px]:min-h-0 min-[900px]:flex-1 min-[900px]:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] min-[900px]:grid-rows-[minmax(0,3fr)_minmax(8rem,2fr)] min-[900px]:[grid-template-areas:'description_solution'_'description_results'] min-[1500px]:grid-cols-[minmax(0,4fr)_minmax(0,5fr)_minmax(0,4fr)] min-[1500px]:grid-rows-[minmax(0,1fr)] min-[1500px]:[grid-template-areas:'description_solution_results']"
    >
      <section
        class="panel m-0 min-[900px]:min-h-0 min-[900px]:overflow-auto min-[900px]:[grid-area:description]"
        aria-label={t("runner.description")}
      >
        <Markdown source={challenge.prompt} />
        <ChallengeExamples
          fn={challenge.function}
          examples={challenge.examples}
          anyOrder={challenge.any_order}
          hiddenNote={challenge.hidden ? t("runner.hidden", { count: challenge.hidden }) : t("runner.noHidden")}
          level={3}
        />
        <details>
          <summary>{t("runner.valuesTitle")}</summary>
          <p class="text-muted">
            {#each codeSpans(t("runner.values")) as part}{#if part.code}<code>
                  {part.text}
                </code>{:else}{part.text}{/if}{/each}
          </p>
        </details>
      </section>

      <section
        class="panel solution m-0 min-[900px]:flex min-[900px]:min-h-0 min-[900px]:flex-col min-[900px]:overflow-auto min-[900px]:[grid-area:solution]"
        aria-label={t("runner.solution")}
      >
        {#key `${key}:${version}`}
          <CodeWorkbench
            initial={source}
            {language}
            change={(text) => {
              drafts.source[key] = text;
              drafts.starter[key] = starter;
              markEdited(key);
              if (!challenge!.shipped) drafts.foreign[key] = true;
            }}
            {session}
            run={() => run(false)}
            runLabel={t("runner.runExamples")}
            runTitle={t("runner.runTitle")}
            runBlocked={allowed ? "" : t("runner.mustTick")}
            primary={false}
            compact
          >
            {#snippet lead()}
              <label>
                {t("scratch.language")}
                <select
                  id="challenge-language"
                  class="select-field ml-1.5"
                  value={language}
                  onchange={(e) => choose(e.currentTarget.value as Language)}
                  disabled={running !== null}
                >
                  {#each offered as l}<option value={l}>{names[l]}</option>{/each}
                </select>
              </label>
            {/snippet}
            {#snippet before()}
              <button
                class="btn-sm"
                onclick={reset}
                onblur={() => (resetting = false)}
                disabled={running !== null || source === starter}
              >
                {resetting ? t("runner.discard") : t("runner.reset")}
              </button>
            {/snippet}
            {#snippet after()}
              <button class="btn-primary" onclick={() => run(true)} disabled={running !== null || !allowed}>
                <Send size={15} />
                {running === "submit" ? t("scratch.running") : t("runner.submit")}
              </button>
            {/snippet}
          </CodeWorkbench>
        {/key}
        <p class="mb-0 mt-1.5 text-muted text-[.8rem]">{t("runner.kept")}</p>
      </section>

      <section
        class="panel m-0 min-[900px]:min-h-0 min-[900px]:overflow-auto min-[900px]:[grid-area:results] [&>p:first-child]:mt-0"
        aria-label={t("runner.results")}
        aria-live="polite"
      >
        {#if error || session.error}<p class="text-bad">{error || session.error}</p>{/if}
        {#if running}
          <p class="text-muted">{t("scratch.running")}</p>
        {:else if result && headline}
          <h3 class={["m-0", headline.good ? "text-good" : "text-bad"]}>{headline.text}</h3>
          <p class="text-muted">{t("runner.time", { time: formatTime(result.run.total_ms) })}</p>
          {#if result.run.error && result.run.error !== "stopped"}<pre
              class="my-2 max-h-[40vh] overflow-auto whitespace-pre-wrap font-mono text-[.85rem] text-bad">{runnerError(
                result.run.error,
              )}</pre>{/if}
          {#if result.run.unsaved}<p class="text-bad">{t("runner.unsaved", { reason: result.run.unsaved })}</p>{/if}
          {#if result.run.truncated}<p class="text-muted">{t("runner.cut")}</p>{/if}
          <ol class="m-0 mt-2 list-none p-0">
            {#each result.run.tests as test, i}
              <li class="border-t border-line py-1.5">
                <details open={!test.hidden && test.status !== "passed" && test.status !== "not_run"}>
                  <summary class="flex cursor-pointer flex-wrap gap-x-3 gap-y-1">
                    <span>
                      {test.hidden ? t("runner.hiddenTest", { n: i + 1 }) : t("runner.example", { n: i + 1 })}
                    </span>
                    <span class={["flex-1 font-semibold", VERDICT[test.status]]}>{statusText(test.status)}</span>
                    <span class="text-muted">{test.ms === null ? "" : formatTime(test.ms)}</span>
                  </summary>
                  {#if test.args}
                    <dl class="example-list">
                      <dt>{t("runner.call")}</dt>
                      <dd><code><CallText fn={challenge.function} args={test.args} /></code></dd>
                      <dt>{t("runner.expected")}</dt>
                      <dd><code><bdi>{test.expected}</bdi></code></dd>
                      {#if test.got !== null}
                        <dt>{t("runner.got")}</dt>
                        <dd><code><bdi>{test.got}</bdi></code></dd>
                      {/if}
                      {#if test.output}
                        <dt>{t("runner.printed")}</dt>
                        <dd>
                          <pre
                            class="m-0 max-h-[40vh] overflow-auto whitespace-pre-wrap font-mono text-[.85rem]">{test.output}</pre>
                        </dd>
                      {/if}
                    </dl>
                  {:else}
                    <p class="text-muted">{t("runner.hiddenValues")}</p>
                  {/if}
                  {#if test.error}<pre
                      class="my-2 max-h-[40vh] overflow-auto whitespace-pre-wrap font-mono text-[.85rem] text-bad">{test.error}</pre>{/if}
                </details>
              </li>
            {/each}
          </ol>
        {:else if !error}
          <p class="text-muted">
            {t("runner.help")}
          </p>
        {/if}
      </section>
    </div>
  {/if}
</div>
