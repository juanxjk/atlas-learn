<!-- For release pull requests only: `dev` or `release/vM.m` into `main`. How to fill it in: .agents/skills/release/SKILL.md, step 6. Tick only what you checked, and explain an empty box in the notes. Title: "chore: release vX.Y.Z".
This pull request is public release documentation and nothing else: no private or personal information, no details of anyone's machine, no internal working notes (who approved what, local files, agent activity, flaky test runs). -->

## Release

<!-- The version, what kind of release it is (first, minor or patch) and the branch it comes from, in 1-3 sentences for users. -->

## Highlights

<!-- 3 to 6 bullets. The full list is the version's section in CHANGELOG.md. -->

-

## Before merging

**Version and changelog**

- [ ] `VERSION` has the new number and `node scripts/version.mjs check` passes
- [ ] `CHANGELOG.md` has a dated section for this version, and nothing in it is missing or not in this release
- [ ] Every commit is signed, and every earlier patch is included

**Data from released versions**

- [ ] Data from every released version still opens, with a tested migration for each change to a schema or format (or this is the first release)
- [ ] The backups made by this version are in the repository as test data, and those of released versions are unchanged

**Checks and installers**

- [ ] All checks pass on the latest commit: Linux, Windows, macOS and the dependency audit
- [ ] The `build` workflow made the installers for all three systems from the latest commit
- [ ] Linux: installed, opened and used
- [ ] Windows: installed, opened and used
- [ ] macOS: installed, opened and used
- [ ] `gh attestation verify` passes on an installer from that run (`--source-ref` set to the branch it ran on)

**By hand**

- [ ] The main features and everything new were tried in the app, on made-up data
- [ ] Every new or changed feature has its help article, in all three languages
- [ ] `pnpm licenses:gen` changes nothing, and new dependencies and assets have allowed licenses
- [ ] `README.md` and `SECURITY.md` are right for this version, and private vulnerability reporting is on

## What was tested

<!-- Only what a public reader needs: the commit, the system names (Linux, Windows, macOS), what was tried by hand and what was not tested. No exact system versions or hardware of anyone's own machine. -->

## Known problems and notes

<!-- Only what a public reader needs: known problems users will meet, the reason for each empty box, and risks of this release for them. -->

## Merging and after

1. Merge with a **merge commit**, not squash or rebase.
2. Tag the merge commit `vX.Y.Z`, signed, and push the tag.
3. Run the `build` workflow on the tag.
4. Check every installer from that run with `gh attestation verify` (the command in `.github/RELEASE_NOTES_TEMPLATE.md`).
5. Publish the GitHub release for the tag, with those installers, every `SHA256SUMS` file and notes written from `.github/RELEASE_NOTES_TEMPLATE.md`.
6. For a patch from a `release/*` branch, merge the tag back into `dev`.
