# Security policy

## Supported versions

Atlas Learn is an alpha with no release yet. Fixes go to the latest code, on the `dev` branch. Once there are releases, only the latest one gets fixes.

## Reporting a vulnerability

Please report it in private, with GitHub's private vulnerability reporting: open the repository's **Security** tab and choose **Report a vulnerability**.

If that button is not there, open a bug report that only says you have a security problem to report and asks for a private way to send it. Write only "private report" in the fields the form requires, and no details.

Say what you did, what happened, the version (Settings, About) and your operating system. Do not send your own study material or secrets.

This is a small project run in spare time, so there is no promised response time and no bounty.

## How the app protects you

[docs/security.md](docs/security.md) describes it, including what goes online. In short, content from any source is treated as untrusted, code runs only when you ask and in a restricted runner that is not a full sandbox, and profiles are not password protection.
