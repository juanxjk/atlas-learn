## Summary

<!-- What changes and why, in 1-3 sentences. Link the issue: "Closes #123". -->

## Changes

<!-- One bullet per logical change. -->

-

## Type

<!-- Same types as commits. Keep one. -->

`feat` / `fix` / `docs` / `style` / `refactor` / `perf` / `test` / `build` / `ci` / `chore`

## How it was tested

<!-- Commands you ran and what you checked by hand. For interface changes, say what you saw in the running app. -->

## Checklist

- [ ] Branch is based on `dev` and the PR targets `dev` (for a patch release fix, its `release/*` branch)
- [ ] Commits follow [Conventional Commits](https://www.conventionalcommits.org), one logical change each
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] `pnpm format:check`, `pnpm lint`, `pnpm knip`, `pnpm check`, `pnpm test` and `pnpm build` pass (in `apps/desktop`)
- [ ] `CHANGELOG.md` updated under `[Unreleased]` (1-2 lines, for users), if users or contributors would notice
- [ ] `ROADMAP.md` ticked or extended, if a feature lands
- [ ] `README.md` updated, if there is something new for public users
- [ ] Import format changes: the prompts in `prompts/` and the docs are in step
- [ ] Released data or APIs: nothing released on `main` changes, or a tested migration comes with it (`AGENTS.md`)
- [ ] Behavior or design change: the technical docs in `docs/` are updated in this PR
- [ ] User-visible change: the help article is written in all three languages (`apps/desktop/src/lib/help/`)
- [ ] Critical work (runs code, secrets or network, user data, database schema) had a security and performance review
- [ ] No secrets, no personal data, no AI attribution lines in commits or this description

## Notes for the reviewer

<!-- Optional: risks, trade-offs, follow-ups, screenshots. Delete if empty. -->
