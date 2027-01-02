<script lang="ts">
  import type { ImportCheck } from "../api";
  import FixRequest from "./FixRequest.svelte";
  import { t } from "../i18n.svelte";
  import { shownText } from "../ui/shownText";

  let {
    check,
    chosen = null,
    busy = false,
    back,
    confirm,
  }: {
    check: ImportCheck;
    /** The names of the topic chosen for the instructions, if any. */
    chosen?: string[] | null;
    busy?: boolean;
    back: () => void;
    confirm: (replace: boolean) => void;
  } = $props();

  const id = $props.id();
  let replace = $state(false);

  // The core sends names in NFC, cut to 200 characters.
  const fold = (name: string) => [...name.normalize("NFC").toLowerCase()].slice(0, 200).join("");
  const same = (a: string[], b: string[]) => a.length === b.length && a.every((name, i) => fold(name) === fold(b[i]));
  /** Untrusted text inside a sentence keeps its own direction, as `<bdi>` would. */
  // By number: the compiler warns of these characters when they are written, even escaped.
  const isolated = (text: string) => String.fromCharCode(0x2068) + text + String.fromCharCode(0x2069);
  let elsewhere = $derived(
    chosen !== null &&
      !same(
        chosen,
        check.levels.map((level) => level.name),
      ),
  );
  let changes = $derived(check.added + check.replaced);
  /** Why Import cannot be pressed, if it cannot. */
  let blocked = $derived(
    check.clashes.length
      ? t("import.check.clashBlocks")
      : check.replaced && !replace
        ? t("import.check.tickFirst")
        : "",
  );

  const path = (names: string[]) => names.map((name) => shownText(name)).join(" › ");
  /** A card's side may have several lines; the list shows it on one. */
  const line = (text: string) => shownText(text.replace(/[\r\n\t]+/g, " "));
  const focus = (node: HTMLElement) => node.focus();
</script>

<section
  class="flex flex-col gap-3 rounded-lg border border-line p-4 [overflow-wrap:anywhere]"
  aria-labelledby="{id}-title"
>
  <h4 class="m-0 text-base" id="{id}-title" tabindex="-1" use:focus>{t("import.check.title")}</h4>

  <div>
    <p class="m-0 text-muted">{t("import.check.destination")}</p>
    <p class="m-0">
      {#each check.levels as level, i (i)}
        {#if i}<span aria-hidden="true">{" › "}</span>{/if}<bdi class="font-medium">
          {shownText(level.name)}
        </bdi>{#if level.new}{" "}<span class="rounded-full border border-accent px-1.5 text-[.75rem] text-accent">
            {t("import.check.new")}
          </span>{/if}
      {/each}
    </p>
    {#if check.similar.length}
      <p class="m-0 mt-1">{t("import.check.similar")}</p>
      <ul class="m-0">
        {#each check.similar as names, i (i)}<li><bdi>{path(names)}</bdi></li>{/each}
      </ul>
    {/if}
    {#if elsewhere}<p class="m-0 mt-1 font-medium">
        {t("import.check.elsewhere", { topic: isolated(path(chosen!)) })}
      </p>{/if}
  </div>

  <ul class="m-0 flex list-none flex-wrap gap-x-4 p-0 text-muted">
    {#each check.kinds as one (one.kind)}<li>{t(`browse.types.${one.kind}`)}: {one.count}</li>{/each}
  </ul>
  <p class="m-0">
    {t("import.check.counts", { added: check.added, replaced: check.replaced, unchanged: check.unchanged })}
  </p>
  {#if check.duplicates}<p class="m-0 font-semibold text-bad">
      {t("import.duplicates", { count: check.duplicates })}
    </p>{/if}

  {#if check.clashes.length}
    <div class="text-bad">
      <p class="m-0">{t("import.check.clashes")}</p>
      <ul class="m-0">
        {#each check.clashes as clash, i (i)}
          <li>
            {t("import.check.clash", {
              key: isolated(shownText(clash.key)),
              from: t(`import.type.${clash.from}`),
              to: t(`import.type.${clash.to}`),
            })}
          </li>
        {/each}
      </ul>
      {#if check.clash_count > check.clashes.length}<p class="m-0">
          {t("import.check.andMore", { count: check.clash_count - check.clashes.length })}
        </p>{/if}
    </div>
    {#if check.fix}<FixRequest text={check.fix} />{/if}
  {/if}

  {#if check.replaced}
    <div class="rounded-lg border border-bad p-3">
      <p class="m-0 font-medium">{t("import.check.replacing", { count: check.replaced })}</p>
      <ul class="m-0">
        {#each check.replacements as item, i (i)}
          <li>
            <bdi>{line(item.old)}</bdi><span aria-hidden="true">{" → "}</span><span class="sr-only">
              {` ${t("import.check.becomes")} `}
            </span><bdi>{line(item.new)}</bdi>
            {#if item.edited}<span class="text-bad"> ({t("import.check.edited")})</span>{/if}
          </li>
        {/each}
      </ul>
      {#if check.replaced > check.replacements.length}<p class="m-0 text-muted">
          {t("import.check.andMore", { count: check.replaced - check.replacements.length })}
        </p>{/if}
      {#if check.edited}<p class="m-0 mt-2 text-bad">{t("import.check.editedCount", { count: check.edited })}</p>{/if}
      {#if check.lost.notes}<p class="m-0 text-bad">{t("import.check.lostNotes", { count: check.lost.notes })}</p>{/if}
      {#if check.lost.statuses}<p class="m-0 text-bad">
          {t("import.check.lostStatuses", { count: check.lost.statuses })}
        </p>{/if}
      {#if check.lost.cards}<p class="m-0 text-bad">{t("import.check.lostCards", { count: check.lost.cards })}</p>{/if}
      {#if check.solved_lost}<p class="m-0 text-bad">
          {t("import.check.lostSolved", { count: check.solved_lost })}
        </p>{/if}
      {#if check.own_code_notes}<p class="m-0">{t("import.check.ownCode", { count: check.own_code_notes })}</p>{/if}
      <p class="m-0 mt-2">{t("import.check.noUndo")}</p>
      <label>
        <input type="checkbox" bind:checked={replace} disabled={busy} />
        {t("import.check.replace", { count: check.replaced })}
      </label>
    </div>
  {/if}

  {#if check.code_items}<p class="m-0 font-medium">{t("import.check.code", { count: check.code_items })}</p>{/if}

  {#if !changes && !check.clashes.length}<p class="m-0 font-medium">{t("import.check.nothing")}</p>{/if}
  {#if blocked}<p class="m-0 text-muted" id="{id}-why">{blocked}</p>{/if}
  <div class="actions m-0">
    <button type="button" class="btn" disabled={busy} onclick={back}>{t("import.check.back")}</button>
    {#if changes}
      <!-- Blocked, not disabled: the keyboard still reaches it, so the reason is read out. -->
      <button
        type="button"
        class="btn-primary aria-disabled:cursor-default aria-disabled:opacity-50"
        disabled={busy}
        aria-disabled={blocked ? true : undefined}
        aria-describedby={blocked ? `${id}-why` : undefined}
        onclick={() => blocked || confirm(replace)}
      >
        {t("import.check.confirm", { count: changes })}
      </button>
    {/if}
  </div>
</section>
