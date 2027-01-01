---
name: digest-plan
description: Digest a finished Atlas Learn plan into documentation, archive it and clean up. Use after the last code branch of a plan has been merged into dev, when asked to digest, archive, close or finish a plan, or when create-plan or land-on-dev says the plan is done.
---

# Digest a plan

A plan records why and how. When it is done, its result goes into two kinds of documentation and the plan itself is archived. Commit format is in `semantic-commit`. Plans (history and decisions) are archived on `documentation` under `plans/<topic>.md`, never in `dev`; never merge a plan branch into `dev`. Never push `documentation`, `backlog` or any `plans-*` branch, and add no AI attribution to a commit or merge message.

Fresh clone without `documentation`: say so, do step 2, skip steps 1 and 3 to 7.

## 0. Check the precondition

Stop and tell the user if any of this fails:

- Every checklist item in `worktrees/plans-<topic>/plans/<topic>.md` is ticked or skipped with a reason, and every gate is cleared or handed to the user. The digest's own gate does not count.
- For each code branch the plan names: `git merge-base --is-ancestor <branch> dev`. Never archive a plan before its code is merged.
- `git -C worktrees/plans-<topic> status --short` is empty.

An abandoned plan skips the first check. It is archived with `Status: abandoned (<date>): <reason>`, and step 1 still makes the technical doc describe what is on `dev`.

## 1. Technical documentation

The docs ship with the code, so this is a **verification**. Read the files in `docs/` named in the plan's *Docs to update* and compare them with the code on `dev`:

- They describe current behavior, not history. No "v2" sections.
- What the plan proposed and the code did not do is gone or marked `Planned:`.
- If something is stale, fix it on a `docs/<topic>` branch from `dev` (a worktree in `worktrees/`), commit `docs(<topic>): ...` and land it with `land-on-dev`.

Report the **claims you removed and the `Planned:` lines word for word**, and a short summary of the rest. If a fix is needed and the plan touches security, the import contract, the data model, or the runner and script execution, show it to the user and wait for their go-ahead before committing.

## 2. User help

If the Digest section lists a help article, check that it exists on `dev` in `en`, `pt-BR` and `es` (`apps/desktop/src/lib/help/`). It should have shipped with the feature. If it did not, use `write-help-article` on a `docs/help-<topic>` branch and land it with `land-on-dev`. If the plan says `n/a`, confirm the reason still holds.

## 3. Archive the plan

From `worktrees/documentation`:

1. In the plan, set `Status: done (<date>)` and add a **Digest** footer: file names of the technical doc and help article, the merge commits on `dev` (one per code branch), and what was not done. Commit on `plans-<topic>` as `docs(plan): digest the plan`.
2. `git merge --no-ff plans-<topic> -m "docs(plans): archive the <topic> plan"`.
3. Add a line to `plans/README.md` (plan, status, one-sentence outcome), newest first. Commit `docs(plans): index the <topic> plan`.

The plan file already sits at `plans/<topic>.md`, so there is no move step. If a merge conflicts, stop and show the user.

## 4. Clean up

From `worktrees/documentation`, in this order:

1. `git merge-base --is-ancestor plans-<topic> documentation`
2. `git worktree remove worktrees/plans-<topic>` (never `--force`)
3. `git branch -d plans-<topic>` (it checks against the current branch, so it must run here; never `-D`)

Code branches are offered for removal by `land-on-dev`, not here.

## 5. Sync

Run the `sync-documentation` skill.

## Report

The technical doc files changed, the removed and `Planned:` lines, the help article status, the archive commit, what was cleaned up, and anything skipped.
