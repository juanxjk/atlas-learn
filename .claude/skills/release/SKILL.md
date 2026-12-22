---
name: release
description: Release Atlas Learn to main, bump the version and build installers. Use when asked to release, tag or publish a version, merge dev into main, change the version number or its copies, or build the Linux, Windows or macOS installers.
---

# Release

Only release when the user asked for it. How the version is stored and shown is in `docs/development.md` ("Version"). Released data and APIs must follow the compatibility rule in `AGENTS.md`.

## Version

- `VERSION` at the repository root is the only place the number is set: plain `M.m.p`, never a build id. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies, kept in step by `node scripts/version.mjs sync` and checked by `pnpm test`.
- Never write the commit into a tracked file.

## Before

Every `Added` or `Changed` entry in `CHANGELOG.md` since the last tag maps to a help article or to an `n/a` in a plan; a user-facing entry cannot be `n/a`.

## Bump and tag

Bump only when releasing to `main`: `node scripts/version.mjs bump patch|minor|major|X.Y.Z`, commit as `chore: release vX.Y.Z` together with rotating `[Unreleased]` in `CHANGELOG.md`, then tag `vX.Y.Z` on `main`. Before 1.0 a breaking change bumps the minor, anything else the patch; either way released data is migrated.

## Installers

Installers for Linux, Windows and macOS are built by hand with the `build` workflow on GitHub (Actions > build > Run workflow). They are unsigned.
