---
name: semantic-commit
description: Create git commits in semantic (Conventional Commits) format. Use whenever committing changes in this repository, on any branch or worktree.
---

# Semantic commit

The commit rules are in the "Commits" section of `AGENTS.md` at the repository root. Read it and follow it.

## Steps

1. Check where you are: `git branch --show-current` and `git worktree list`. Commit on the branch the work belongs to, in its worktree (`AGENTS.md`, "Branches and documentation"). Never commit to `dev` by accident, and never to a branch whose work is already merged into `dev` (look for its merge in `git log --merges --oneline dev`; a new branch with no commits yet also shows in `git branch --merged dev`, which is fine); start a new branch instead. Plan ticks go on the `plans-*` branch, design notes on `documentation`.
2. Check what changed with `git status` and `git diff`. Technical docs are in `docs/`, on the same branch as the code; plans are in the `worktrees/plans-<topic>` worktree.
3. Group the changes so each commit holds one logical change.
4. Stage files by name. Never stage secrets or local settings such as `.claude/settings.local.json`.
5. Commit with `<type>(<optional scope>): <description>`. Keep it to one short line, as `AGENTS.md` says. Never add an AI co-author or "Generated with" line.
6. Confirm with `git log --oneline -5` and `git status`.

## Amending and history

- Do not push unless asked.
- Amending is allowed only for a commit that has not been pushed, as `create-plan` describes for rework found before the next item starts. Check with `git status` (ahead of its upstream) or `git branch -r --contains HEAD` (empty means not pushed).
- Never rewrite pushed history: no amend, rebase, reset or force-push of commits that are on a remote. Fix them with a new commit or `git revert`.
