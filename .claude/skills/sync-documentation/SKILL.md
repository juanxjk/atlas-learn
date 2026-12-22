---
name: sync-documentation
description: Keep the documentation branch in step with dev by merging dev into it under code/. Use after anything lands on dev, after land-on-dev or digest-plan, when asked to sync documentation with dev, or when the documentation branch or its worktree is needed or missing.
---

# Sync documentation with dev

After anything lands on `dev`, run this skill.

## The branch

`documentation` is a separate (orphan) branch, local only, checked out as a worktree in `worktrees/documentation`. It holds the **plans** (`plans/<topic>.md`), which are private and noisy, and a copy of the code under `code/`, equal to the `dev` tree. Never push it (see `AGENTS.md`), and add no AI attribution to the merge message. If the branch exists but the worktree is missing: `git worktree add worktrees/documentation documentation`. Without a `documentation` branch (fresh clone), there is nothing to sync: say so and stop.

## 1. Merge

In `worktrees/documentation`, with a clean tree:

```sh
git merge -X subtree=code/ dev -m "chore: sync dev into documentation under code/"
```

On a conflict, stop and show the user.

## 2. Check

All of these must hold:

```sh
test "$(git rev-parse dev^{tree})" = "$(git rev-parse documentation:code)"   # code/ equals dev
! git merge-base --is-ancestor documentation dev                              # dev never contains documentation
test -z "$(git ls-tree dev -- plans plan.md)"                                 # no plans reached dev
test -z "$(git config --get-regexp '^branch\.documentation\.')"               # no upstream: it cannot be pushed by accident
```

If the first check fails, run the merge again and compare `git diff --stat dev documentation:code`. If the second or third fails, stop: something from `documentation` leaked into `dev`, and the user decides how to undo it (never rewrite pushed history).

## Report

The merge commit, which checks passed, and what was not done (no push).
