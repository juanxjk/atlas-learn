---
name: land-on-dev
description: Merge a finished Atlas Learn feature branch into dev and check the result. Use when asked to merge, land or integrate a feat/* or fix/* branch into dev, or to clean up after a merge.
---

# Land a branch on dev

Branch and worktree rules are in `AGENTS.md`; commit format in the `semantic-commit` skill. Only merge when the user asked for it.

## 1. Know where you are

- `git worktree list` and `git branch --show-current`: find which checkout has `dev` (usually the main checkout at the repository root) and which worktree has the feature branch.
- In the feature worktree, `git status` must be clean and every commit made. Never commit to a branch that is already merged: look for its merge in `git log --merges --oneline dev` (`git branch --merged dev` also lists new branches with no commits yet). New work after a merge goes on a new branch.
- `git log --oneline dev..<branch>` shows what will land. Check it matches the plan's checklist.

## 2. Merge

In the checkout that has `dev`:

```sh
git merge --no-ff <branch> -m "feat: merge <what> into dev"
```

Always `--no-ff`, so the feature stays visible as one merge (see earlier merges with `git log --merges --oneline`). Add no AI attribution line. On a conflict, stop and show the user; do not resolve content conflicts by guessing.

## 3. Run the full CI set on the merged result

The same commands as `.github/workflows/checks.yml`, on `dev` after the merge:

```sh
cd apps/desktop && pnpm install --frozen-lockfile && pnpm check && pnpm test && pnpm build && cd ../..
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

A green feature branch does not prove the merge is green. If anything fails, fix it on a new commit (not by rewriting the merge) and rerun all of it.

## 4. Afterwards

- Do not push unless the user asks. Pushing `dev` starts CI on GitHub. Never push `documentation` or `plans-*`.
- Update the plan's gates: in `worktrees/plans-<topic>/plan.md`, tick the merge gate and commit `docs(plan): tick merge gate` there. If every item and gate is now ticked, the plan is completed: merge `plans-<topic>` into `documentation` from `worktrees/documentation` (`git merge --no-ff plans-<topic>`). Never merge it into `dev`. If there is no plan branch (for example in a fresh clone), say so and skip this.
- Offer to remove merged worktrees (`git worktree remove worktrees/feat-<topic>`, then `git branch -d <branch>`). Ask first; never remove one another agent is using or that has uncommitted work.
- Never rewrite pushed history: no rebase, reset or force-push of `dev` or any pushed branch. Undo with `git revert -m 1 <merge>` instead.

Report: the merge commit, the check results, and what was not done (push, cleanup).
