---
name: sync-documentation
description: Keep the documentation branch in step with dev by merging dev into it under code/. Use after anything lands on dev, after land-on-dev or digest-plan, or when asked to sync documentation with dev.
---

# Sync documentation with dev

`documentation` keeps a copy of the code under `code/`, equal to the `dev` tree. It is local only: never push it, and add no AI attribution to the merge message. Without a `documentation` branch (fresh clone), say so and stop.

## 1. Merge

In `worktrees/documentation` (`git worktree add worktrees/documentation documentation` if the worktree is missing), with a clean tree:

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
