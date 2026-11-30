# VAL-18: Mend Renovate app (recorded 2026-11-30, contract r3)

Test Architect observation record. Raw `gh` output is below the table.

| Check | Evidence | Result |
| --- | --- | --- |
| Dry run creates nothing | `val-18-r3-dry-run.log`: exit 0, `dryRun: lookup`, 21 package files, 143 deps (cargo, dockerfile, github-actions, helmv3, kubernetes, mise, npm, regex); `renovate/` branches before and after are the app's own two | PASS |
| Configuration pins exactly | `renovate.json`: `rangeStrategy: pin`, Cargo `replace` (`=x.y.z`), `docker:pinDigests`, `helpers:pinGitHubActionDigests`; `check:pins` passes | PASS |
| App installed | `renovate` app on Infantry-Cloud, all repositories, 2026-11-30T16:46:43Z | PASS |
| Dependency Dashboard | issue #4 by `app/renovate` | PASS |
| Pull request keeps exact pins | #2 changes both `rust:1.100.0-bookworm@sha256:` digests and keeps tag plus `@sha256:` | PASS |
| Pull request starts CI and concludes | `ci.yml` run 46466710459 success (fast, cluster, e2e, ci-gate); `build.yml` run 46466710664 success (publish skipped off `main`) | PASS |
| No Renovate workflow or secret | `develop` workflows: build, ci, preview-cleanup; no Renovate repository secret | PASS |

Renovate later closed #2 (`- autoclosed`) when `renovate.json` grouped non-major updates (change `wsykzuqt`); the runs above stay valid.

```text
## installation
renovate repos=all created=2026-11-30T16:46:43.000+00:00
## dashboard
#4 Dependency Dashboard author=app/renovate created=2026-11-30T16:51:43Z
## PR #2
#2 chore(deps): update docker.io/library/rust:1.100.0-bookworm docker digest to 75d26c2 - autoclosed author=app/renovate head=renovate/docker.io-library-rust-1.100.0-bookworm@62514333
-FROM docker.io/library/rust:1.100.0-bookworm@sha256:ade39a710ef85f3506cffcfec3e8a24ba090badef1dff2fb798f71d878833fea AS chef
+FROM docker.io/library/rust:1.100.0-bookworm@sha256:75d26c23c24cc6ea1cdabf0714a6bff8fd7bf3248716043fd7ae86dac7f41b94 AS chef
-FROM docker.io/library/rust:1.100.0-bookworm@sha256:ade39a710ef85f3506cffcfec3e8a24ba090badef1dff2fb798f71d878833fea AS chef
+FROM docker.io/library/rust:1.100.0-bookworm@sha256:75d26c23c24cc6ea1cdabf0714a6bff8fd7bf3248716043fd7ae86dac7f41b94 AS chef
## PR #2 CI
46466710459 ci push 62514333 success | e2e=success fast=success cluster=success ci-gate=success
46466710664 build push 62514333 success | build=success publish=skipped
## workflows on develop
build.yml
ci.yml
preview-cleanup.yml
## repository secrets
no Renovate secret
```
