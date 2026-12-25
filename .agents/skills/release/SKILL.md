---
name: release
description: Release Atlas Learn to main, bump the version and build installers. Use when asked to release, tag or publish a version, merge dev into main, change the version number or its copies, or build the Linux, Windows or macOS installers.
---

# Release

How the version is stored and shown is in `docs/development.md` ("Version"). Released data and APIs must follow the compatibility rule in `AGENTS.md`.

## Version

- `VERSION` at the repository root is the only place the number is set: plain `M.m.p`, never a build id. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies, kept in step by `node scripts/version.mjs sync` and checked by `pnpm test`.
- Never write the commit into a tracked file.

## Before

Every `Added` or `Changed` entry in `CHANGELOG.md` since the last tag maps to a help article or to an `n/a` in a plan; a user-facing entry cannot be `n/a`.

## Release pull request

Every official release reaches `main` through a full pull request from `dev` (the one PR that starts from `dev`): never merge or push to `main` directly. Fill in the whole template (`create-pr`), wait for the checks, and have the user merge it with a merge commit, not squash or rebase. Tag the merged commit on `main`.

## Bump and tag

Bump only when releasing to `main`: `node scripts/version.mjs bump patch|minor|major|X.Y.Z`, commit as `chore: release vX.Y.Z` together with rotating `[Unreleased]` in `CHANGELOG.md`, then tag `vX.Y.Z` on `main`. Before 1.0 a breaking change bumps the minor, anything else the patch; either way released data is migrated.

## Release fixtures

Before the tag, keep a backup made by the version being released, so later versions are tested against it: a folder backup in `crates/core/tests/backups/<version>/folder/` and a zip backup as `crates/archive/tests/backups/<version>/backup.zip`, with the same contents as the earlier ones (topics, a note with a highlight note, a card with a review, a question, an exam, a learned mark, one file under `files/`), made by the release code with made-up content only. Never remake an older one. If the schema or the app database changed, add a frozen copy beside `crates/core/tests/fixtures/schema_v4.sql` and a migration test that starts from the old one (`change-database-schema`).

## Installers

Installers for Linux, Windows and macOS are built by hand with the `build` workflow on GitHub (Actions > build > Run workflow). For a release, pick the tag `vX.Y.Z` under **Use workflow from** (the form preselects `dev`) and check that the artifact names have no `+<commit>`. They are unsigned. Attach every installer and its `SHA256SUMS-<system>.txt` to the GitHub release.
