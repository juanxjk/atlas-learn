---
name: semantic-commit
description: Create git commits in semantic (Conventional Commits) format. Use whenever committing changes in this repository, on any branch or worktree.
---

# Semantic commit

## Format

Always use the [Conventional Commits](https://www.conventionalcommits.org) (semantic commit) format:

```
<type>(<optional scope>): <description>
```

- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- Write the description in the imperative, lowercase, with no final period.
- Mark breaking changes with `!` after the type or scope, and explain them in a `BREAKING CHANGE:` footer.
- Keep each commit to one logical change.
- Keep the message simple: one subject line of at most 70 characters, aiming for 60. A body is only for a `BREAKING CHANGE:` footer.
- No AI attribution (the rule is in `AGENTS.md`).

Example: `feat(core): validate multiple-choice questions`

## Steps

1. Check where you are: `git branch --show-current` and `git worktree list`. Commit on the branch the work belongs to, in its worktree (`AGENTS.md`, "Git and branches"). Never commit to `dev` or a `release/*` branch by accident, and never to a branch whose work is already merged into `dev` (look for its merge in `git log --merges --oneline dev`; a new branch with no commits yet also shows in `git branch --merged dev`, which is fine); start a new branch instead. Plan ticks go on the `plans-*` branch.
2. Check what changed with `git status` and `git diff`. Technical docs are in `docs/`, on the same branch as the code; plans are in the `worktrees/plans-<topic>` worktree.
3. Group the changes so each commit holds one logical change.
4. Stage files by name. Never stage secrets or any agent's local settings.
5. Commit with `<type>(<optional scope>): <description>`. Follow "Format" above. Never add an AI co-author or "Generated with" line.
6. Confirm with `git log --oneline -5` and `git status`.

## Amending and history

- Do not push unless asked.
- Never bypass commit signing (`--no-gpg-sign`, `commit.gpgsign=false`): the remote rejects unsigned commits. `git commit-tree` ignores `commit.gpgsign`, so always give it `-S`. If signing fails, stop and tell the user.
- Amending is allowed only for a commit that has not been pushed, as `create-plan` describes for rework found before the next item starts. Check with `git status` (ahead of its upstream) or `git branch -r --contains HEAD` (empty means not pushed).
- Never rewrite pushed history: no amend, rebase, reset or force-push of commits that are on a remote. Fix them with a new commit or `git revert`.
