---
name: release
description: Release Atlas Learn to main, bump the version and build installers. Use when asked to release, tag or publish a version, make a patch or hotfix release, create or use a release/* branch, merge dev into main, change the version number or its copies, or build the Linux, Windows or macOS installers.
---

# Release

How the version is stored and shown is in `docs/development.md` ("Version"). Released data and APIs must follow the compatibility rule in `AGENTS.md`.

## Always

- `VERSION` at the repository root is the only place the number is set: plain `M.m.p`, never a build id. `Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json` and `tauri.conf.json` are copies, kept in step by `node scripts/version.mjs sync` and checked by `pnpm test`.
- Never write the commit into a tracked file. Bump only when releasing.
- A release reaches `main` only through a release pull request (step 6), from `dev` or from a release branch: never merge or push to `main` directly. The only exception is creating `main` on GitHub before the first release (step 1).
- Every commit is signed (`semantic-commit`), and so is the tag.
- Agents never push, a branch or a tag: where a step pushes, the user does it.
- One release at a time. If a patch is needed while a release PR from `dev` is open, ask the user which goes first.

## Which branch to release from

The deciding test: **does `dev` hold work for the next minor?**

- **No:** release from `dev`, a patch such as `v0.1.1` too.
- **Yes:** the next minor (`v0.2.0`) is released from `dev`; a patch goes from `release/vM.m` (`release/v0.1`), see "Patch from a release branch".

To check, look at what `dev` has since the last release (here `v0.1.0`); work on unmerged branches does not count. The answer is yes if any of these shows a new feature, a breaking change or a changed schema or format:

- `git log --oneline --no-merges v0.1.0..dev`: `feat` commits, or `!` after the type.
- `[Unreleased]` in `CHANGELOG.md` on `dev`: `Added` entries.
- `git diff v0.1.0 dev -- ROADMAP.md`: boxes ticked under the next minor.
- `git diff --stat v0.1.0 dev -- crates/core/migrations crates/core/src/db.rs crates/core/src/app_db.rs crates/core/src/format.rs crates/core/src/profiles/app_db.rs crates/core/src/content/format.rs`: open what is listed. The last two are where `app_db.rs` and `format.rs` are since 0.1.1; with both places named, git shows a move as a move.

Fixes, docs, tests and internal work are not next-minor work. If it is not clear, ask the user.

## Checklist

In this order. It is written for a release from `dev`; "Patch from a release branch" says what differs there.

1. **Ready.**
   - The user has private vulnerability reporting enabled on GitHub (`SECURITY.md` relies on it): `gh api repos/{owner}/{repo}/private-vulnerability-reporting` shows `"enabled": true`.
   - Every commit to be released is signed, pushed ones included. This prints nothing: `git rev-list main..dev | while read c; do git cat-file commit $c | sed '/^$/q' | grep -q '^gpgsig' || echo "unsigned: $c"; done`
   - Every earlier patch is back in `dev`. After `git fetch origin`, this prints nothing: `git log --oneline --no-merges dev..origin/main`. If it prints a commit, do "Copy it back to `dev`" first. For a release from `dev`, run it for each `release/*` branch too: a fix there with no tag yet would be missing from this release, so ask the user whether that patch goes first.
   - `main` is on GitHub. If it is not there yet (before the first release), the user pushes the existing local `main` once; this only creates the branch, with nothing to release on it.
2. **Help.** Every `Added` or `Changed` entry in `CHANGELOG.md` since the last tag (all of them before the first) maps to a help article or to an `n/a` in a plan; a user-facing entry cannot be `n/a`.
3. **Version and changelog**, on a `chore/release-vX.Y.Z` branch from `dev`.
   - `node scripts/version.mjs bump patch|minor|major|X.Y.Z`. Before 1.0 next-minor work (above) bumps the minor, anything else the patch; either way released data is migrated. The first release keeps the number already in `VERSION`.
   - Rotate `[Unreleased]` in `CHANGELOG.md` and commit both as `chore: release vX.Y.Z`.
   - First release: also remove the "no release yet" wording in `README.md`, `SECURITY.md` and `CHANGELOG.md`.
   - First release: its changelog section has only `Added`, saying what the app does for users; no `Changed`, `Fixed` or other list, since nothing earlier was released.
4. **Release fixtures**, on the same branch, after the bump (a backup records the app version). Keep a backup made by the version being released, so later versions are tested against it: a folder backup in `crates/core/tests/backups/<version>/folder/` and a zip backup as `crates/archive/tests/backups/<version>/backup.zip`, with the same contents as the earlier ones (topics, a note with a highlight note, a card with a review, a question, an exam, a learned mark, one file under `files/`), made by the release code with made-up content only.
   - Never remake the fixture of a released version. One already there for a version not tagged yet is remade if storage or backup code changed since it was made.
   - If the schema or the app database changed, add a frozen copy beside `crates/core/tests/fixtures/schema_v4.sql` and a migration test that starts from the old one (`change-database-schema`).
5. **Land** the branch on `dev` (`land-on-dev`). The user pushes `dev`.
6. **Pull request** from `dev` to `main` (the one PR that starts from `dev`), when the user asks.
   - It has its own template, `.github/PULL_REQUEST_TEMPLATE/release.md`; the normal one is not used. Copy it from `dev` to a temporary file (`git show dev:.github/PULL_REQUEST_TEMPLATE/release.md`), fill in every section and delete the HTML comments. Tick only what you checked, and give the reason for each empty box in the notes.
   - The release pull request is public release documentation and nothing else: no private or personal information, no details of anyone's machine (name systems only as Linux, Windows and macOS, never exact versions or hardware), and no internal working notes (who approved what, local files, agent activity, flaky test runs). "What was tested" and "Known problems and notes" say only what a public reader needs.
   - From `create-pr`, follow only its checks (step 2, on `dev`) and its rules for the title and AI attribution. The range is `origin/main..dev`, and `dev` is not rebased.
   - Open it, once the user has pushed `dev`: `gh pr create --base main --head dev --title "chore: release vX.Y.Z" --body-file <file>`. On the web, GitHub fills in the release template only from this address: `https://github.com/juanxjk/atlas-learn/compare/main...dev?quick_pull=1&template=release.md`.
   - Wait for the checks. A fix lands on `dev` first (then check step 4 again); nothing unrelated lands while the PR is open.
   - Try the installers before the merge: the user runs the `build` workflow on `dev` (their version ends in `+<commit>`: `Atlas Learn Dev`, with its own data, installed beside the released app), then installs and opens the app on each system, and checks one installer's attestation ("Installers" below, with `--source-ref refs/heads/dev`). The ones to publish are built again in step 8.
   - Update the description as boxes become true (`gh pr edit <n> --body-file <file>`, when the user asks). After any new commit on `dev`, untick the checks box until they pass again; untick the installer boxes too if the commit changes anything that ships in the app or how it is built.
   - The user merges it with a merge commit, not squash or rebase.
7. **Tag** the merge commit on `main`: after `git fetch origin`, `git tag -s vX.Y.Z -m vX.Y.Z origin/main`, then `git tag -v vX.Y.Z`. The user pushes the tag.
8. **Build** the installers on the tag (below) and check that the artifact names have no `+<commit>` and say `Atlas.Learn`, not `Atlas.Learn.Dev`: only those use the released identifier and folders (`docs/development.md`, "Released and development builds"). Check that the run has only the three installer artifacts, one per system, that its attestation (linked on the run's summary page) lists only the five installers (`.deb`, `.rpm`, `.msi`, `-setup.exe`, `.dmg`), and check the attestation of every installer to be published ("Installers" below).
9. **GitHub release** for the tag: a draft first, which the user reviews and publishes.
   - Write the notes from the template, `.github/RELEASE_NOTES_TEMPLATE.md`: copy it from `dev` (`git show dev:.github/RELEASE_NOTES_TEMPLATE.md`) to `worktrees/RELEASE-NOTES-X.Y.Z.md`, which stays local. Fill it in from the version's section in `CHANGELOG.md`, keep only the parts for this kind of release (first, minor or patch) and delete the comments. It is public text, with the same limits as the release pull request (step 6).
   - Check it: `grep -nE '<!--|X\.Y\.Z|\{\{' worktrees/RELEASE-NOTES-X.Y.Z.md` prints nothing, file names are those of the attached files, and links and install steps are right for the tag. From 0.1.1, keep the part on checking who built the installers; its command is the one under "Installers" below.
   - Create the draft only when the user asks, with every installer and every `SHA256SUMS-<system>.txt`, the same files that were checked in step 8: `gh release create vX.Y.Z --draft --verify-tag --title "Atlas Learn X.Y.Z" --notes-file worktrees/RELEASE-NOTES-X.Y.Z.md <files>`. Never publish it. To change the text later, edit the local file first, then `gh release edit vX.Y.Z --notes-file <file>`, when the user asks.
10. **Roadmap**, once the user has published the GitHub release, on a `docs/*` branch from `dev` (`land-on-dev`). In `ROADMAP.md`, remove the completed items the release contains: those ticked in `git show vX.Y.Z:ROADMAP.md` and recorded in `CHANGELOG.md`. Keep boxes ticked for work not released yet, and any box that is not truly done, such as a download nobody has tried. Drop sections left empty and keep the file short and non-technical.

## Patch from a release branch

`release/vM.m` is a public, long-lived branch for the patches of one minor. Follow the skills as they are on `dev`: the copies on the release branch are as old as its tag.

1. **Branch.** Ask the user before creating one, and only when the first patch needs it: `git branch release/v0.1 v0.1.0`, from the newest tag of that minor. Its worktree is `worktrees/release-v0.1`. If the branch exists, first bring it up to that tag there: `git merge --ff-only v0.1.1`.
2. **Fixes.** Each on its own branch: `git worktree add -b fix/<topic> worktrees/fix-<topic> release/v0.1`. Land it on the release branch with `land-on-dev`, or with a PR based on it (`create-pr`). Copy a fix that is already on `dev` with `git cherry-pick -x <commit>`. Changelog entries go under `[Unreleased]`, as always. Nothing but fixes lands here. If the branch's `build.yml` has no `attest` job, bring that job over first.
3. **Release.** Follow the checklist with `release/v0.1` in place of `dev`, except in step 1's check that earlier patches are back in `dev`, which stays as written. So `chore/release-vX.Y.Z` (bump, changelog, new fixtures) starts from it and lands on it, and the release PR has `--head release/v0.1` (on the web, `compare/main...release/v0.1`), with the template as it is on `dev`. The user pushes the branch, merges the PR and keeps the branch.
4. **Copy it back to `dev`** right after the tag, so no fix is lost and the next PR from `dev` does not conflict. Merge the tag instead of picking commits: on a `chore/merge-vX.Y.Z` branch from `dev`, `git merge --no-ff vX.Y.Z -m "chore: merge vX.Y.Z into dev"`, then `land-on-dev`. Conflicts to expect:
   - `VERSION` and its copies: keep the higher number in `VERSION` and `dev`'s side of the copies, then run `node scripts/version.mjs sync`. If the patch updated a dependency, update it again here.
   - `CHANGELOG.md`: keep both sides. `[Unreleased]` stays first, without the entries the patch already lists; released sections follow, highest version first.
   - Anything else: stop and show the user. If `dev` no longer has the broken code its side can stay, once you checked that the bug is gone there.

**Data and formats.** A patch from a release branch changes nothing the compatibility rule in `AGENTS.md` covers (schema, stored JSON, import format, MCP tools and the rest). `dev` may already use the next schema number for another shape, and two shapes with one number damage data. If a fix cannot do without such a change, stop and ask the user: the patch then takes the next number with its own migration, and the unreleased migrations on `dev` are renumbered to start from it.

**An older minor**, when `main` already has a newer one (`git show origin/main:VERSION`), is not patched by default: only the latest release gets fixes (`SECURITY.md`). If the user asks for it anyway:

- `main` never goes back, so there is no PR to `main`. The release PR, with the same template, goes from `chore/release-vX.Y.Z` to `release/vM.m` (say so in its first section), and step 7 tags its merge commit there (`origin/release/vM.m`).
- Release the fix for the latest version first, so updating never brings the bug back.
- No data or format change at all: the newer release could not read it.
- The user leaves "Set as the latest release" off on GitHub. Copy the patch back to `dev` as above.

## Installers

Installers for Linux, Windows and macOS are built by hand with the `build` workflow on GitHub (Actions > build > Run workflow). For a release, pick the tag `vX.Y.Z` under **Use workflow from** (the form preselects `dev`), so the version is plain; any other commit builds `M.m.p+<commit>`. They are unsigned.

From 0.1.1, the workflow also attests each installer. Verify each downloaded file with GitHub CLI 2.102.0 or newer (needs `gh auth login`). Check the exit code, as a success can print nothing when the output is not a terminal; a release is not published if one fails:

```sh
gh attestation verify <file> --repo juanxjk/atlas-learn --signer-workflow juanxjk/atlas-learn/.github/workflows/build.yml --source-ref refs/tags/vX.Y.Z
```
