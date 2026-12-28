---
name: release
description: Release Atlas Learn to main, bump the version and build installers. Use when asked to release, tag or publish a version, merge dev into main, change the version number or its copies, or build the Linux, Windows or macOS installers.
---

# Release

How the version is stored and shown is in `docs/development.md` ("Version"). Released data and APIs must follow the compatibility rule in `AGENTS.md`.

## Always

- `VERSION` at the repository root is the only place the number is set: plain `M.m.p`, never a build id. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies, kept in step by `node scripts/version.mjs sync` and checked by `pnpm test`.
- Never write the commit into a tracked file. Bump only when releasing to `main`.
- A release reaches `main` only through a full pull request from `dev` (step 6): never merge or push to `main` directly. The only exception is creating `main` on GitHub before the first release (step 1).
- Every commit is signed (`semantic-commit`), and so is the tag.
- Agents never push, a branch or a tag: where a step pushes, the user does it.

## Checklist

In this order.

1. **Ready.**
   - The user has private vulnerability reporting enabled on GitHub (`SECURITY.md` relies on it): `gh api repos/{owner}/{repo}/private-vulnerability-reporting` shows `"enabled": true`.
   - Every commit to be released is signed, pushed ones included. This prints nothing: `git rev-list main..dev | while read c; do git cat-file commit $c | sed '/^$/q' | grep -q '^gpgsig' || echo "unsigned: $c"; done`
   - `main` is on GitHub. If it is not there yet (before the first release), the user pushes the existing local `main` once; this only creates the branch, with nothing to release on it.
2. **Help.** Every `Added` or `Changed` entry in `CHANGELOG.md` since the last tag (all of them before the first) maps to a help article or to an `n/a` in a plan; a user-facing entry cannot be `n/a`.
3. **Version and changelog**, on a `chore/release-vX.Y.Z` branch from `dev`.
   - `node scripts/version.mjs bump patch|minor|major|X.Y.Z`. Before 1.0 a breaking change bumps the minor, anything else the patch; either way released data is migrated. The first release keeps the number already in `VERSION`.
   - Rotate `[Unreleased]` in `CHANGELOG.md` and commit both as `chore: release vX.Y.Z`.
   - First release: also remove the "no release yet" wording in `README.md`, `SECURITY.md` and `CHANGELOG.md`.
   - First release: its changelog section has only `Added`, saying what the app does for users; no `Changed`, `Fixed` or other list, since nothing earlier was released.
4. **Release fixtures**, on the same branch, after the bump (a backup records the app version). Keep a backup made by the version being released, so later versions are tested against it: a folder backup in `crates/core/tests/backups/<version>/folder/` and a zip backup as `crates/archive/tests/backups/<version>/backup.zip`, with the same contents as the earlier ones (topics, a note with a highlight note, a card with a review, a question, an exam, a learned mark, one file under `files/`), made by the release code with made-up content only.
   - Never remake the fixture of a released version. One already there for a version not tagged yet is remade if storage or backup code changed since it was made.
   - If the schema or the app database changed, add a frozen copy beside `crates/core/tests/fixtures/schema_v4.sql` and a migration test that starts from the old one (`change-database-schema`).
5. **Land** the branch on `dev` (`land-on-dev`). The user pushes `dev`.
6. **Pull request** from `dev` to `main` (the one PR that starts from `dev`), when the user asks.
   - Fill in the whole template (`create-pr`), with these differences: the base is `main` (`gh pr create --base main --head dev`), the range is `origin/main..dev`, `dev` is not rebased, and the box saying the PR targets `dev` stays unticked, with the reason in the notes. The `CHANGELOG.md` box refers to the new version's section.
   - Wait for the checks. A fix lands on `dev` first (then check step 4 again); nothing unrelated lands while the PR is open.
   - The user merges it with a merge commit, not squash or rebase.
7. **Tag** the merge commit on `main`: after `git fetch origin`, `git tag -s vX.Y.Z -m vX.Y.Z origin/main`, then `git tag -v vX.Y.Z`. The user pushes the tag.
8. **Build** the installers on the tag (below) and check that the artifact names have no `+<commit>`.
9. **GitHub release** for the tag, made by the user: attach every installer and every `SHA256SUMS-<system>.txt`.

## Installers

Installers for Linux, Windows and macOS are built by hand with the `build` workflow on GitHub (Actions > build > Run workflow). For a release, pick the tag `vX.Y.Z` under **Use workflow from** (the form preselects `dev`), so the version is plain; any other commit builds `M.m.p+<commit>`. They are unsigned.
