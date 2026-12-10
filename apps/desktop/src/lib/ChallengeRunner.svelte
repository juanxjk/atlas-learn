<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Check from "@lucide/svelte/icons/check";
  import Play from "@lucide/svelte/icons/play";
  import Send from "@lucide/svelte/icons/send";
  import Square from "@lucide/svelte/icons/square";
  import { onDestroy, onMount } from "svelte";
  import { failure, runnerApi, type Challenge, type ChallengeRun, type Language } from "./api";
  import { useApi } from "./context";
  import { draftKey, drafts } from "./drafts.svelte";
  import { formatTime, statusText, summary } from "./judging";
  import Markdown from "./Markdown.svelte";
  import ScriptEditor from "./ScriptEditor.svelte";

  const api = useApi();

  let { profile, id, back }: { profile: string; id: number; back: () => void } = $props();

  const names: Record<Language, string> = { lua: "Lua", javascript: "JavaScript" };

  let challenge = $state<Challenge | null>(null);
  let running = $state<"run" | "submit" | null>(null);
  let result = $state<{ run: ChallengeRun; submitted: boolean } | null>(null);
  let error = $state("");
  /** Bumped to rebuild the editor after a reset. */
  let version = $state(0);
  let resetting = $state(false);
  let closed = false;

  let offered = $derived(
    (Object.keys(names) as Language[]).filter((l) => challenge?.starter[l] !== undefined),
  );
  let language = $derived(offered.includes(drafts.language) ? drafts.language : (offered[0] ?? "lua"));
  let key = $derived(challenge ? draftKey(profile, challenge.id, challenge.revision, language) : "");
  let starter = $derived(challenge?.starter[language] ?? "");
  let source = $derived(drafts.source[key] ?? starter);
  /** Code from outside the app runs only after the user says they read it. */
  let allowed = $derived(challenge !== null && (challenge.shipped || drafts.accepted[key] === true));
  let headline = $derived(result ? summary(result.run, result.submitted) : null);

  onMount(() => {
    api.challenge(id).then((v) => (challenge = v), (e) => (error = failure(e).message));
  });

  // Leaving the screen does not leave a script behind.
  onDestroy(() => {
    closed = true;
    if (running) runnerApi.stop();
  });

  async function run(submit: boolean) {
    if (running || !challenge || !allowed) return;
    running = submit ? "submit" : "run";
    result = null;
    error = "";
    resetting = false;
    try {
      const done = await api.runChallenge(challenge.id, challenge.revision, language, source, submit);
      if (closed) return;
      result = { run: done, submitted: submit };
      if (submit && !done.unsaved && summary(done, true).good) challenge.solved = true;
    } catch (e) {
      error = failure(e).message;
    }
    running = null;
  }

  function choose(next: Language) {
    drafts.language = next;
    result = null;
    resetting = false;
  }

  function reset() {
    if (!resetting) return void (resetting = true);
    delete drafts.source[key];
    resetting = false;
    version += 1;
  }

  const call = (args: string[]) => `${challenge?.function}(${args.join(", ")})`;
</script>

<div class="challenge-page">
  <header>
    <button class="btn" onclick={back}><ArrowLeft size={16} /> All challenges</button>
    {#if challenge}
      <h2>{challenge.title}</h2>
      <span class="level {challenge.difficulty}">{challenge.difficulty}</span>
      {#if challenge.solved}<span class="text-good inline-flex items-center gap-1.5"><Check size={16} /> Solved</span>{/if}
    {/if}
  </header>
  {#if challenge && !challenge.shipped}
    <div class="warning" role="note">
      <p>
        <strong>This challenge did not come with Atlas Learn.</strong> Its starter code was written by
        someone else. Scripts get no file or network functions, but there is no operating-system sandbox
        yet. Read the code before you run it.
      </p>
      <label>
        <input type="checkbox" bind:checked={() => drafts.accepted[key] === true, (v) => (drafts.accepted[key] = v)} />
        I have read the {names[language]} code and want to run it
      </label>
    </div>
  {/if}
  {#if !challenge && error}<p class="text-bad">{error}</p>{/if}

  {#if challenge}
    <div class="workbench">
      <section class="panel description" aria-label="Description">
        <Markdown source={challenge.prompt} />
        {#if challenge.any_order}<p class="text-muted">The order of the returned list does not matter.</p>{/if}
        <h3>Examples</h3>
        {#each challenge.examples as example}
          <dl class="example">
            <dt>Call</dt>
            <dd><code>{call(example.args)}</code></dd>
            <dt>Returns</dt>
            <dd><code>{example.expected}</code></dd>
          </dl>
        {/each}
        <p class="text-muted">
          {challenge.hidden
            ? `Submit also tries ${challenge.hidden} hidden ${challenge.hidden === 1 ? "test" : "tests"}.`
            : "There are no hidden tests."}
        </p>
        <details>
          <summary>How values are written</summary>
          <p class="text-muted">
            Values are shown as JSON. <code>[…]</code> is a list (a table counted from 1 in Lua),
            <code>{"{…}"}</code> an object (a table with text keys), and <code>null</code> is
            <code>nil</code> in Lua. Positions that a challenge asks for count from 0 in both languages.
          </p>
        </details>
      </section>

      <section class="panel solution" aria-label="Your solution">
        <div class="runbar">
          <label>
            Language
            <select class="select-field" value={language} onchange={(e) => choose(e.currentTarget.value as Language)} disabled={running !== null}>
              {#each offered as l}<option value={l}>{names[l]}</option>{/each}
            </select>
          </label>
          <div class="actions">
            <button class="btn" onclick={reset} onblur={() => (resetting = false)} disabled={running !== null || source === starter}>
              {resetting ? "Discard my code?" : "Reset"}
            </button>
            <button class="btn" onclick={() => runnerApi.stop()} disabled={!running}><Square size={15} /> Stop</button>
            <button class="btn" onclick={() => run(false)} disabled={running !== null || !allowed} title="Run examples (Cmd or Ctrl + Enter)">
              <Play size={15} /> {running === "run" ? "Running…" : "Run examples"}
            </button>
            <button class="btn-primary" onclick={() => run(true)} disabled={running !== null || !allowed}>
              <Send size={15} /> {running === "submit" ? "Running…" : "Submit all tests"}
            </button>
          </div>
        </div>
        {#key `${key}:${version}`}
          <ScriptEditor
            initial={source}
            {language}
            change={(text) => (drafts.source[key] = text)}
            run={() => run(false)}
          />
        {/key}
        <p class="text-muted text-[.8rem]">Your code is kept until you close the app. It is not saved to disk.</p>
      </section>

      <section class="panel results" aria-label="Results" aria-live="polite">
        {#if error}<p class="text-bad">{error}</p>{/if}
        {#if running}
          <p class="text-muted">Running…</p>
        {:else if result && headline}
          <h3 class={headline.good ? "text-good" : "text-bad"}>{headline.text}</h3>
          <p class="text-muted">Time inside your function: {formatTime(result.run.total_ms)}</p>
          {#if result.run.error && result.run.error !== "stopped"}<pre class="output text-bad">{result.run.error}</pre>{/if}
          {#if result.run.unsaved}<p class="text-bad">The attempt was not saved: {result.run.unsaved}</p>{/if}
          {#if result.run.truncated}<p class="text-muted">Printed text was cut at its limit.</p>{/if}
          <ol class="tests">
            {#each result.run.tests as test, i}
              <li class={test.status}>
                <details open={!test.hidden && test.status !== "passed" && test.status !== "not_run"}>
                  <summary>
                    <span>{test.hidden ? "Hidden test" : "Example"} {i + 1}</span>
                    <span class="verdict">{statusText[test.status]}</span>
                    <span class="text-muted">{test.ms === null ? "" : formatTime(test.ms)}</span>
                  </summary>
                  {#if test.args}
                    <dl class="example">
                      <dt>Call</dt>
                      <dd><code>{call(test.args)}</code></dd>
                      <dt>Expected</dt>
                      <dd><code>{test.expected}</code></dd>
                      {#if test.got !== null}
                        <dt>Got</dt>
                        <dd><code>{test.got}</code></dd>
                      {/if}
                      {#if test.output}
                        <dt>Printed</dt>
                        <dd><pre class="output">{test.output}</pre></dd>
                      {/if}
                    </dl>
                  {:else}
                    <p class="text-muted">The values of hidden tests are not shown.</p>
                  {/if}
                  {#if test.error}<pre class="output text-bad">{test.error}</pre>{/if}
                </details>
              </li>
            {/each}
          </ol>
        {:else if !error}
          <p class="text-muted">
            Run examples tries the tests shown. Submit all tests also tries the hidden ones and records
            whether you solved it. Each test may take 2 seconds, a whole run 10.
          </p>
        {/if}
      </section>
    </div>
  {/if}
</div>
