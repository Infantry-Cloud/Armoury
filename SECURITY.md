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

Every change runs `mise run check`: secret detection (gitleaks), Rust advisories and licences
(cargo-deny), npm registry signatures, CodeQL and exact pins for every dependency, image and action.
See `docs/agent-readiness.md` for the full list.
