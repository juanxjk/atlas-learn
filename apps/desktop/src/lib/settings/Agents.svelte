<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Copy from "@lucide/svelte/icons/copy";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import { appApi, failure, type AgentAccess, type AgentBatch, type AgentSetup } from "../api";
  import { dropItemDrafts } from "../drafts.svelte";
  import { codeSpans, formatDate, t } from "../i18n.svelte";
  import { outside } from "../outside.svelte";
  import { profiles } from "../profiles/profiles.svelte";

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
      // A removed item's id is never used again, so no screen could show or drop a solution typed for it.
      dropItemDrafts(active, done.removed_items);
      if (profiles.list?.active !== active) return;
      agentNote = t("agents.undone", { removed: done.removed, restored: done.restored, kept: done.kept });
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

<section class="flex flex-col gap-7">
  <div class="flex flex-col gap-2">
    <p class="m-0 max-w-[70ch] text-muted">{t("agents.intro")}</p>
    {#if setupError}<p class="m-0 text-bad" role="alert">{setupError}</p>{/if}
  </div>

  {#if setup}
    <div>
      <h3 class="settings-heading mb-0! [overflow-wrap:anywhere]">{t("agents.writesTo", { name: setup.profile })}</h3>
      <p class="settings-hint mb-2">{t("agents.warning")}</p>
      <div class="panel settings-card">
        <div class="flex min-w-0 flex-col gap-2 px-5 py-4">
          <div class="flex items-center justify-between gap-4">
            <p class="m-0 min-w-0" id="agent-config-label">
              {#each codeSpans(t("agents.config")) as part}{#if part.code}<code>
                    {part.text}
                  </code>{:else}{part.text}{/if}{/each}
            </p>
            <button class="btn-sm flex-none" aria-describedby="agent-config-label" onclick={() => copy(setup!.config)}>
              {#if copied === setup.config}<Check size={14} /> {t("import.copied")}{:else}<Copy size={14} />
                {t("import.copy")}{/if}
            </button>
          </div>
          <pre class="field m-0 max-w-full overflow-x-auto">{setup.config}</pre>
        </div>
      </div>
      <p class="settings-hint mt-2">{t("agents.moved")}</p>
    </div>
  {/if}

  {#if access}
    <div>
      <h3 class="settings-heading">{t("agents.access")}</h3>
      <div class="panel settings-card">
        <label class="settings-row m-0 cursor-pointer flex-nowrap!">
          <span class="min-w-0 flex-1">{t("agents.read")}</span>
          <input
            class="switch"
            type="checkbox"
            role="switch"
            checked={access.read}
            onchange={(e) => setAccess({ read: e.currentTarget.checked })}
          />
        </label>
        <label class="settings-row m-0 cursor-pointer flex-nowrap!">
          <span class="min-w-0 flex-1">{t("agents.write")}</span>
          <input
            class="switch"
            type="checkbox"
            role="switch"
            checked={access.write}
            onchange={(e) => setAccess({ write: e.currentTarget.checked })}
          />
        </label>
      </div>
    </div>
  {/if}
  {#if agentError}<p class="m-0 text-bad" role="alert">{agentError}</p>{/if}
  {#if agentNote}<p class="m-0" role="status">{agentNote}</p>{/if}

  <div>
    <h3 class="settings-heading">{t("agents.batches")}</h3>
    {#if batches.length === 0}
      <div class="panel settings-card">
        <p class="m-0 px-5 py-4 text-muted">{t("agents.noBatches")}</p>
      </div>
    {:else}
      <ul class="panel settings-card list-none">
        {#each batches as batch (batch.id)}
          <li class="flex flex-col gap-2 px-5 py-3.5">
            <div class="flex items-start justify-between gap-4">
              <span id="batch-{batch.id}" class="min-w-0 [overflow-wrap:anywhere]">
                {t("agents.batch", {
                  client: clientOf(batch.source),
                  when: formatDate(batch.created_at * 1000, { dateStyle: "medium", timeStyle: "short" }),
                  added: batch.added,
                  updated: batch.updated,
                })}
              </span>
              {#if undoing !== batch.id}
                <button
                  class="btn-sm flex-none"
                  aria-describedby="batch-{batch.id}"
                  onclick={() => (undoing = batch.id)}
                >
                  <Undo2 size={14} />
                  {t("agents.undo")}
                </button>
              {/if}
            </div>
            {#if undoing === batch.id}
              <p class="settings-hint mt-0!">{t("agents.undoAsk", { added: batch.added, updated: batch.updated })}</p>
              <div class="flex flex-wrap gap-2">
                <button class="btn-sm" onclick={() => undo(batch)}>{t("agents.undoConfirm")}</button>
                <button class="btn-sm" onclick={() => (undoing = null)}>{t("common.cancel")}</button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>
