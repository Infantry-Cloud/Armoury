# Security policy

Armoury is pre-release software. Only the latest commit on `main` gets security fixes.

## Report a vulnerability

Do not open a public issue for a security problem. Report it privately through GitHub:
**Security** tab, then **Report a vulnerability**
(https://github.com/Infantry-Cloud/Armoury/security/advisories/new).

Include the affected commit or image digest, the steps to reproduce, and the impact you expect.
You get an acknowledgement within 5 working days. We agree a fix and a disclosure date with you,
and credit you in the advisory unless you ask us not to.

## What the project checks

Every push runs the fast tier (`mise run check:fast`) first: secret detection (gitleaks), Rust advisories
and licences (cargo-deny), npm registry signatures and exact pins for every dependency, image and
action. CI runs these checks on every pull request and `develop` push. CodeQL runs on
both too. The database tests and the end-to-end tests run only on `develop` pushes, on our own runners,
which no pull request can use.
See `docs/agent-readiness.md` for the full list.
