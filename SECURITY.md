# Security policy

OfficeKit's security model is its module sandbox: no network, per-module permissions approved by the user, and no access to real file paths.

## Reporting a vulnerability
Please **do not open a public issue**. Use GitHub's *Report a vulnerability* (Security tab → Advisories) on this repository. Include steps to reproduce and the affected version. Expect an acknowledgement within a few days.

Of particular interest: sandbox/CSP escapes, a module exceeding its approved permissions, path traversal in file APIs, and overwriting/launching files via `files.saveInto`.
