---
name: land-on-dev
description: Merge a finished Atlas Learn branch into dev (or a patch fix into its release/* branch) and check the result. Use when asked to merge, land or integrate a feat/*, fix/*, docs/* or chore/* branch, to clean up after a merge, or to remove merged branches or worktrees.
---

# Land a branch on dev

Branch safety rules are in `AGENTS.md` ("Git and branches"); commit format in the `semantic-commit` skill. Only merge when the user asked for it. Before merging, `git diff --no-renames --diff-filter=A --name-only dev...<branch> -- '.*/skills/*' ':!.agents'` must print nothing: a skill added in an agent's own folder belongs in `.agents/skills` (move it there, then run `node scripts/link-skills.mjs` if the local link was replaced). `git ls-tree <branch> -- backlog` must print nothing too: `backlog/` never goes to `dev`. Critical work needs its independent review by a high-level agent (`model-levels`; a fresh one, never yourself) before merging (`AGENTS.md`).

A branch cut from `release/vM.m` for a patch (`release`) lands on that branch, not on `dev`: read `release/vM.m` for `dev` above and in steps 1 to 3, and merge in its worktree (`worktrees/release-vM.m`). It reaches `dev` when the patch is copied back; the plan gates and `sync-documentation` in step 4 wait for that. The fix branch itself can be cleaned up once merged (run `git branch -d` in the release worktree).

## 1. Know where you are

- `git worktree list` and `git branch --show-current`: find which checkout has `dev` (usually the main checkout at the repository root) and which worktree has the feature branch.
- In the feature worktree, `git status` must be clean and every commit made. Never commit to a branch that is already merged: look for its merge in `git log --merges --oneline dev` (`git branch --merged dev` also lists new branches with no commits yet). New work after a merge goes on a new branch.
- `git log --oneline dev..<branch>` shows what will land. Check it matches the plan's checklist.

## 2. Merge

In the checkout that has `dev`:

```sh
git merge --no-ff <branch> -m "feat: merge <what> into dev"
```

Always `--no-ff`, so the feature stays visible as one merge (see earlier merges with `git log --merges --oneline`). Add no AI attribution line. On a conflict, stop and show the user; do not resolve content conflicts by guessing. Only the version and changelog conflicts of copying a patch back have a set answer (`release`).

Every commit that would be pushed must be signed. After the merge, this must print nothing:

```sh
git rev-list dev --not --remotes | while read c; do git cat-file commit $c | sed '/^$/q' | grep -q '^gpgsig' || echo "unsigned: $c"; done
```

If it prints a commit, do not report the branch as landed: tell the user (see `semantic-commit`).

## 3. Run the full CI set on the merged result

The same commands as `.github/workflows/checks.yml`, on `dev` after the merge (`cargo audit` needs its tool: `docs/development.md`, "Code checks"):

```sh
cd apps/desktop && pnpm install --frozen-lockfile && pnpm format:check && pnpm lint && pnpm knip && pnpm check && pnpm test && pnpm build && cd ../..
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo audit
cd apps/desktop && pnpm audit && cd ../..
```

A green feature branch does not prove the merge is green. If anything fails, fix it on a new commit (not by rewriting the merge) and rerun all of it.

## 4. Afterwards

- Do not push unless the user asks. Pushing `dev` starts CI on GitHub. Never push `documentation`, `plans-*` or `backlog`.
- Update the plan's gates: in `worktrees/plans-<topic>/plans/<topic>.md`, tick the merge gate and commit `docs(plan): tick merge gate` there. If this was the last code branch of the plan and every item and gate except the digest is ticked, run the `digest-plan` skill (it archives the plan on `documentation` and removes the plan branch and worktree). Never merge a plan branch into `dev`. If there is no plan branch (for example in a fresh clone), say so and skip this.
- Run the `sync-documentation` skill, so `code/` on `documentation` equals the new `dev` and `backlog` contains it.
- After a branch is merged into `dev`, remove its worktree and delete the branch (`git worktree remove worktrees/feat-<topic>`, then `git branch -d <branch>`), only if the worktree is clean and unused: never one another agent is using or that has uncommitted work. Never delete a `release/*` branch, here or on GitHub, even when it looks merged; only its worktree may go, if clean and unused. Leave unmerged branches, `documentation`, `plans-*` and `backlog` (with its worktree) alone (plan branches and worktrees are removed by `digest-plan`, not here). A new branch with no commits of its own also looks merged: do not delete one that is still in use.
- Never rewrite pushed history: no rebase, reset or force-push of `dev`, `release/*` or any pushed branch. Undo with `git revert -m 1 <merge>` instead.

Report: the merge commit, the check results, and what was not done (push, cleanup).
