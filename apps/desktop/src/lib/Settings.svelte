<script lang="ts">
  import { appApi, failure, type AgentAccess, type AgentBatch, type AgentSetup } from "./api";
  import { chooseLocale, formatDate, i18n, t } from "./i18n.svelte";
  import type { Key } from "./i18n/en";
  import { LOCALES, parseLocale } from "./locale";
  import { outside } from "./outside.svelte";
  import { profiles, switchProfile } from "./profiles.svelte";
  import { chooseTheme, currentTheme, parseTheme, THEMES } from "./theme";

  let { manage }: { manage: () => void } = $props();

  let theme = $state(currentTheme());
  // "" is the system choice.
  let locale = $state<string>(i18n.choice ?? "");

  /** How to connect an AI agent to the open profile. Read again when the profile changes. */
  let setup = $state<AgentSetup | null>(null);
  let setupError = $state("");
  $effect(() => {
    const active = profiles.list?.active;
    setup = null;
    setupError = "";
    if (!active) return;
    // A reply for a profile that is no longer the open one is dropped.
    const current = () => profiles.list?.active === active;
    appApi.agentSetup(active).then(
      (found) => current() && (setup = found),
      (e) => current() && (setupError = failure(e).message || t("agents.failed")),
    );
  });

  /** What agents may do here, and the imports they made that can still be undone. */
  let access = $state<AgentAccess | null>(null);
  let batches = $state<AgentBatch[]>([]);
  let agentNote = $state("");
  let agentError = $state("");
  let undoing = $state<number | null>(null);

  // Switching profile clears what belongs to the old one at once, so a click cannot reach the new one.
  $effect(() => {
    const active = profiles.list?.active;
    access = null;
    batches = [];
    undoing = null;
    agentNote = "";
    agentError = "";
    if (!active) return;
    const current = () => profiles.list?.active === active;
    appApi.agentAccess(active).then(
      (found) => current() && (access = found),
      () => {},
    );
  });

  // An import by an agent while this is open adds a row.
  $effect(() => {
    const active = profiles.list?.active;
    outside.count;
    if (!active) return;
    appApi.agentBatches(active).then(
      (found) => profiles.list?.active === active && (batches = found),
      () => profiles.list?.active === active && (batches = []),
    );
  });

  async function setAccess(change: { read?: boolean; write?: boolean }) {
    const active = profiles.list?.active;
    if (!active) return;
    agentError = "";
    try {
      access = await appApi.setAgentAccess(active, change.read ?? null, change.write ?? null);
    } catch {
      agentError = t("agents.accessFailed");
      access = await appApi.agentAccess(active).catch(() => access);
    }
  }

  async function undo(batch: AgentBatch) {
    const active = profiles.list?.active;
    if (!active) return;
    undoing = null;
    agentNote = "";
    agentError = "";
    try {
      const done = await appApi.undoBatch(active, batch.id);
      if (profiles.list?.active !== active) return;
      agentNote = t("agents.undone", { ...done });
      batches = await appApi.agentBatches(active);
    } catch {
      agentError = t("agents.undoFailed");
    }
  }

  const clientOf = (source: string) => source.replace(/^mcp:/, "");

  /** The text last copied, so its button can say so. */
  let copied = $state("");
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = text;
    } catch {
      copied = "";
      setupError = t("import.copyFailed");
    }
  }
</script>

<section class="flex max-w-xl flex-col gap-4">
  <h2 class="m-0">{t("settings.title")}</h2>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.appearance")}</h3>
    <label>
      {t("theme.label")}
      <select class="field" bind:value={theme} onchange={() => chooseTheme(parseTheme(theme))}>
        {#each THEMES as option (option.id)}
          <option value={option.id}>{t(`theme.${option.id}` as Key)}</option>
        {/each}
      </select>
    </label>
  </article>

  <article class="panel flex flex-col gap-3">
    <h3 class="m-0">{t("settings.language")}</h3>
    <label>
      {t("language.label")}
      <select class="field" bind:value={locale} onchange={() => chooseLocale(parseLocale(locale))}>
        <option value="">{t("language.system")}</option>
        {#each LOCALES as option (option.id)}
          <option value={option.id}>{option.name}</option>
        {/each}
      </select>
    </label>
  </article>

  {#if profiles.list}
    <article class="panel flex flex-col gap-3">
      <h3 class="m-0">{t("profile.title")}</h3>
      <p class="m-0 text-muted">{t("profile.intro")}</p>
      <label>
        {t("profile.current")}
        <select
          class="field"
          value={profiles.list.active ?? ""}
          onchange={(e) => {
            const select = e.currentTarget;
            switchProfile(select.value);
            // Stays on the open profile unless the switch goes ahead.
            select.value = profiles.list?.active ?? "";
          }}
        >
          {#each profiles.list.profiles as profile (profile.id)}
            <option value={profile.id}>{profile.name}</option>
          {/each}
        </select>
      </label>
      <div><button class="btn" onclick={manage}>{t("profile.manage")}</button></div>
    </article>
  {/if}

  {#if setup || setupError}
    <article class="panel flex flex-col gap-3">
      <h3 class="m-0">{t("settings.agents")}</h3>
      <p class="m-0 text-muted">{t("agents.intro")}</p>
      {#if setupError}<p class="text-bad m-0" role="alert">{setupError}</p>{/if}
      {#if setup}
        <p class="m-0"><strong>{t("agents.writesTo", { name: setup.profile })}</strong></p>
        <p class="m-0 text-muted">{t("agents.warning")}</p>
        <p class="m-0">{t("agents.claude")}</p>
        <pre class="field m-0 overflow-x-auto whitespace-pre-wrap break-all">{setup.claude}</pre>
        <div>
          <button class="btn" onclick={() => copy(setup!.claude)}>
            {copied === setup.claude ? t("import.copied") : t("import.copy")}
          </button>
        </div>
        <p class="m-0">{t("agents.config")}</p>
        <pre class="field m-0 overflow-x-auto">{setup.config}</pre>
        <div>
          <button class="btn" onclick={() => copy(setup!.config)}>
            {copied === setup.config ? t("import.copied") : t("import.copy")}
          </button>
        </div>
        <p class="m-0 text-muted">{t("agents.moved")}</p>
      {/if}
      {#if access}
        <h4 class="m-0">{t("agents.access")}</h4>
        <label class="flex items-center gap-2">
          <input type="checkbox" checked={access.read} onchange={(e) => setAccess({ read: e.currentTarget.checked })} />
          {t("agents.read")}
        </label>
        <label class="flex items-center gap-2">
          <input type="checkbox" checked={access.write} onchange={(e) => setAccess({ write: e.currentTarget.checked })} />
          {t("agents.write")}
        </label>
      {/if}
      {#if agentError}<p class="text-bad m-0" role="alert">{agentError}</p>{/if}
      {#if agentNote}<p class="m-0" role="status">{agentNote}</p>{/if}
      <h4 class="m-0">{t("agents.batches")}</h4>
      {#if batches.length === 0}
        <p class="m-0 text-muted">{t("agents.noBatches")}</p>
      {:else}
        <ul class="m-0 flex list-none flex-col gap-2 p-0">
          {#each batches as batch (batch.id)}
            <li class="flex flex-col gap-2">
              <span>
                {t("agents.batch", {
                  client: clientOf(batch.source),
                  when: formatDate(batch.created_at * 1000, { dateStyle: "medium", timeStyle: "short" }),
                  added: batch.added,
                  updated: batch.updated,
                })}
              </span>
              {#if undoing === batch.id}
                <p class="m-0 text-muted">{t("agents.undoAsk", { added: batch.added, updated: batch.updated })}</p>
                <div class="flex gap-2">
                  <button class="btn" onclick={() => undo(batch)}>{t("agents.undoConfirm")}</button>
                  <button class="btn" onclick={() => (undoing = null)}>{t("common.cancel")}</button>
                </div>
              {:else}
                <div><button class="btn" onclick={() => (undoing = batch.id)}>{t("agents.undo")}</button></div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </article>
  {/if}
</section>
