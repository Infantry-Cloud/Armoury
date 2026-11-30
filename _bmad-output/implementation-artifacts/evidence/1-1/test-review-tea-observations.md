# Test Review observations, Story 1.1 (TEA, change rwznynvp, parent caaea87a)

Independent checks by the Test Architect test review on 2026-11-30. Raw output follows each heading.

## Contract validator

- `validate --phase approved`: `VALID ... (approved)`, exit 0.
- `lock`: output equals the `### Locked Tests` table (8 files, all digests match).
- `validate --phase delivered`: INVALID, exit 1. Only missing Delivery Evidence rows (VAL-1..VAL-18) and the pending Review Record. No planned-test, skip-marker or lock error.

## VAL-8 image content (crane export, linux/amd64)

Base `gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79...` vs published images from VAL-12 (`build.yml` run 46441971871).

```text
agent@sha256:132718a6... minus base:
usr/local
usr/local/bin
usr/local/bin/armoury-agent
control-plane@sha256:32cea801... minus base: 31 entries, top level:
usr/local
usr/local/bin
usr/local/bin/armoury
usr/share/armoury
usr/share/armoury/web
usr/share/armoury/web/_app
usr/share/armoury/web/index.html
usr/share/armoury/web/robots.txt
scanner tool matches (syft|grype|grant|cosign): 0
```

Dockerfiles: every non-stage `FROM` has `@sha256:`; `cargo-chef` 0.1.78 stage and `ponytail:` comment in both; control-plane `dev` stage installs `cargo-watch` 8.5.3 and runs `cargo watch ... -x 'run --locked --package armoury'` (debug profile).

## VAL-11, VAL-12, VAL-18 (gh and crane)

```text
## VAL-12 crane digest (test review, 2026-11-30T15:20:21Z)
control-plane: sha256:32cea801d99a5b41777e33894b947bf923f8aa7adee2c9a3f8c34ea68d606afb
agent: sha256:132718a669461c370ae6850397524a24e7c4e2d8087d35f5f885f93b6d055868
## VAL-11 fork approval
{"approval_policy":"all_external_contributors"}## VAL-11 runs
45882719992 ci push 10e7f07e success | fast=success cluster=success e2e=success ci-gate=success
45939500209 ci pull_request 597687d6 failure | cluster=failure fast=failure e2e=success ci-gate=failure
45939485587 ci push 597687d6 failure | e2e=success cluster=failure fast=failure ci-gate=failure
45942171669 preview-cleanup pull_request 597687d6 success | preview-destroy=success
46441971871 build push 3b676d55 success | build=success publish=success
## VAL-18 renovate.yml runs
HTTP 404: workflow renovate.yml not found on the default branch (https://api.github.com/repos/Infantry-Cloud/Armoury/actions/workflows/renovate.yml)
## renovate PRs
[]
```

`gh workflow list --all` lists build, ci and preview-cleanup only. `renovate.yml` is on the default branch `develop` but GitHub has not registered it, so it cannot be dispatched. `gh secret list` returns no repository secret (RENOVATE_TOKEN not visible at repository level).

## VAL-13 inspection

No `CLAUDE.md` in the tree. `AGENTS.md` states ARCH25 Locality of Behaviour, the layout, PROC3 and the explicit-context rule (D3). `README.md` documents init, `check`, `check:fast`, `ci`, `ci:e2e`, `e2e`, `dev`, and the Okteto and dev-cluster prerequisites.

## H4 demonstration (cluster-context.test.mjs writes to the real checkout)

Created `web/test-results/sentinel.txt`, then ran `node --test --test-reporter=tap mise-tasks/cluster-context.test.mjs`:

```text
# tests 1
# pass 1
# fail 0
web/test-results after run: ls: web/test-results: No such file or directory
```

The test passes and deletes the sentinel: `mise-tasks/ci/e2e:27,47` runs `cd "$root"` and `rm -rf web/test-results` in the real checkout.

## Gate rerun

`test-review-check-full.log`: `mise run check` exit 0 in 11 m 20 s on change rwznynvp (no code change from caaea87a). Every AC-3 step ran in tier order; VAL-2, VAL-3, VAL-4 (Vitest 1 passed), VAL-5, VAL-7, VAL-15, VAL-16 and the AC-3/AC-10/AC-11 task tests passed; `codeql` passed.
