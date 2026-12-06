# Agent instructions

## Project

Atlas Learn is an open-source, local-first desktop app for studying with notes, quick cards and multiple-choice questions. It is in the design stage: there is no code yet.

Planned stack: Rust, Tauri, SQLite and an MCP server for AI agents.

## Branches and documentation

- All worktrees live in `worktrees/` at the repository root, which is gitignored. Never create one elsewhere or commit that folder. Do not run `git clean -x` with `-ff`, which would delete them.
- `dev` holds the code.
- `documentation` is a separate (orphan) branch for technical plans and notes, checked out as a worktree in `worktrees/documentation`. Read it before designing or building anything.
- `documentation` is local only for now. Never push it, including through `git push --all` or `--mirror`, and do not point public files such as `README.md` to it.
- A fresh clone will not have it. If so, carry on without it and say that it is missing.
- If the branch exists but the worktree is missing: `git worktree add worktrees/documentation documentation`
- `README.md` on `dev` only presents the project. Keep it short and non-technical; technical material goes on `documentation`.

## Plans

- Write a plan and get it approved before starting implementation work.
- Every plan has its own orphan branch named `plans-<topic>`, checked out in `worktrees/plans-<topic>`: `git worktree add --orphan -b plans-<topic> worktrees/plans-<topic>`
- Plan branches contain only `.md` files.
- Plan branches are local only. Never push them.

## Project rules

- User data stays on the user's machine. Require no account or remote server.
- The app calls no AI provider. Agents connect to it.
- All content, from any source, passes the same validation.
- When behavior or design changes, update the documentation branch too.

## Commits

Always use the [Conventional Commits](https://www.conventionalcommits.org) (semantic commit) format:

```
<type>(<optional scope>): <description>
```

- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- Write the description in the imperative, lowercase, with no final period.
- Mark breaking changes with `!` after the type or scope, and explain them in a `BREAKING CHANGE:` footer.
- Keep each commit to one logical change.

Example: `feat(core): validate multiple-choice questions`

The `semantic-commit` skill in `.claude/skills/` walks through the steps.
