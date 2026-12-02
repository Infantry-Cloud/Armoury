# Story 1.1 Code Review 2026-12-02: QA observation record

Review session `bebeac5c-af56-4818-af2e-4f8b08d769af`, review change `wqqroqqo` (parent `10db8a9d`).
Reviewer: Code Review agent (Claude, Anthropic) in Pi, for Daniel. All raw logs are in this folder.

## Gates and CI

| Check | Result | Evidence |
| --- | --- | --- |
| `validate --phase approved --require-jj` | VALID; `lock` output equals the Locked Tests table | this review, before any write |
| `mise run check` on `10db8a9d` | Every product step passed in AC-3 order (`codeql: no results`); `contracts` failed only on the missing Delivery Evidence (exit 1, 662 s) | `review-2-check-full-10db8a9d.log` |
| CI run 46908968369 (`ci.yml`, push, `10db8a9d`) | `codeql`, `e2e`, `readiness` success; `fast`, `cluster`, `contracts` failed only on the missing Delivery Evidence; CI binding: VAL-2, 3, 4, 5, 7, 10, 15, 16 passed | `review-2-ci-run-46908968369.md`, `review-2-junit-46908968369/` |
| `build.yml` run 46908968201 (`10db8a9d`) | `build` success (both images, `armoury-0.1.0.tgz`), `publish` skipped off `main` | `review-2-val-11-18-settings.log` |

## Review patches (red, then green)

| Patch | Red | Green |
| --- | --- | --- |
| P1 `check/chart`: render before the `replicas` grep | renamed `deployment.yaml`: old step exits 0 | renamed template: exit 1; injected `replicas`: exit 1; repository: exit 0 (`review-2-p1-chart-red.log`, `review-2-p1-chart-green.log`) |
| P2 `ci/e2e`: remove a stale `e2e.xml` before the deploy | failed deploy keeps the stale report | failed deploy removes it; namespace still deleted (`review-2-p2-e2e-stale-report.log`); real runs in VAL-14 below |

## Manual VALs

- **VAL-6** (rerun): nine defects in a copy of `jj file list`, one at a time, each through `mise run check`. All nine exit 1 at the expected step: `rust` (format, clippy), `test-rust`, `test-db`, `web` (ESLint, svelte-check, Vitest), `chart`, `api`. The first svelte-check attempt stopped at `lob`, because the injected script came before the purpose comment; the rerun with the comment first failed at `web` with `svelte-check found 1 error`. `review-2-val-6/summary.log` and one log per defect.
- **VAL-8** (rerun on the `10db8a9d` build): the agent image minus its digest-pinned distroless base is exactly `usr/local/bin/armoury-agent` (plus its two parent folders); the control-plane image adds `armoury` and the SPA (`usr/share/armoury/web`); no syft, grype, grant, cosign or trivy; both run as user 65532. Every `FROM` has `@sha256:`, both Dockerfiles have the `cargo-chef` stage and the `ponytail:` comment, and the `dev` stage installs `cargo-watch` 8.5.3 and runs `cargo run` (debug profile). `review-2-val-8-images.log`, `review-2-val-8-dockerfiles.log`.
- **VAL-9** (audit of the raw logs, Daniel's choice): `val-9-restart-observation.log`, `val-9-restart-observation-2.log` and `val-9-run{1,3,4}-dev.log` (2026-11-30). Pod images are Okteto Registry `@sha256:` refs; the control plane runs `armoury-control-plane-dev`; `GET /` 200 `text/html` and `/api/v1/healthz` `{"status":"ok"}` from one origin (run 1); the `Compiling` lines are only `armoury` (and `armoury-httpapi` at the first start of run 1), so no dependency crate rebuilt, also on the first edit after each restart (runs 3 and 4); `pgrep -x` found none of the eight processes before and after. Since that run, only comments changed in `okteto.yaml` and the chart values. PASS.
- **VAL-11**: green run 45882719992 with every job that existed then; injected-defect runs 45939500209 and 45939485587 failed at `rust` with `ci-gate` `failure`; preview `pr-1` destroyed by run 45942171669; fork approval `all_external_contributors`; ruleset 28435512 requires `ci-gate` with no bypass. Current workflows read: each job installs mise and runs one `mise run ci:<tier>` task; other steps are SHA-pinned `actions/checkout` or JUnit upload/download; top-level `permissions: contents: read` in all three; ARC jobs gated to push or same-repository pull requests; `ci-gate` `if: always()` and needs every other job; no `pull_request_target`. Run 46908968369 shows every new job; its only failures are the missing evidence. The first fully green run on the review change is recorded after the push. `review-2-val-11-18-settings.log`, `ci-runs.md`, `val-11-defect-and-preview.md`.
- **VAL-12**: WAIVED by Daniel until the first `main` publish after this review (see Exceptions).
- **VAL-13**: no `CLAUDE.md`; `AGENTS.md` states the ARCH25 rules, the layout, PROC3 and the explicit-context rule; `README.md` documents init, `check`, `check:fast`, `ci`, `ci:e2e`, `e2e`, `dev` and the Okteto prerequisites. The commands ran as written in this review (`check`, `ci:e2e`, `renovate`, and the VAL-1 fresh copy). `review-2-val-13-17-inspection.log`.
- **VAL-14** (rerun with patched `ci/e2e`): runs 1 and 2 printed `armoury-ci-20261202153635-77265-19538` and `armoury-ci-20261202153949-90811-18949` with their base URLs, passed the smoke test and deleted the namespace (exit 0); run 3 got SIGINT after the deploy, deleted `armoury-ci-20261202154259-96800-8514` and exited 130; afterwards `okteto namespace list` shows only `armoury-gate` and `danielboothcloud`. `review-2-val-14-run{1,2,3}.log`, `review-2-val-14-namespaces-after.log`.
- **VAL-17**: `val-17-whole-gate.log` (injected `eval(location.hash)` fails `mise run check` at `codeql` naming `web/src/routes/+layout.ts:4 js/code-injection`; a reasoned exclusion passes; three databases; nothing left in the copy). Since then `check/codeql` changed only the `--ram` flag. Packs are pinned by version, `query-filters` is empty, no upload or API call. Clean runs now: `review-2-check-full-10db8a9d.log` and CI job `codeql`. `review-2-val-13-17-inspection.log`.
- **VAL-18** (rerun): `env -u GITHUB_TOKEN -u RENOVATE_TOKEN mise run renovate` exit 0, `dryRun: lookup`, 21 package files, 164 dependencies (cargo, dockerfile, github-actions, helmv3, kubernetes, mise, npm, regex); no `renovate/` branch before or after. The `renovate` app is installed (all repositories); Dependency Dashboard #4; PR #2 keeps tag plus `@sha256:` and its runs 46466710459 (`ci.yml`) and 46466710664 (`build.yml`) succeeded; workflows are only build, ci, preview-cleanup; no repository secret. `review-2-val-18-dry-run.log`, `review-2-val-11-18-settings.log`, `val-18-mend-app.md`.

## Residual manual assurance

- M1: `control-plane/src/main.rs` and `agent/src/main.rs` hold only wiring; `httpapi/` is the one capability module; no traits; at most two layers. PASS.
- M2: not applicable (no auth, connectors or credential logging; logs carry the address, web root and versions).
- M3: VAL-8 above. M7: VAL-13 above.
