<!-- Text of a GitHub release. GitHub does not fill it in by itself: copy this file, as the release skill says (.agents/skills/release/SKILL.md, step 9).

How to fill it in:
- Each comment says which releases its part is for: first, minor (v0.2.0) or patch (v0.1.1). Delete the parts that do not apply, and every comment.
- Replace X.Y.Z with the version, and every {{...}}. Keep each paragraph and list item on one line: GitHub can show a line break inside one.
- Write for people who use the app, not developers: what they can do now or what works again, in plain words. No commit messages, file names of the code or internal terms.
- Public text only: no private information, no details of anyone's machine (name systems only as Linux, Windows and macOS, and the oldest Linux versions supported), no internal notes.
- Say only what is true for this version. Check the steps against README.md at its tag. -->

<!-- FIRST release: what the app is, and that it is a beta. -->
Atlas Learn is a free, open-source desktop app for studying with notes, quick cards and multiple-choice questions. Your study material stays on your computer, with no account.

This is the first release, and it is a **beta**: expect bugs. Your data is kept: each new release migrates data from older released versions. Still, keep a backup (**Manage profiles**, then **Back up…**).

<!-- MINOR: one or two sentences on what this version brings. -->
Atlas Learn X.Y.Z brings {{the one or two main things, in plain words}}. It is a **beta**: expect bugs, and keep a backup.

<!-- PATCH: what it fixes and who should update. For a security fix, say so first and ask everyone to update. -->
Atlas Learn X.Y.Z fixes {{the main problem}}. {{Who should update, such as "Everyone using 0.1.0 should update."}}

<!-- All. Patch and minor: also link [Before you update](#before-you-update). Keep only links to parts that are here. -->
**[Download](#download)** · **[Install](#install)** · **[Known problems](#known-problems)**

## Highlights

<!-- First and minor: 3 to 6 bullets, the most useful first. Patch: delete. A screenshot is welcome, with made-up content only. -->

- **{{What you can do}}:** {{why it helps, in one sentence}}.

## Fixes

<!-- Minor and patch: what people would have noticed, one line each. First: delete. -->

- {{What went wrong, and that it works now}}.

<!-- All. -->
The full list is in the [changelog](https://github.com/juanxjk/atlas-learn/blob/vX.Y.Z/CHANGELOG.md).

## Before you update

<!-- Minor and patch. First: delete. Put anything people must do, or that was removed or works differently, at the top. -->

1. Back up each profile: **Manage profiles**, then **Back up…**.
2. Close Atlas Learn.
3. Install the new version over the old one, as below. Your profiles stay where they are. <!-- Try this on each system before publishing, and correct it if needed. -->

<!-- Keep one of the two. The second when the schema, the app database or another stored format changed: try going back too, as an older version also refuses a newer list of profiles. -->
Your data: nothing changes in how this version stores it.

Your data: this version updates how it is stored, the first time you open each profile. {{What changes for people, if anything.}} Older versions cannot open an updated profile. To go back, install the older version and restore the backup you made.

## Download

Pick the file for your system under **Assets**, at the end of this page:

<!-- All. Use the exact names of the attached files. -->

| Your system | File |
| --- | --- |
| macOS, Apple silicon or Intel | `Atlas.Learn_X.Y.Z_universal.dmg` |
| Windows, 64-bit Intel or AMD | `Atlas.Learn_X.Y.Z_x64-setup.exe` (or the `.msi`, if you prefer that kind) |
| Ubuntu 22.04, Debian 12 or newer, 64-bit Intel or AMD | `Atlas.Learn_X.Y.Z_amd64.deb` |
| Linux with `.rpm` packages, 64-bit Intel or AMD | `Atlas.Learn-X.Y.Z-1.x86_64.rpm` |

Download the installers only from this page.

## Check your download

<!-- All. -->

Download the `SHA256SUMS` file for your system into the same folder as the installer. Open a terminal in that folder and run:

- **macOS:** `shasum -a 256 -c --ignore-missing SHA256SUMS-macos.txt`
- **Linux:** `sha256sum -c --ignore-missing SHA256SUMS-linux.txt`
- **Windows (PowerShell):** `Get-FileHash Atlas.Learn_X.Y.Z_x64-setup.exe`, then compare the result with the line for that file in `SHA256SUMS-windows.txt`. Capital or small letters do not matter.

On macOS and Linux, the line for your file must end in `OK`. If it does not, or the values differ, delete the file and download it again.

This shows that the download is complete and matches the list. It does not prove who made it.

<!-- From 0.1.1, and only if the installers were attested: 0.1.0 has checksums only. -->
**Check who built it (optional).** With [GitHub CLI](https://cli.github.com) 2.102.0 or newer (older versions have security flaws in this command), signed in to any GitHub account (`gh auth login`), run this on one line, with the name of your file:

```sh
gh attestation verify <file> --repo juanxjk/atlas-learn --signer-workflow juanxjk/atlas-learn/.github/workflows/build.yml --source-ref refs/tags/vX.Y.Z
```

It must report that verification succeeded: this project's build workflow made the file from this release. It does not show that the app is free of faults, and your system still warns you.

## Install

<!-- All, while the installers are unsigned. -->

The installers are not signed with a developer certificate, so your system warns you. Only continue with a file from this page, after checking it.

- **macOS:** open the `.dmg`, drag Atlas Learn to Applications and open it once. After the warning, go to System Settings, Privacy & Security, and choose **Open Anyway**.
- **Windows:** open the installer. On "Windows protected your PC", choose **More info**, then **Run anyway**. Smart App Control and some work computers block unsigned apps and show no such button.
- **Linux:** in the folder with the file, run `sudo apt install ./Atlas.Learn_X.Y.Z_amd64.deb` or `sudo dnf install ./Atlas.Learn-X.Y.Z-1.x86_64.rpm`.

## Known problems

<!-- All. Problems people will meet, with a way around each, and the systems the app was not tried on. If there are none, write "None that we know of." -->

- {{The problem, and what to do meanwhile}}.

## Good to know

<!-- First, and any release that changes one of these. Otherwise delete. -->

- **What goes online:** the app never sends your notes. Titles and pictures of videos in your notes load from the video's site; you can turn this off in Settings, Privacy. An AI agent you connect may send what it reads to its own service.
- **Code:** scripts run only when you ask, with limits, but this is not a full sandbox. Only run code you understand.
- **Privacy on your computer:** profiles have no passwords, and backups are not encrypted.

## Help and feedback

<!-- All. To thank someone, ask them first: an @name notifies them and lists them as a contributor. -->

- Help inside the app explains how to use it.
- Found a bug or have an idea? [Open an issue](https://github.com/juanxjk/atlas-learn/issues/new/choose).
- Report security problems in private, as the [security policy](https://github.com/juanxjk/atlas-learn/blob/vX.Y.Z/SECURITY.md) explains.

Free software under the [AGPL-3.0-or-later](https://github.com/juanxjk/atlas-learn/blob/vX.Y.Z/LICENSE) license.
