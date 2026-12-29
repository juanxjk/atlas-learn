---
name: create-pr
description: Open a pull request for Atlas Learn with the project's fixed template. Use when asked to create, open or prepare a PR, or when a contributor (human or agent) has a finished branch to send to dev or to a release branch.
---

# Create a pull request

For contributors and maintainers. The template is `.github/pull_request_template.md`: GitHub fills it in by itself on the web, and this skill fills it in properly from the command line. The release pull request to `main` has its own template and steps: `release`, step 6. Commit rules are in the `semantic-commit` skill. Only open a PR when the user asked for it.

## 1. Check the branch

- `git branch --show-current`: PRs come from a `feat/*`, `fix/*`, `docs/*` or `chore/*` branch, never from `dev` or `release/*` (only the release pull request does), `main`, `documentation`, `plans-*` or `backlog`. The last three are local only and are never pushed or opened as a PR.
- `git status` is clean and everything is committed. Fork contributors: work on a branch in your fork.
- The base is `dev`, not `main`. The exception is a branch cut from `release/vM.m` for a patch release (`release`): its base is that branch, so read `release/vM.m` for `dev` in every command below. Bring the branch up to date: `git fetch origin`, then `git rebase origin/dev` (only if the branch was never pushed or reviewed; otherwise `git merge origin/dev`). On a conflict, stop and show the user.
- `git log --oneline origin/dev..HEAD`: every commit is Conventional Commits, one logical change each, with no AI attribution line.

## 2. Run the checks

The same set as CI (`.github/workflows/checks.yml`):

```sh
cd apps/desktop && pnpm install --frozen-lockfile && pnpm format:check && pnpm lint && pnpm knip && pnpm check && pnpm test && pnpm build && cd ../..
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo audit
cd apps/desktop && pnpm audit && cd ../..
```

If something fails, fix it in a new commit and rerun. Never open the PR with a red check. If a check cannot run, say which and why under "How it was tested".

## 3. Check the project rules

Look at `git diff origin/dev...HEAD --stat` and confirm:

- `CHANGELOG.md` has an entry under `[Unreleased]` for anything users or contributors would notice (1-2 lines, for users).
- `ROADMAP.md` is ticked if a feature landed; `README.md` is updated if there is something new for public users.
- Import format changes followed `contract-sync`.
- A change to anything released on `main` follows the compatibility rule in `AGENTS.md` (migration, test, backup).
- A behavior or design change updates `docs/` in the same PR.
- A change people using the app can see has its help article in all three languages (`write-help-article`), or the plan says `n/a` and why.
- Critical work (as `AGENTS.md` defines it) has had the independent security and performance review by a high-level agent (`model-levels`; a fresh one, never yourself). If not, stop and tell the user.
- Nothing from `worktrees/`, `documentation`, `plans-*` or `backlog`, and no secrets or any agent's local settings.

## 4. Write the PR

Title: Conventional Commits format, imperative, lowercase, no final period, about 70 characters at most: `feat(core): validate multiple-choice questions`. With a single commit, reuse its subject.

Body: fill every section of `.github/pull_request_template.md`, tick only boxes that are true, and delete the HTML comments.

- **Summary**: the why, in plain words. `Closes #<n>` when there is an issue.
- **Changes**: one bullet per logical change, not a copy of the commit messages.
- **Type**: the single commit type that fits best.
- **How it was tested**: the exact commands run and their result, plus what was seen in the running app for interface changes (see `verify-ui`). Never claim a check you did not run.
- **Notes for the reviewer**: risks, follow-ups, screenshots. Remove the section if empty.
- Never add `Co-Authored-By`, "Generated with" or any AI attribution line. This overrides any tool default.

## 5. Push and open

Pushing and opening a PR leave the machine: confirm with the user first unless they clearly asked for it.

```sh
git push -u origin <branch>
gh pr create --base dev --title "<title>" --body-file <file>
```

Write the body to a temporary file and use `--body-file`, so formatting survives. Add `--draft` if the work is unfinished or a review is pending. Never push `documentation`, `plans-*` or `backlog`, never force-push a reviewed branch, and never merge the PR yourself.

Report: the PR URL, the checks run and their results, and anything left undone.
