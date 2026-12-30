# Security policy

Oscar handles incident and personal data. Please report security problems privately and give us
a chance to fix them before you publish.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting: **Security → Report a vulnerability** on this
repository. If you cannot use it, write to ben@osc.lu. Please do not open a public issue or pull
request for a vulnerability.

Include the affected component (`backend`, `frontend`, `ios`, `android`), the version or commit,
steps to reproduce, and the impact you see. Never include real alarm or personal data in a
report.

You can expect an acknowledgement within a few days. Fixes land in the default branch; we
credit reporters who want to be named.

## Scope

In scope: the code in this repository, and the default configuration it ships (`.env.example`,
`docker-compose*.yml`). Out of scope: a third party's installation (report to its operator),
denial of service by traffic volume, and findings that need a compromised server or device.

## Supported versions

Only the latest commit on the default branch is supported.
