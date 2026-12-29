---
name: sync-documentation
description: Keep the local documentation and backlog branches in step with dev by merging dev into them. Use after anything lands on dev, after land-on-dev or digest-plan, when asked to sync documentation or backlog with dev, or when one of these branches or its worktree is needed or missing.
---

# Sync documentation and backlog with dev

After anything lands on `dev`, run this skill: "Documentation" and then "Backlog". Each is done even if the other branch is missing.

## Documentation

`documentation` is a separate (orphan) branch, local only, checked out as a worktree in `worktrees/documentation`. It holds the **plans** (`plans/<topic>.md`), which are private and noisy, and a copy of the code under `code/`, equal to the `dev` tree. Never push it (see `AGENTS.md`), and add no AI attribution to the merge message. If the branch exists but the worktree is missing: `git worktree add worktrees/documentation documentation`. Without a `documentation` branch (fresh clone), there is nothing to sync here: say so and go on to "Backlog".

### 1. Merge

In `worktrees/documentation`, with a clean tree:

```sh
git merge -X subtree=code/ dev -m "chore: sync dev into documentation under code/"
```

On a conflict, stop and show the user.

### 2. Check

All of these must hold:

```sh
test "$(git rev-parse dev^{tree})" = "$(git rev-parse documentation:code)"   # code/ equals dev
! git merge-base --is-ancestor documentation dev                              # dev never contains documentation
test -z "$(git ls-tree dev -- plans plan.md)"                                 # no plans reached dev
test -z "$(git config --get-regexp '^branch\.documentation\.')"               # no upstream: it cannot be pushed by accident
```

If the first check fails, run the merge again and compare `git diff --stat dev documentation:code`. If the second or third fails, stop: something from `documentation` leaked into `dev`, and the user decides how to undo it (never rewrite pushed history).

## Backlog

`backlog` is a local-only branch with internal tasks, checked out in `worktrees/backlog`. It starts from `dev` and adds only the folder `backlog/`. Never push it, open a pull request from it, merge it into `dev` or delete it. If the branch exists but the worktree is missing: `git worktree add worktrees/backlog backlog`. Without a `backlog` branch (fresh clone), say so and skip this.

In `worktrees/backlog`, with a clean tree (never discard uncommitted tasks):

```sh
git merge dev -m "chore: sync dev into backlog"
```

On a conflict, stop and show the user. Then all of these must hold:

```sh
git merge-base --is-ancestor dev backlog                  # backlog is up to date
! git merge-base --is-ancestor backlog dev                # dev never contains backlog
test -z "$(git ls-tree dev -- backlog)"                   # backlog/ never reaches dev
test -z "$(git diff --name-only dev backlog -- ':!backlog')"  # it differs from dev only in backlog/
test -z "$(git config --get-regexp '^branch\.backlog\.')"  # no upstream: it cannot be pushed by accident
```

If the second or third fails, stop: something from `backlog` leaked into `dev`, and the user decides how to undo it (never rewrite pushed history).

## Report

The merge commits, which checks passed, and what was not done (no push).
