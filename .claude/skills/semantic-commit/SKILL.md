---
name: semantic-commit
description: Create git commits in semantic (Conventional Commits) format. Use whenever committing changes in this repository, on any branch or worktree.
---

# Semantic commit

The commit rules are in the "Commits" section of `AGENTS.md` at the repository root. Read it and follow it.

## Steps

1. Check what changed with `git status` and `git diff`. For technical docs, check the `worktrees/documentation` worktree too.
2. Group the changes so each commit holds one logical change.
3. Stage files by name. Never stage secrets or local settings such as `.claude/settings.local.json`.
4. Commit with `<type>(<optional scope>): <description>`. Add a body when the reason is not obvious.
5. Confirm with `git log --oneline -5` and `git status`.

Do not push or rewrite history unless asked.
