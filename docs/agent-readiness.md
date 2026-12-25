# Agent Readiness: Armoury

This document is the project's feedback-loop strategy for coding agents. It records the agreed
principles, the checks that enforce them, how each check reaches the agent, and the proof that
each loop works. Owner: Daniel (decisions), Vera (mechanisms), Murat (validation design).

## Status

> **Lean delivery reset, 2026-12-03 (SD-18).** Story contracts, the contract validator, locked tests,
> the edit guard, the `contracts`, `readiness` and `ruleset` CI jobs and the scorer are removed.
> The sections below that describe them (Contract CI Wiring, SD-1, SD-3, SD-6, SD-7, SD-15, loops
> that name `contracts`) are history. The current rules are in `_bmad/custom/story-lifecycle.md`,
> `AGENTS.md` and the README. AR and Vera run only when Daniel asks.

- Status: ready (2026-12-02, Daniel, SD-12)
- Phase: 3 of 3 complete. Built: items 1-7. Rehearsed: L2, L4, L5, L9, L10, L13 (local and CI), L16;
  scorer in CI (item 7); fresh-clone Pi discovery confirmed; CI latency budget accepted (SD-11).
- Agreed threshold: scorer 8/10 or more AND every applicable critical loop proven (fail, then pass)
  through the channel the agent uses. A score alone never makes this document `ready`. "8/10" means
  80 % or more of the criteria the scorer does not skip (SD-12).
- Last scorer result (2026-12-01, `mise run ci:readiness`, pinned 0.3.2): level 3, 39/42 criteria
  (93 %), equal to the manual review in `agent-readiness-checklist.md`. Before `.agent-profile.yml`
  named evidence files for mise-task setups (D14), the same scorer reported level 2, 28/42.
  The earlier result (2026-11-06, before any code) was level 1.
- Tracker: Portfolio, project `armoury` (SD-22). Until 2026-12-24 it was Linear (INF-12, Done 2026-12-02).
- Designed: 2026-11-06, Vera with Daniel.
- Evidence logs: the `*.log` files under `docs/agent-readiness-evidence/` and the story evidence
  folder `_bmad-output/implementation-artifacts/evidence/` were removed on 2026-12-04 (retro AI-9,
  R29). Read one from jj history: `jj file show -r 7f9f3aa4910a <path>` (`develop`, before the removal).

The status is `ready`, so the PROC1 gate is open: later stories may start Build. If a critical loop
breaks, the status goes back to `building` until the loop is proven again. SD-2 has expired.

## Methodology and principles

The primary organising principle is **Locality of Behaviour** (ARCH25): everything that changes
together lives together. Code is organised by capability, never by technical layer.

| ID | Principle | Weight | Source |
| --- | --- | --- | --- |
| P1 | Locality of Behaviour | critical | architecture.md "Implementation Patterns" |
| P2 | Security and supply chain (NFR4, NFR7, NFR11, NFR12) | critical | prd.md NFRs; architecture.md |
| P3 | Type safety | critical | architecture.md (generated types, locked enums) |
| P4 | Test confidence | important | architecture.md "Tests"; story-contract.md |
| P5 | Delivery speed | important | interview 2026-11-06 |
| P6 | Documentation | lightweight | interview 2026-11-06 |

Weights confirmed by Daniel, 2026-11-06. Critical rules get a hard block (local gate and CI)
wherever a reliable check exists. Important rules get at least a warning plus review evidence.
Lightweight rules get a context surface or a named manual check.

Resolved conflicts:

- **Delivery speed vs complete checks (P5 vs P2/P4).** The gate is split into a fast tier and a
  cluster tier. The handoff gate is always the full `mise run check`; `check:fast` is for
  iteration only.
- **LoB vs strict layering (P1).** LoB wins. The architecture caps layers at three; there is no
  `models/`/`services/`/`repositories/` split.
- **"No unwrap/expect outside startup" vs a simple lint.** Clippy denies both everywhere except
  tests. Startup code uses `?` with `anyhow`, or a reasoned `#[allow]` in `src/main.rs` only.

## Inputs and assumptions

Inputs read (Phase 0):

- `_bmad-output/planning-artifacts/architecture.md`, `epics.md` (ARCH1-37, PROC1-3),
  `prds/prd-Armoury-2026-06-11/prd.md` (NFR1-12), `sprint-change-proposal-2026-11-05.md`,
  `briefs/brief-Armoury-2026-06-11/addendum.md` (commercial model parked).
- `_bmad-output/implementation-artifacts/epic-1-context.md`, the STORY-1.1 spec and
  `_bmad-output/test-artifacts/atdd-checklist-1-1-monorepo-scaffold-with-an-aggregate-local-gate-and-ci.md`.
- `.agent-profile.yml`, `agent-readiness-checklist.md`, `.pi/extensions/`, `.mcp.json`,
  `.pi-recipe`, `mise.toml`.
- Workstation observation, 2026-11-06: macOS arm64, Pi 1.5.0, Podman 6.1.4 (machine 2 GiB),
  kubectl 1.37.2, Helm 4.3.1, Node 26, no Rust, no kind. Remote `Infantry-Cloud/Armoury`:
  private, empty, GitHub Free plan.

Inherited decisions (facts): mise pins and `mise-tasks/`; `mise run check` as the aggregate gate;
GitHub Actions running the same tasks; Okteto dev loop (PROC3, amended 2026-11-12; was Skaffold); jj with story contracts and
locked ATDD tests; `AGENTS.md` only (no `CLAUDE.md`).

Inferences (not observed): the likely agent failure modes in the register below. No historical
agent failures exist yet in this project.

Conflicts and stale planning text, resolved with Daniel:

| Conflict | Resolution | Follow-up |
| --- | --- | --- |
| architecture.md says "Helm 3"; host has Helm 4.3.1 | D1: pin Helm 4 | Correct Course (OI-4) |
| PROC3, ARCH34, Stories 1.1, 1.2, 2.12 use kind on local Podman | D3-D8: dev cluster, in-cluster BuildKit, ARC runners | Correct Course + Build re-plan of 1.1 (OI-4) |
| AR default is devcontainer + Dagger | Native host with mise; mise tasks are the parity layer | Recorded below |
| CodeQL needs a licence on a private Free-plan repo | Repository public since 2026-11-12; Apache-2.0 `LICENSE` committed 2026-11-13 (SD-6), so the CodeQL open-source terms apply | OI-6 (history scan) |

## Decisions

| ID | Decision | Date |
| --- | --- | --- |
| D1 | mise pins Helm 4.x. The "Helm 3" text in architecture.md is out of date. Customer docs state supported Helm versions. | 2026-11-06 |
| D2 | The classic `GITHUB_TOKEN` in agent sessions is an accepted residual risk (see threat model). Expires 2027-02-06. | 2026-11-06 |
| D3 | Daniel owns the dev cluster. Every cluster command names its kube context explicitly; no task relies on the current context. | 2026-11-06 |
| D4 | Superseded 2026-11-12: Okteto builds the images on its BuildKit (external to this repository). Was: rootless mTLS `buildkitd` through a pinned `buildx`. | 2026-11-06 |
| D5 | Superseded 2026-11-12: dev images go to the Okteto Registry (external). Official images still go to GHCR (`mise run ci:publish`). | 2026-11-06 |
| D6 | The AGE test database is a digest-pinned Pod in the developer's (or the CI run's) Okteto namespace. `mise run check` reaches it by port-forward from the workstation; `ci:cluster` on ARC reaches it by Pod IP (`ARMOURY_TEST_DB_ACCESS=pod-ip`), so no tunnel is in its timings (Daniel, 2026-12-22, DW-129). No local database. Amended 2026-11-12. | 2026-11-06 |
| D7 | `openapi-generator` runs from its digest-pinned image as an `okteto test` container whose `artifacts` return the generated files. No local Java, no local container. Amended 2026-11-12. | 2026-11-06 |
| D8 | CI runs `ci:fast` on GitHub-hosted runners, and `ci:cluster`, `ci:e2e` and `ci:build` on ARC self-hosted runners in a separate runner cluster that reaches the dev cluster through Okteto (external identity). kind and Podman leave the project. Amended 2026-11-12. ARC jobs run only for `develop` and `main`, and CodeQL is hosted (SD-23). | 2026-11-06 |
| D9 | `mise run check` is the handoff gate and `mise run ci` runs the whole CI pipeline locally. Dagger and `act` are not used. Amended 2026-11-12. | 2026-11-06 |
| D10 | Edit-time feedback: pi-lens plus the project readiness extension. | 2026-11-06 |
| D11 | Security set: CodeQL (CI), gitleaks, cargo-deny, `npm audit signatures`, Renovate. | 2026-11-06 |
| D12 | CI feedback for the agent: official GitHub MCP server, `actions` toolset, read-only. | 2026-11-06 |
| D13 | Fork PRs: split CI tiers plus "require approval for all outside collaborators". `pull_request_target` is banned. Since SD-23 no pull request can use ARC. | 2026-11-06 |
| D14 | Every CI step (checks, CodeQL, gitleaks, image builds, publish, Renovate) is a mise task. Workflows only install mise and call `mise run ci:<tier>`. Okteto is installed and operated outside this repository; the repository assumes a working Okteto context. Amended 2026-11-13 (SD-6): a job may also upload or download JUnit reports with SHA-pinned `actions/upload-artifact`/`actions/download-artifact` steps; they move files and hold no logic. | 2026-11-12 |

## Environment threat model

**Boundary: unsandboxed native host with mise.** Pi runs as Daniel's macOS user and inherits all
of that user's permissions. Nothing here is sandboxed. A devcontainer was offered and declined.

| Asset | Exposure | Control |
| --- | --- | --- |
| Classic `GITHUB_TOKEN` (env) with `repo`, `workflow`, `write:packages`, `delete_repo`, `admin:org`, `admin:enterprise` | Agent can delete repos, change org settings, publish packages | **Accepted residual risk (D2), expires 2027-02-06.** jj rules forbid pushes; agents run only `jj new`/`jj describe`. Revisit: replace with a fine-grained repo token before expiry. |
| Kubeconfig (all contexts) | Agent can act on any context, including non-dev clusters | D3: tasks pass an explicit context from `ARMOURY_KUBE_CONTEXT` (set in untracked `mise.local.toml`); no task uses the current context. Daniel owns cluster RBAC. |
| Okteto token or context | Agent can build, deploy and run previews in the dev cluster | Stored outside the repository (Okteto CLI config or CI secret); never committed. |
| `~/.ssh`, `gh` keyring | Inherited by Pi | Not mounted anywhere new; no task reads them. |
| Portfolio (tailnet only, no login) | Agent can change a story status, and could call the web API as anyone | The server enforces the story rules, and its MCP has no approve or override tool. "Only Daniel approves" is a convention there (SD-22). |
| Production credentials | None on this host | Must stay absent from dev sessions (project-context.md). |

- Network egress: unrestricted host network. No proxy is claimed.
- CI boundary: hosted runners for untrusted code (fork PRs); ARC runners only for
  `ci.yml` on `develop` and `build.yml` on `develop` and `main` (SD-23), ephemeral, in the
  Infantry-Cloud organisation scale set `armoury-arc` (one `Default` runner group), in a separate
  runner cluster that reaches the dev cluster through an Okteto identity (external). Fork-PR
  approval for all external contributors is set on every public Infantry-Cloud repository.
- Merge protection: ruleset 28435512 "main: require ci-gate" (active since 2026-11-30, no bypass):
  requires `ci-gate`, blocks force pushes and deletion. Secret scanning, push protection and
  private vulnerability reporting are enabled (2026-11-30).
- Validation evidence (2026-11-30): a fresh copy of the tracked files ran `mise install` and every
  product step of `check:fast` with no site values and `KUBECONFIG=/nonexistent` in 3 min 12 s
  (`docs/agent-readiness-evidence/fresh-copy.log` in jj history); explicit context use is VAL-15; no production credentials on this host
  (threat model). Pi discovery: in Daniel's fresh sandbox clone (Linux, 2026-12-01), after project
  trust, `pi mcp list` listed both project servers (`linear` needs sign-in; `github-actions` needed a
  token, now with a `gh auth token` fallback). Daniel confirmed on 2026-12-01 that the project
  extensions load there and refuse a forbidden write (readiness rules, L2). A pi-lens autoformat of generated code (outside a turn) is now prevented by
  `.pi-lens.json` `ignore`.

## Aggregate gate

`mise run check` is the handoff gate on the workstation: `pins`, `workflows`, `lob`, `secrets`,
`rust`, `test-rust`, `web`, `chart`, `api` (SD-18). In CI, `ci:fast` runs the fast tier,
`ci:cluster` runs `api`, `test-db` and `test-tasks-cluster`, and the `codeql` job of `ci.yml` runs
`codeql` (SD-21). Each runner fails fast and prints the failing step name.

| Tier | Step (`mise-tasks/check/...`) | Purpose |
| --- | --- | --- |
| fast | `pins` | Exact pins and lockfiles (VAL-5) |
| fast | `workflows` | `actionlint`; top-level `permissions:`; no `pull_request_target` |
| fast | `lob` | Locality of Behaviour structure rules (R1, R2, R4, R6-R8) and no log files in `_bmad-output/` or `docs/` (R29) |
| fast | `secrets` | `gitleaks dir` on the working copy |
| fast | `rust` | `cargo fmt --check`, `cargo clippy --locked -- -D warnings`, `cargo deny check` |
| fast | `test-rust` | `cargo nextest run --profile ci` without the database group |
| fast | `web` | `npm ci`, `npm audit signatures`, ESLint, Prettier, `svelte-check`, Vitest |
| fast | `chart` | `helm lint` |
| fast | `test-tasks` | node:test over `'mise-tasks/**/!(*.cluster).test.mjs'` (VAL-5, VAL-15, VAL-16) |
| cluster | `api` | `gen:api` into a temporary directory, then `diff -r` with committed output (no VCS); needs Okteto (D7) |
| cluster | `test-db` | `cargo nextest run --profile ci-db`, database group, against a run-unique AGE Pod |
| cluster | `test-tasks-cluster` | node:test over `'mise-tasks/**/*.cluster.test.mjs'`, task tests that need Okteto (VAL-7) |
| codeql | `codeql` | CodeQL CLI database create and analyze for Rust, JS/TS and Actions; its own `codeql` job in `ci.yml`, required by `ci-gate` (SD-21); `mise run check:codeql` locally |

`mise run check:fast` runs only the fast tier. It is for iteration, the push gate and the
fork-PR CI tier. `mise run e2e` runs Playwright against an Okteto deployment.
`mise run renovate` is a task, not a gate step: it is always a token-free dry run. The Mend
Renovate GitHub App, installed outside this repository, opens the update pull requests (r3).

`mise run ci` runs the CI tiers in CI order on the workstation: `ci:fast`, `ci:cluster`, `ci:e2e`.
`ci:e2e` runs `okteto deploy` from the working tree into a fresh namespace, then `okteto test`, in CI
and on the workstation. A pull request has no preview (SD-23).

## Feedback Loop Register

Tiers: E = edit time, L = local gate, H = CI hosted runner, A = CI ARC runner.
Budgets are initial targets; phase 3 records the first measurements without claiming gains.

| Loop | Failure mode | Check and trigger | Diagnostic reaches agent | Expected correction | Budget | Tier | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L1 | Type or lint error while editing | pi-lens LSP (rust-analyzer, TS/Svelte) on each write | Tool result after write | Fix the reported line | < 5 s | E | active: pi-lens diagnostics after each write (seen in this session). Gap (2026-11-30): clippy lints such as `unwrap_used` are not reported at edit time; they reach the agent at `check:rust` (L5) |
| L2 | File in `utils/`/`helpers/`/`common/`, edit of generated code (`httpapi/server/generated`, `auth/generated`, `web/src/lib/api`), `CLAUDE.md` | `.pi/readiness.rules.json` + `readiness-enforce.ts` on write/edit | Tool call refused with reason | Put code in a capability module; run `gen:api` | immediate | E | active: proven 2026-11-30 in the agent channel: Write, Edit and apply_patch on forbidden paths refused with rule and fix; a capability path allowed (`docs/agent-readiness-evidence/l2-agent-channel.md`); test `mise-tasks/check/readiness-rules.test.mjs` |
| L3 | Edit of approved contract or locked test | removed 2026-12-03 (SD-18): `contract-guard.ts` is deleted | - | - | - | - | removed |
| L4 | LoB violation (globals, `anyhow` outside main, file > 500 lines (warning > 300), no purpose line, agent depends on control-plane, a log file in `_bmad-output/` or `docs/`) | `check/lob` | Gate output names file and rule | Restructure | < 10 s | L, H | active: proven 2026-11-30: 0.7 s, R6 and R7 named with file:line; repair; 0.3 s pass (`docs/agent-readiness-evidence/loops-rehearsal.log` in jj history); test `check/lob.test.mjs` |
| L5 | `unwrap`/`expect`/`unsafe`, clippy warning, bad format | `check/rust` with workspace lints | Clippy file:line | Use `?`, fix lint | < 2 min warm | L, H | active: proven 2026-11-30: 1.5 s (warm), `unwrap_used` at `main.rs:25`; repair; 2.4 s pass (`docs/agent-readiness-evidence/loops-rehearsal.log` in jj history) |
| L6 | Broken Rust behaviour | `check/test-rust`, `check/test-db` | nextest failure output | Fix code, rerun focused test | < 3 min | L, H, A | active: VAL-2 and VAL-3 red/green (STORY-1.1 evidence); runs in `check` and `ci:cluster` |
| L7 | Broken web types, lint, behaviour | `check/web` | ESLint/svelte-check/Vitest output | Fix code | < 2 min | L, H | active: VAL-4 red/green; `check/web` also runs `npm audit signatures` and the SPA build |
| L8 | Invalid chart | `check/chart` | `helm lint` output | Fix template | < 10 s | L, H | active: `check/chart` also rejects a tag-only image and a `replicas` value (Code Review 2026-11-30) |
| L9 | Generated code drift or hand edit | `check/api` | `diff -r` output | Run `mise run gen:api` | < 1 min | L, A | active: proven 2026-11-30: 38 s, `header.rs` named; repair `mise run gen:api` (39 s); 29 s pass (`docs/agent-readiness-evidence/loops-rehearsal.log` in jj history) |
| L10 | Floating version, missing lockfile | `check/pins` (VAL-5) | Offending file named | Pin exactly | < 5 s | L, H | active: proven 2026-11-30: 0.2 s, `web/package.json` named; repair; 0.2 s pass (`docs/agent-readiness-evidence/loops-rehearsal.log` in jj history); tests `pins.test.mjs`, `pins-forms.test.mjs` |
| L11 | Secret, vulnerable crate, bad npm signature | `check/secrets`, `cargo deny`, `npm audit signatures` | Tool output | Remove secret / bump dep | < 1 min | L, H | active: `check/secrets` (test `secrets.test.mjs`), `cargo deny` (found 4 RustSec advisories on 2026-11-30, all fixed), `npm audit signatures` |
| L12 | Unsafe workflow change | `check/workflows` (parsed YAML through `yq`, SD-14) | actionlint / rule output | Fix workflow | < 5 s | L, H | active: `check/workflows` (test `workflows.test.mjs`, 13 defects and 5 allowed forms; SD-14, SD-15) |
| L13 | Weakened, skipped or missing acceptance test; contract drift | `check/contracts` (validator `ci --require-jj` + JUnit) | Validator errors with `Read:` links | Activate or fix test; Correct Course | < 10 s | L, A | active: proven 2026-11-30. Local (`docs/agent-readiness-evidence/l13-local-rehearsal.log` in jj history): a failing and a missing VAL-16 test named, repair passes. CI (`docs/agent-readiness-evidence/l13-ci-run.log` in jj history, run 46532655773): all 8 STORY-1.1 mechanical VALs bound and passed; the remaining errors are missing Delivery Evidence rows. A failing VAL was not injected in CI. Tests since 2026-12-02: `ci/contracts.test.mjs`, `check/contracts.test.mjs`; five mutants caught (`docs/agent-readiness-evidence/contracts-tests-mutation.log` in jj history) |
| L14 | Change breaks the running system | `mise run dev` (`okteto up` dev container) on the dev cluster (PROC3) | `cargo watch` output in the dev container, pod logs | Fix, wait for the incremental rebuild | < 2 min rebuild | E | active: VAL-9 (STORY-1.1 evidence) |
| L15 | UI does not load | `mise run e2e` (VAL-10) | Playwright report | Fix code | < 5 min | L, A | active: VAL-10 and VAL-14 (STORY-1.1 evidence) |
| L16 | CI-only failure | GitHub MCP `actions` (read-only) | Failed job logs in agent | Reproduce locally, fix | < 1 min to read | A, H | active: proven 2026-11-30: failed job log read through the GitHub MCP in 1.4 s (`docs/agent-readiness-evidence/loops-rehearsal.log` in jj history) |
| L17 | SAST finding | `check/codeql` (CodeQL CLI) in the `codeql` job of `ci.yml`, required by `ci-gate` (SD-21); `mise run check:codeql` before the push of a high-risk story | CodeQL results in the gate output | Fix or dismiss with reason | per push | L, A | active: `check/codeql`, VAL-17 injection. In CI since 2026-12-01 in its own `codeql` job beside `cluster`: 16.6 min, the critical path of `ci-gate` (`docs/agent-readiness-evidence/ci-latency.md`) |
| L18 | Stale pins | Renovate PRs (weekly) | PR with CI result | Review and merge | weekly | H, A | active: Mend Renovate app (VAL-18) |
| L19 | Readiness coverage drift | Scorer in CI, non-blocking | CI annotation | Investigate gap | per push | H | active: `ci.yml` job `readiness` runs `mise run ci:readiness` (warning annotation below 80 %, never fails); test `ci/readiness.test.mjs` |
| L20 | Unchecked change pushed | `jj push --bookmark <name>` (user alias for `mise run push`; jj has no hooks) | Failing step named; nothing pushed | Fix, push again | < 1 min (33 s measured) | L | active (soft: nothing forces the alias; `ci-gate` and the `main` ruleset are the hard gate); test `mise-tasks/push.test.mjs` (SD-8). Since SD-13 it also refuses `main`, bookmark patterns and a move that is not forward |

Representative failure and repair rehearsal (phase 3): at least L2, L4, L5, L9, L10 and L13,
plus one CI failure read through L16, each recorded with elapsed time and evidence.

## Engineering principles traceability matrix

Enforcement levels: hard, warning, context, manual. "Trigger" lists the agent-facing trigger first.

| Rule | Principle | Rule text | Level | Mechanism and path | Trigger | CI gate | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| R1 | P1 | No `utils/`, `helpers/`, `common/` | hard | `.pi/readiness.rules.json`; `check/lob` | write/edit; gate | H | active: readiness rules (L2), `check/lob` |
| R2 | P1 | No `unwrap`/`expect` outside tests and startup | hard | `[workspace.lints.clippy] unwrap_used, expect_used = "deny"`; `clippy.toml` allow in tests; `check/lob` fails on `#[allow(...)]` or `#[expect(...)]` of `clippy::unwrap_used\|expect_used` outside `src/main.rs`; generated code is exempt (`AGENTS.md`) | pi-lens; gate | H | active |
| R3 | P1 | No `unsafe` | hard | `[workspace.lints.rust] unsafe_code = "forbid"` | pi-lens; gate | H | active |
| R4 | P1 | No globals or singletons | hard | `check/lob`: `static mut`, `static` with `Mutex`/`RwLock`/`OnceLock`/`LazyLock`, `lazy_static`, `once_cell` | gate | H | active: `check/lob` |
| R5 | P1 | Wiring only in `main.rs`; max 3 layers; traits at third use | manual | Test Architect review (M1); context in `AGENTS.md` | review | - | active from 1.1 |
| R6 | P1 | `anyhow` only in `main.rs`; one `thiserror` enum per capability | hard (anyhow) / manual (enum) | `check/lob`; review | gate | H | active: `check/lob` (anyhow); enum rule manual |
| R7 | P1/P6 | File opens with a purpose line; split at 500+ lines | hard (> 500, purpose); warning (> 300, SD-20) | `check/lob` (in CI each > 300 warning is also a GitHub annotation); `readiness-enforce.ts` warns in the tool result after a write above 300 lines | write/edit; gate | H | active: `check/lob`; edit-time warning and CI annotation since 2026-12-04 (tests `readiness-rules.test.mjs`, `lob.test.mjs`) |
| R8 | P1 | `agent` crate depends on nothing in `control-plane` | hard | `check/lob` via `cargo metadata` (package or a path under `control-plane/`) | gate | H | active: `check/lob` |
| R9 | P2 | Exact pins (mise, Cargo `=`, npm exact, image `@sha256`, action SHA); lockfiles committed | hard | `check/pins` (VAL-5) | gate | H | active: `check/pins` |
| R10 | P2 | No secrets in repo or history | hard | `check/secrets` (gitleaks dir, `.gitleaks.toml`); GitHub secret scanning and push protection; one-off full-history scan (OI-6) instead of a per-run history scan (SD-9) | gate; CI | H | active |
| R11 | P2 | No known-vulnerable or disallowed dependency | hard | `cargo deny check` (`deny.toml`); `npm audit signatures`; Renovate; Dependabot alerts once public | gate; weekly | H | active: `cargo deny`, `npm audit signatures`, Renovate app |
| R12 | P2 | SAST clean or reasoned dismissal | hard | `check/codeql` (Rust, JS/TS, Actions) in `ci.yml`, required by `ci-gate` (SD-21) | CI | A | active |
| R13 | P2 | Workflows least privilege; no `pull_request_target` or `workflow_run`; no pull request on ARC | hard | `check/workflows` on the parsed YAML (SD-14); job `if:` conditions; `ci-gate` needs every job and fails when the ARC tier was skipped | gate; CI | H | active: `check/workflows` |
| R14 | P2 | Agent image has no scanners (NFR12) | manual now | VAL-8 (STORY-1.1); mechanical in Story 10.1 (release SBOM) | review | - | active 1.1 |
| R15 | P2 | Outbound only from owning modules; off in air-gap (NFR4) | hard later | Story 10.3 check | gate | H | deferred: Story 10.3 |
| R16 | P2 | Evidence append-only (NFR11) | hard later | DB grant test (no UPDATE/DELETE for `armoury_app`) | gate | A | deferred: Story 1.2 / 2.1 |
| R17 | P2 | Every operation declares `x-armoury-role` | hard later | Spec test | gate | H | deferred: Story 1.4 |
| R18 | P2 | Credentials never logged | manual now | Review (M2); redaction test | review | - | deferred test: Story 1.3 |
| R19 | P3 | No warnings; strict types | hard | `clippy -D warnings`; `svelte-check` with strict `tsconfig` | pi-lens; gate | H | active |
| R20 | P3 | Generated code never hand-edited | hard | `check/api` drift; readiness rule R20 refuses writes to `control-plane/src/httpapi/server/generated/`, `control-plane/src/auth/generated/` and `web/src/lib/api/`; `check/lob` skips the same paths (`GENERATED`) | write/edit; gate | A | active: L2 rule R20, `check/api`; `auth/generated` since 2026-12-04 (retro C7) |
| R21 | P3 | Locked enums and glossary, never free strings | manual now | Review (M6); typed enums in OpenAPI/Rust/TS | review | - | deferred check: first triage-status story (Epic 5) |
| R22 | P4 | Aggregate gate passes before handoff and in CI | hard | `mise run check`; Build and Code Review hooks; ruleset on `main` (copy in `.github/rulesets/main.json`, checked by `ci:ruleset`, SD-15) | handoff; CI | H, A | active: `mise run check`; `main` ruleset requires `ci-gate` (2026-11-30); drift check since 2026-12-02 |
| R23 | P4 | Acceptance tests run, pass and stay unweakened | hard | Locked tests; `ci:contracts` with every JUnit report; edit guard | gate; CI | H | active: locally and in CI (run 46532655773) |
| R24 | P4 | Coverage measured | - | not adopted now | - | - | deferred: trigger = a review finds untested logic twice |
| R25 | P5 | Feedback within budget | warning | Budgets in register; phase 3 measures; slow steps get routed, not removed | phase 3 | - | active: budget accepted 2026-12-01 (SD-11): contract result within 10 min, `ci-gate` within 18 min per push; CodeQL is the floor (`docs/agent-readiness-evidence/ci-latency.md`) |
| R26 | P6 | `AGENTS.md` states LoB rules, layout, PROC3; README commands work | manual | VAL-13 (STORY-1.1); M7 | review | - | active |
| R27 | P6 | `LICENSE`, `SECURITY.md`, `CODEOWNERS` present | context | Files at repo root | - | - | active: `LICENSE`, `SECURITY.md`, `.github/CODEOWNERS` |
| R28 | process | `mise run dev` (`okteto up`) runs during development (PROC3) | context + manual | `AGENTS.md`; review asks for redeploy evidence (M5); `mise run dev` rebuilds `web/build`, `mise run dev:migrate` runs the migration hook (retro AI-7) | - | - | active (M5) |
| R29 | P4 | No committed run logs: evidence lives in jj history, specs quote what they need | hard | `check/lob` fails on a `*.log` under `_bmad-output/` or `docs/` | gate | H | active: since 2026-12-04 (retro AI-9; test `lob.test.mjs`) |

### Enforcement coverage

- Every agreed principle (P1-P6) maps to at least one rule above. Every rule has an active or a
  deferred mechanism with a trigger. **Orphans: none.**
- Critical rules without a reliable hard block today: R5 (layers, wiring, traits), R14, R18, R21.
  Each has an approval-blocking manual check (M1-M3, M6) until its mechanical check exists.
- Story-specific guards from planning stay with their stories: message catalogue (1.7), banned
  patterns (1.9), RBAC spec test (1.4), outbound check (10.3).

## Contract CI Wiring

Superseded by SD-18 (2026-12-03): no VAL IDs, no `ci:contracts`. Kept as history.

Every mechanical VAL-* is planned as `path::test name` and carries its VAL ID in the test name or
a reporter tag. JUnit reports go outside the workspace (`$RUNNER_TEMP` in CI,
`$TMPDIR/armoury-check/` locally). Each step writes its own report file, so no report
overwrites another. Every mechanical VAL must appear in a report that reaches `ci:contracts`.

| Suite | Test command | JUnit report | VAL ID convention | Contract and test identity | Runs in |
| --- | --- | --- | --- | --- | --- |
| Rust (nextest), `test-rust` | `cargo nextest run --profile ci` with `CARGO_TARGET_DIR` outside the workspace | `<target>/nextest/ci/junit.xml` (`.config/nextest.toml`), copied to `rust.xml` | test fn name `val_<n>_...` | Adapter adds `contract` and `test-file` (binary id -> `<crate>/tests/<stem>.rs` or source file) | `cluster` job; local gate |
| Rust database (nextest), `test-db` | `cargo nextest run --profile ci-db` (database group) | `<target>/nextest/ci-db/junit.xml`, copied to `rust-db.xml` | test fn name `val_<n>_...` | As above | `cluster` job; local gate |
| Web unit (Vitest) | `vitest run --reporter=junit --outputFile=<dir>/web-unit.xml` | `web-unit.xml` | test name `VAL-<n> ...` | Adapter adds `contract`; normalises `classname` to `web/...` path | `cluster` job; local gate |
| E2E (Playwright) | `okteto test` in `ci:e2e` with `PLAYWRIGHT_JUNIT_OUTPUT_FILE` and `--reporter=junit`; the task moves the returned artifact out of the workspace | `e2e.xml` | tag `@VAL-<n>` (keep `omitTags` off) | Adapter adds `contract`; normalises spec path to `web/e2e/...` | `e2e` job; `mise run e2e` |
| Task tests (node:test), `test-tasks` | `node --test --test-reporter=junit --test-reporter-destination=<dir>/tasks.xml 'mise-tasks/**/!(*.cluster).test.mjs'` | `tasks.xml` | test name `VAL-<n> ...` | Adapter adds `contract` and `test-file` (node reports the absolute `file`) | `cluster` job (also `fast`, unreported); local gate |
| Cluster task tests (node:test), `test-tasks-cluster` | `node --test --test-reporter=junit --test-reporter-destination=<dir>/tasks-cluster.xml 'mise-tasks/**/*.cluster.test.mjs'` | `tasks-cluster.xml` | test name `VAL-<n> ...` | As above | `cluster` job; local gate |

- **Adapter:** `mise-tasks/ci/junit-contract` (built 2026-11-30, test `ci/junit-contract.test.mjs`). It
  uses the validator's own identity rules. It reads every spec's planned
  `path::test` checks and adds `contract` and `test-file` testcase properties only to a testcase
  whose reported file and test name match that planned check exactly. It never invents results,
  changes statuses or matches on a VAL ID alone.
- **Report transfer (SD-6):** the `cluster` job uploads `rust.xml`, `rust-db.xml`, `web-unit.xml`,
  `tasks.xml` and `tasks-cluster.xml`; the `e2e` job uploads `e2e.xml`. Each upload is one
  SHA-pinned `actions/upload-artifact` step that runs also when the task failed (`if: always()`).
  The validator `ci` command needs every report in one call, and ARC runners share no files.
- **Contract step:** the `contracts` job (`needs: [cluster, e2e]`, hosted) downloads both
  artifacts into `$RUNNER_TEMP/junit/` with one `actions/download-artifact` step and runs
  `mise run ci:contracts`, which calls
  `uv run _bmad/custom/scripts/validate_story_contract.py ci --require-jj --junit "$RUNNER_TEMP/junit/rust.xml" --junit "$RUNNER_TEMP/junit/rust-db.xml" --junit "$RUNNER_TEMP/junit/web-unit.xml" --junit "$RUNNER_TEMP/junit/e2e.xml" --junit "$RUNNER_TEMP/junit/tasks.xml" --junit "$RUNNER_TEMP/junit/tasks-cluster.xml"`.
  A missing report fails the step. It records the run ID (`$GITHUB_RUN_ID`) and commit in the job
  summary. On the workstation, `mise run ci:contracts` after `mise run ci` reads the same files
  from `$TMPDIR/armoury-check/` as a preview.
- **jj in CI:** `actions/checkout` with `fetch-depth: 0`, then `jj git init --colocate` (jj from
  mise) so `--require-jj` can find the sealed approval changes. CI only; agents never run git.
- **Fork PRs** cannot reach the contract step (no ARC, so `contracts` is skipped). The `ci-gate`
  job then fails, and a maintainer re-runs the change from a same-repo branch.
- **Proof:** CI run 46532655773 bound and passed all 8 STORY-1.1 mechanical VALs (`docs/agent-readiness-evidence/l13-ci-run.log` in jj history).
  Local, 2026-11-30 (`docs/agent-readiness-evidence/l13-local-rehearsal.log` in jj history): a failing VAL-16 failed the
  contract step naming it (2.2 s), a report without the test gave "CI did not run it", and the
  repair passed.
- **Command-only checks** cannot be verified from CI results. STORY-1.1 has none: VAL-7 is
  `mise-tasks/gen/api.cluster.test.mjs` and VAL-1 is a manual demonstration (SD-3, done).

## CI design

| Workflow | Job | Runner | Events | Runs |
| --- | --- | --- | --- | --- |
| `ci.yml` | `fast` | `ubuntu-24.04` (hosted) | push to `develop`, all PRs | `mise run ci:fast` (`check:fast`) |
| `ci.yml` | `cluster` | ARC scale set | push to `develop` | `mise run ci:cluster` (`api`, `test-db`, `test-tasks-cluster`) |
| `ci.yml` | `codeql` | `ubuntu-24.04` (hosted) | push to `develop`, all PRs | `mise run ci:codeql`; `ci-gate` needs it (SD-21, SD-23) |
| `ci.yml` | `e2e` | ARC scale set | push to `develop` | `mise run ci:e2e` (a fresh `armoury-ci-*` namespace, `okteto test`) |
| `ci.yml` | `ci-gate` | hosted | always (`if: always()`) | Fails unless `fast`, `cluster`, `codeql` and `e2e` all succeeded. Only `cluster` and `e2e` may be skipped, and only outside `develop` |
| `build.yml` | `build` | ARC | push to `develop` or `main` | `mise run ci:build` (`okteto build`, chart package); image digests as job outputs |
| `build.yml` | `publish` | ARC | push to `main`; needs `build` | `mise run ci:publish`: waits for green `ci-gate`, `codeql`, `cluster` and `e2e` check runs (GitHub Actions) on the same commit, then `crane` copy to GHCR by digest; only job with `packages: write` (and `checks: read`) |

`ci.yml` has a `concurrency` group per pull request: a new push cancels the older run of that pull
request, so no run reports on code it did not test (retro AI-7, DW-02, DW-07). Each `develop` push
run has its own group and is never cancelled.

All workflows set top-level `permissions: contents: read`. Only the `main` image push job gets
`packages: write`. Actions are pinned by 40-character SHA. The `main` ruleset requires `ci-gate`.
No workflow holds check, scan or build logic: each job installs mise and calls one task (D14).

## Project agent surface

| Capability | Path or reference | Status | Fresh-clone discovery check (phase 3) |
| --- | --- | --- | --- |
| Context file | `AGENTS.md` | active | Pi loads it at session start |
| Project context | `project-context.md` | active | Loaded by BMAD agents |
| Pi extensions | `.pi/extensions/readiness-enforce.ts`; `.pi/extensions/bmad-flow/` (`/bmad-loop`, the story stage loop) | active (both, loaded by `.pi-recipe`) | Blocked write shows the reason; the loop shows each stage and model |
| Readiness rules | `.pi/readiness.rules.json` (R1, R20, CLAUDE.md) | active: L2 proven 2026-11-30 | L2 rehearsal |
| Pi packages | `npm:pi-lens`, `npm:@upstash/context7-pi`, `npm:@gotgenes/pi-anthropic-auth` (in `.pi-recipe`) | active on this host; project declaration to verify | Fresh clone starts Pi with pi-lens |
| MCP | `.mcp.json`, `.pi/mcp.json`: `portfolio` (the tracker, SD-22) | active | Portfolio tools listed |
| MCP | `github-actions` in `.mcp.json` and `.pi/mcp.json`: `https://api.githubcopilot.com/mcp/x/actions/readonly`, `Bearer ${GITHUB_TOKEN}` | active: `pi mcp list` connected (3 tools); L16 proven. The header falls back to `gh auth token` and names the fix when no token exists | Agent reads a failed job log |
| Skills | `.agents/skills/` (BMAD, TEA, steward) | active | Skills listed |
| TEA module | `bmad-tea`, `bmad-testarch-*` | active | - |
| Prompts, presets, themes | - | not-needed: no requirement | - |
| Local overrides | `mise.local.toml` (untracked: kube and Okteto context) | deferred: Story 1.1 / phase 3 | `.gitignore` covers it; `mise.local.toml.example` committed |

## Pillar coverage

| Pillar | Choice | Status |
| --- | --- | --- |
| Style and linting | rustfmt, clippy, ESLint, Prettier; no pre-commit (jj has no git hooks; Pi edit feedback instead) | deferred: 1.1 |
| Testing | nextest + `#[sqlx::test]`, Vitest, Playwright, node:test for tasks; coverage not adopted | deferred: 1.1; coverage deferred (R24) |
| Documentation | `AGENTS.md`, `README.md`, `SECURITY.md`, `CODEOWNERS`; `LICENSE` (Apache-2.0) | `LICENSE` active; others deferred: 1.1, phase 3 |
| Dev environment | Native host + mise (unsandboxed); dev cluster; `mise.local.toml` | building |
| CI/CD | GitHub Actions: hosted + ARC tiers; ruleset on `main` | deferred: 1.1, phase 3 |
| Code health | Renovate; dead code via clippy `dead_code` (deny via `-D warnings`) and ESLint | deferred: phase 3 |
| Security | CodeQL (Story 1.1), gitleaks, cargo-deny, npm audit signatures, secret scanning | deferred: 1.1, phase 3, OI-6 |
| Architecture | `check/lob`, crate dependency rule, story guards | deferred: phase 3 and stories |
| Agent context | `AGENTS.md`, pi-lens, readiness extension, contract guard, MCP | building |

## Tooling exploration log

| Tool | Gap | Decision | Reason | Revisit |
| --- | --- | --- | --- | --- |
| Dagger | Local/CI parity | rejected | mise tasks already give parity; Dagger needs an engine and a second task layer | If tasks diverge between local and CI |
| devcontainer | Agent boundary | rejected by Daniel | Native host chosen; residual risk recorded | D2 expiry |
| kind on Podman | Local cluster | rejected | 2 GiB machine; Daniel provides a dev cluster | - |
| ARC runners vs hosted + kubeconfig | CI access to cluster | ARC | API server stays private; no kubeconfig in GitHub | - |
| CodeQL vs opengrep | SAST in CI | CodeQL CLI as a mise task (`check/codeql`) | User choice; runs on the local codebase; free use is for open-source code: met by the public repository and the Apache-2.0 `LICENSE` (SD-6) | - |
| gitleaks | Secret detection | accepted | Free, works without git locally (`dir` mode) | - |
| cargo-deny | Rust advisories, licences, sources | accepted | Standard, offline-capable after DB fetch | - |
| `npm audit signatures` | npm provenance | accepted | Built into npm | - |
| Renovate vs Dependabot | Stale exact pins | Renovate | Handles mise, Cargo `=`, npm, image digests, action SHAs | - |
| GitHub MCP vs `gh` CLI | CI feedback for agent | GitHub MCP, `actions`, read-only | Structured results | If the server or toolset changes |
| Coverage tools | Test depth | deferred | No evidence of need yet | R24 trigger |
| DevSpace 6.3.x vs Okteto Platform | Dev loop (dev container, file sync, port-forward) | deferred; Okteto chosen for now (Daniel, 2026-11-12) | Both use the same loop pattern: a clone with a dev image, two-way sync, port-forward. DevSpace needs no in-cluster platform and keeps our BuildKit and registry, but needs a custom digest step and releases slowly. The Okteto Platform is not expected to make the edit loop faster (not measured) | After Epic 1 is complete (Epic 1 retrospective): time one edit-to-response cycle with each tool, then decide |
| jj pre-commit hooks | Feedback before push | `jj push` alias over `mise run push` (SD-8) | jj has no hooks; an alias cannot replace `jj git push` | jj hook support |
| jiff vs time vs ignore | chrono unmaintained (RUSTSEC-2026-0543) | jiff via template override (SD-10) | Clear API; no ignore needed | Generator bump |
| Knip | Unused TS exports and npm deps | deferred | 3 web source files today | First web story with real modules (1.5+) |

## Potential enforcement considerations

- Machine-readable decision registry: **rejected**. One maintainer and one document; the
  traceability matrix is enough. Revisit if the matrix and checks drift twice.
- Repository-host controls: **adopted** (phase 3): ruleset on `main` with required `ci-gate` and
  CodeQL, fork-PR approval, organisation-level ARC scale set `armoury-arc`, `CODEOWNERS`.

## Residual manual assurance plan

Owner for all: Test Architect, at Test Review or Code Review of each story.

| ID | Check | Evidence | Trigger |
| --- | --- | --- | --- |
| M1 | Wiring only in `main.rs`; at most 3 layers; traits only at third use or real second implementation | Review note naming files checked | Every Rust story |
| M2 | No credentials or full SBOMs in logs | Review note; log sample from the dev deployment | Every story touching auth, connectors or logging, until R18 test exists |
| M3 | Agent image has no scanners; control-plane image contents | Image listing record (VAL-8) | Story 1.1; any Dockerfile change until Story 10.1 |
| M4 | ARC runner group, namespace RBAC and fork approval settings | Settings screenshots or `gh api` output | Phase 3; any ARC or repo-settings change |
| M5 | `mise run dev` (`okteto up`) was running and healthy during the story (PROC3) | Dev container rebuild log excerpt in Implementation Notes | Every story after 1.1 |
| M6 | Locked enums and glossary used, no synonyms | Review note | Every API or UI story until R21 check exists |
| M7 | `AGENTS.md` and `README.md` are correct and commands work | VAL-13 record | Story 1.1; docs changes |

Promotion rule: when a manual check finds the same defect twice, Vera proposes the smallest
deterministic check for it at the next RV.

## Steward Decisions

### SD-1: Rust `#[ignore]` is a skip marker (2026-11-06)

- Trigger and evidence: STORY-1.1 ATDD (R2). `lock_digest` and skip detection ignored Rust
  `#[ignore]`, so removing it changed a lock and an ignored test passed delivery checks.
- Concern: agents can silently skip unlocked Rust acceptance tests.
- Options: fix the validator and raise upstream; rely on CI JUnit only; raise upstream only.
- Decision (Daniel): fix the validator and raise upstream.
- What changed: `_bmad/custom/scripts/validate_story_contract.py`, new `RustIgnoreTests`,
  `story-contract.md` limits text, regenerated `instructions/implementation.md`. jj change `orzznppm`.
- Re-proof: new tests failed (5 subtest failures), then passed; full suite `OK (skipped=28)`;
  STORY-1.1 lock digests unchanged; a probe `#[ignore]` on VAL-2/VAL-3 is detected and keeps the lock.
- Gives up: nothing (adds coverage).
- Revisit: when `bmad-customisations` syncs; confirm the fix is upstream or reapply it.

### SD-2: AR design before STORY-1.1 approval (2026-11-06)

- Trigger and evidence: ATDD blocker B1. ATDD's CI NAMING CHECK needs the Contract CI Wiring
  convention before approval, but PROC1 runs AR after Story 1.1.
- Options: AR design now and build after 1.1; a narrow exception for 1.1; pull JUnit wiring into 1.1.
- Decision (Daniel): AR phases 0-2 now (this document, status `building`); STORY-1.1 Build runs as
  user-authorised readiness work; AR phase 3 builds and proves the wiring; Code Review of 1.1 uses
  real CI results.
- What changed: this document. No check was relaxed.
- Expiry: AR must reach `ready` before Story 1.2 Build. Build and Code Review readiness gates
  enforce this.

### SD-3: STORY-1.1 VAL-1 and VAL-7 (2026-11-06)

- Trigger: `steward_scan` concern `ci-unverifiable` (command-only planned checks).
- Decision (Daniel): VAL-7 becomes a node:test test (`mise-tasks/gen/api.test.mjs`); VAL-1 becomes
  a manual demonstration. Routed to TEA (ATDD Edit).
- Done 2026-11-13: TEA ATDD Edit (jj change `wsqtxwxm`). After Correct Course 2026-11-12, VAL-7
  needs Okteto and moved to `mise-tasks/gen/api.cluster.test.mjs` (cluster tier, `test-tasks-cluster`).

### SD-4: Classic GitHub token in agent sessions (2026-11-06)

- Decision (Daniel): keep it; accepted residual risk (D2).
- Gives up: least privilege for the agent session.
- Expiry: 2027-02-06. At expiry, replace it with a fine-grained repo token or renew this decision.

### SD-5: Renovate install trust exception (2026-11-12)

- Trigger and evidence: `mise install` of `npm:renovate@44.236.3` failed. The mise npm installer
  (`aube`, trust policy `no-downgrade`) refused `@yarnpkg/libzip@3.2.2`, which Renovate pulls in
  through `@yarnpkg/core`. Versions 3.2.0 and 3.2.1 have SLSA provenance and were published by
  `yarnbot`; 3.2.2 (2025-09-18, latest) has no provenance and was published by hand by `arcanis`.
  Its `gitHead` `2eb98307` is the Yarn Bot commit "Releasing 16 new packages" of the same day in
  `yarnpkg/berry`. The tarball was not compared with that source.
- Concern: a trust downgrade can mean a tampered release.
- Options: an older Renovate (tested: `renovate@39.0.0` fails the same way, because every
  `@yarnpkg/core` range resolves to 3.2.2); exclude only this version; defer Renovate; turn off the
  check for all npm tools (`npm.shell_out=true`).
- Decision (Daniel): exclude only this version.
- What changed: `mise.toml` `"npm:renovate" = { version = "44.236.3", trust_policy_excludes =
  ["@yarnpkg/libzip@3.2.2"] }`; `mise.lock` and `.mise/locks/npm-renovate/` record it. jj change
  `lnktusrn`.
- Re-proof: `mise install` exit 0; `renovate --version` prints 44.236.3. The check stays on for
  every other package and version.
- Gives up: the provenance check for this one package version.
- Expiry: 2027-02-12, or the next Renovate bump, whichever is first. Then check whether a
  `@yarnpkg/libzip` release with provenance exists, and remove the exclusion if it does.

### SD-6: Every acceptance report reaches the contract step (2026-11-13)

- Trigger and evidence: STORY-1.1 ATDD Edit, approval blocker B6. The Task tests row ran
  `node --test … mise-tasks/` into one `tasks.xml`. That also ran `*.cluster.test.mjs` in the fast
  tier, the new `test-tasks-cluster` step had no report, and the contract step had no `--junit`
  for it. CI could never verify STORY-1.1 VAL-7. Also: `test-rust` and `test-db` both wrote
  `nextest/ci/junit.xml`, and `e2e.xml` came from the `e2e` job while the contract step ran in
  `cluster` (ARC runners share no files).
- Concern: a mechanical VAL that no report carries fails delivery for ever, or invites a waiver
  that hides a real gap (agent failure: claims success it did not achieve).
- Options: (a) a hosted `contracts` job that downloads every report and runs `ci:contracts`;
  (b) run e2e inside the `cluster` job; (c) defer with a waiver on VAL-10.
- Decision (Daniel): (a). Also Apache-2.0 for OI-1, with `LICENSE` committed now.
- What changed: Aggregate gate (`test-tasks`, `test-tasks-cluster`, nextest profiles `ci`/`ci-db`,
  `contracts` row), Contract CI Wiring (one report per step, report transfer, `contracts` job),
  CI design (`contracts`, `build`/`publish`, `preview-cleanup.yml`, `ci-gate` with
  `if: always()`), D14 amendment (artifact steps move files and hold no logic), L9/R20 tier A,
  R23, SD-3 status, OI-1/OI-5/OI-6, phase 3 list, `LICENSE`. jj change `oyqnzyns`.
- Re-proof (now): node 26.13.1 with a fixture tree. `'mise-tasks/**/!(*.cluster).test.mjs'`
  selects only non-cluster files, and `'mise-tasks/**/*.cluster.test.mjs'` selects only cluster
  files. On this repository the fast glob runs VAL-5, VAL-15 and VAL-16, and the cluster glob runs only
  VAL-7, whose testcase name equals its planned name. The node JUnit reporter writes the absolute
  `file` attribute. The validator `ci` command
  accepts a repeated `--junit`. The end-to-end proof (a failing VAL test fails `ci:contracts`; a
  missing test gives "CI did not run it") stays in phase 3 item 6, because the adapter does not
  exist yet.
- Gives up: one hosted job and two artifact steps per run; the workflows are no longer
  "install mise and run one task" only.
- Contract consequence: STORY-1.1 AC-10 says each job only installs mise and runs one task, and
  `ci-gate` needs `fast`, `cluster` and `e2e`. Routed to TEA (ATDD Edit) to allow the report
  steps and the `contracts` job, then the CI naming check again. Approval stays blocked until then.
- Revisit: when the adapter is built (phase 3 item 2), or if GitHub Actions artifacts become
  unreliable on ARC.

### SD-7: `contracts` ends each gate tier (2026-11-30)

- Trigger: AR phase 3 item 2. `check:fast` and `check` gained the `contracts` step.
- Concern: STORY-1.1 is `in-progress` without Delivery Evidence, so the step fails until its fresh
  Code Review. A red gate can teach agents to ignore it (agent failure: claims success it did not
  achieve).
- Options: last step of each tier; CI only; skip specs without evidence.
- Decision (Daniel): last step of each tier. Every product step runs first, so a red `contracts`
  shows only open contract obligations.
- What changed: `mise-tasks/check/{_default,fast,contracts}`, `check.test.mjs`. The push gate
  (`mise run push`, SD-8) leaves `contracts` to the CI `contracts` job.
- Re-proof: `check.test.mjs` (order and stop at first failure); `docs/agent-readiness-evidence/l13-local-rehearsal.log` in jj history.
- Gives up: a green local gate until STORY-1.1 is reviewed again.
- Revisit: if a red `contracts` step stays red for more than one story.
- First case (RV of STORY-1.1, 2026-12-02): red from the first Code Review (2026-11-30) to the second (2026-12-02). It also made the VAL-11/VAL-12 loop that needed a short waiver. Daniel kept the step (SD-16); the trigger is not met.

### SD-8: `jj push` pre-push gate instead of pre-commit hooks (2026-11-30)

- Trigger: checklist item `pre-commit-hooks`. jj runs no Git hooks (jj-vcs/jj#405), and an alias
  cannot replace the built-in `jj git push`.
- Options: keep no hook; a Pi push gate in `readiness-enforce.ts`; `jj fix`; a user alias.
- Decision (Daniel): the user alias `jj push` -> `jj util exec -- mise run push --`.
- What changed: `mise-tasks/push` (fast-tier checks without `contracts`, then `jj git push`; refuses
  `--all`, `--tracked`, `--deleted` and a push without `--bookmark`), `push.test.mjs`, README,
  CONTRIBUTING.md, AGENTS.md, Daniel's `~/.config/jj/config.toml`.
- Re-proof: `push.test.mjs` failed when the task continued after a failed step; the real push of
  `develop` ran every step and pushed in 33 s.
- Gives up: nothing mechanical; the alias is soft (loop L20). `ci-gate` with the `main` ruleset is
  the hard gate.
- Revisit: when jj ships hooks.

### SD-9: Push protection instead of a per-run history scan (2026-11-30)

- Trigger: the CI design said `ci:fast` scans the full Git history; the task never did.
- Options: a one-off scan plus GitHub push protection; a history scan in each CI run.
- Decision (Daniel): one-off scan plus push protection.
- What changed: secret scanning and push protection enabled; OI-6 scan clean (66 commits and every
  description); `check/secrets` scans each tree; R10 and the CI design row.
- Gives up: a secret that is not a known token type, added and removed inside one push, is not
  found. Revisit if such a secret is ever found later.

### SD-10: jiff instead of chrono in the generated server crate (2026-11-30)

- Trigger: `cargo deny` (R11) found RUSTSEC-2026-0543: chrono is unmaintained, with no fix. Only
  the generated `armoury-httpapi` crate used it.
- Options: an expiring ignore; keep the gate red; jiff or time through a template override.
- Decision (Daniel): jiff through a template override.
- What changed: `mise-tasks/gen/rust-axum/header.mustache` (openapi-generator 7.27.0 copy, DateTime
  block on `jiff::Timestamp`), type mappings `DateTime=jiff::Timestamp,date=jiff::civil::Date` in
  `mise-tasks/gen/okteto.yml`, `gen/api` copies the template; regenerated output; `jiff =1.0.3`.
- Re-proof: a probe spec with a `date-time` header and `date` fields generated `jiff` types that
  compile; `cargo deny check` passes; `check:api` passes.
- Gives up: one template to compare with upstream at each generator bump.
- Revisit: each `openapi-generator` image bump (Renovate pull request).

### SD-11: CI latency budget of 18 minutes (2026-12-01)

- Trigger: R25. The ARC `cluster` job took 46-56 min, far over the register budgets.
- Done before the decision: ops workers 3 -> 7 vCPU (IaC), runners with a shared cargo and mise
  cache (GitOps `devops/arc`), CodeQL in its own `codeql` job. Measured: contract result 10 min,
  `ci-gate` 18 min (`docs/agent-readiness-evidence/ci-latency.md`).
- Options: accept 18 min; run CodeQL only on `main`, pull requests to `main` and nightly.
- Decision (Daniel): accept 18 min. CodeQL stays a hard gate on every push (R12).
- Gives up: about 8 min per push compared with the CodeQL-on-`main` option.
- Revisit: if `ci-gate` exceeds 25 min, or when the crate count grows by half (393 crates now).

### SD-12: Threshold reading and `ready` (2026-12-02)

- Trigger: the agreed threshold says "scorer 8/10", but the scorer reports a level (1-5) and criteria.
- Decision (Daniel): "8/10" means 80 % or more of the criteria that the scorer does not skip.
- Result: 39/42 (93 %, level 3, `docs/agent-readiness-evidence/scorer-2026-12-01.json`); every phase 3
  rehearsal loop proven (L2, L4, L5, L9, L10, L13 local and CI, L16); fresh clone and Pi discovery
  confirmed; CI budget accepted (SD-11). Status set to `ready`.
- Last CI proof: run 46906452423 on `c18e108e` bound all 8 STORY-1.1 mechanical VALs; the remaining
  errors are the missing Delivery Evidence rows, which the next Code Review of Story 1.1 writes.
- Known gaps (tracked, not blockers): L1 does not report clippy lints at edit time; no task test
  catches a missing nextest report before CI (run 46756413397 found it at the contract step).
- Revisit: at each scorer version bump, or when a register loop changes its mechanism.

### SD-13: The push task refuses `main` and non-forward moves (2026-12-02)

- Trigger and evidence: RV of STORY-1.1. The Code Review agent amended a pushed change and
  `jj push --bookmark develop` moved `develop` sideways (`b98343ac` to `1cb05966`). jj asked
  nothing, and `mise run push` also accepted `--bookmark main`.
- Concern: agents forget the forward-only rule in `jj-vcs.md` (agent failure: forgets a project
  rule). A sideways move can drop pushed work.
- Options: a check in `mise run push`; keep the soft rule.
- Decision (Daniel): a check in `mise run push`.
- What changed: `mise-tasks/push` refuses `main`, bookmark patterns and a bookmark whose
  `<name>@<remote>` is not an ancestor of the new target, before the checks run; `push.test.mjs`;
  README. jj change `kspmonyw`.
- Re-proof: the new test failed against the old task (it pushed `main`) and passes now; the guard
  revset is empty for a forward `develop` and not empty for a sideways target
  (`docs/agent-readiness-evidence/sd13-push-guard.log` in jj history).
- Gives up: nothing. A bypass with `jj git push` stays possible, so L20 stays soft; the ruleset
  protects `main`.
- Revisit: when jj ships hooks.

### SD-14: `check/workflows` reads the parsed YAML (2026-12-02)

- Trigger and evidence: RV of STORY-1.1 (deferred review finding). The line-based check missed a
  block-form `runs-on` (`group`/`labels`), 4-space indentation and a `workflow_run` trigger, and
  misread a multi-line `if:`.
- Concern: R13 is critical: fork code must never run on the ARC runners that hold the Okteto
  identity.
- Options: parse the YAML; keep line matching with more patterns; defer.
- Decision (Daniel): parse the YAML.
- What changed: `check/workflows` converts each workflow with `yq` and checks triggers,
  permissions and every `runs-on` form; `workflow_run` is banned. `yq` 4.54.3 is pinned with the
  `github:` backend (checksum and GitHub attestations in `mise.lock`), because the aqua cosign
  check fails on this workstation (TUF "bad protocol version"). jj change `zztozmxk`.
- Re-proof: three of the new fixtures passed the old check (red); all 11 defects fail and the
  allowed forms pass with the new check (`docs/agent-readiness-evidence/sd14-workflows-parser.log` in jj history).
- Gives up: one more pinned tool. A `runs-on` built from an expression (`${{ }}`) is still not
  resolved.
- Revisit: if a workflow needs an expression in `runs-on`.
- Follow-up (2026-12-02): the `yq` release archive holds `yq_<os>_<arch>`, so the pinned tool had no
  `yq` program. The hosted `fast` job and this workstation used a system `yq`; the ARC `cluster` job
  failed closed (`spawnSync yq ENOENT`, run 46997659739). `rename_exe = "yq"` fixes the install. mise
  does not reinstall when only an option changes, so the cached `yq` folder was deleted once from the ARC
  cache PVC `arc-runners-cache` (context `omni-ops-microcloud-k8s`, namespace `arc-runners`, 2026-12-02) (`docs/agent-readiness-evidence/sd14-yq-rename.log` in jj history). jj change `vrlowmnt`. CI run 46999679078:
  the ARC `cluster` job installed `yq` again and `check:workflows` passed.

### SD-15: Drift check for the `main` ruleset (2026-12-02)

- Trigger and evidence: RV of STORY-1.1. The ruleset that requires `ci-gate` (R22) existed only
  on GitHub, so nothing found a change to it. While the job was added, the review also saw that
  nothing checked that `ci-gate` needs every other job (AC-10).
- Options: commit the ruleset and compare it in CI; keep it as a manual check (M4).
- Decision (Daniel): commit it and compare it in CI.
- What changed: `.github/rulesets/main.json`; `mise-tasks/ci/ruleset` and a hosted `ruleset`
  job that `ci-gate` needs; `check/workflows` fails when `ci-gate` does not need every other job
  or lacks `if: always()`. jj change `nymwlxrs`.
- Re-proof: `ruleset.test.mjs` failed before the task existed and passes now (disabled, a removed
  `ci-gate` rule, a new bypass actor and a deleted ruleset each fail); the live ruleset matches; a
  `ci.yml` copy without `ruleset` in the `ci-gate` needs fails (`docs/agent-readiness-evidence/sd15-ruleset-drift.log` in jj history).
- Gives up: one hosted job per push. If the job token cannot see `bypass_actors`, the task warns
  and does not compare that field; the first CI run shows which case applies.
- First CI run (46999679078 on `4965096b`, 2026-12-02): the `ruleset` job compared every field,
  `bypass_actors` included, with no warning, and passed; `ci-gate` passed.
- Revisit: when the ruleset changes (update the copy with a recorded decision).

### SD-16: Story 1.1 RV, decisions without a mechanism change (2026-12-02)

- SD-7 (`contracts` red from Build until Code Review): keep it; first case recorded under SD-7.
- Mocked external APIs in task tests (the `ci:publish` wait passed a fake API and failed on the
  real one): accepted. L16 shows CI failures to the agent, each task fails safe, and the wait now
  reads the check that the ruleset requires. Revisit if a CI-only wiring failure reaches `main`
  again.
- Not chosen now, still in `deferred-work.md`: Pi guards that fail open (L2, L3), `check/lob`
  gaps (R2, R8), the push task checks the working copy, not the pushed revision, the report
  folder variable in `ci:contracts`, stale CodeQL rows here and in `SECURITY.md`, and the
  `jj git` commands against the STORY-1.1 Never rule.

### SD-17: No second `ci.yml` run on `main` (2026-12-03)

- Trigger and evidence: Daniel, after the Story 1.1 RV: "about 5 minutes working, then 30 waiting
  for CI". Each run takes 16 to 18 min (`codeql` 15 to 17 min is the critical path; runs 46997659739,
  46999679078, 47002384676, 47004936637). Each change ran `ci.yml` twice on the same commit: once for
  the `develop` push and once for the `main` push.
- Concern: the delivery speed (P5) without a weaker gate (P2, P4).
- Options: (A) no `ci.yml` run on a `main` push; (B) lighter runs for documentation-only changes
  (needs a Correct Course of STORY-1.1 AC-10); (C) CodeQL only on `main` and nightly (reverses
  SD-11); (D) work during CI: agents continue with the next task while CI runs, push `develop` once
  for each piece of work and move `main` once for each story.
- Decision (Daniel): A and D.
- What changed: `ci.yml` push trigger `branches: [develop]`; README; CI design rows. D is a working
  practice (soft), not a mechanism. jj change `txpuzklw`.
- Why the gate stays as strong: the `main` ruleset (SD-15) refuses a `main` update unless that exact
  commit has a green `ci-gate` from GitHub Actions, and `ci:publish` waits for the same check run.
  Run 47004936660 shows `publish` used the `ci-gate` result of the commit at once.
- Gives up: a merge commit made on GitHub (a pull request into `main` without a fast-forward) gets
  no `ci.yml` run of its own. Today `main` moves only by fast-forward to a `develop` commit.
- Re-proof: `check:workflows` passes; the next `main` move must publish with no `ci.yml` run on
  `main` (record it here).
- Revisit: if pull requests merge into `main` with merge commits, or if CI time is still a problem
  (options B and C).

### SD-18: Lean delivery reset (2026-12-03)

- Trigger: Daniel: development is far too slow; after four weeks, 1 of 79 stories was done and no
  feature was visible. Evidence and measurements:
  `_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-03-lean-reset.md`.
- Decision (Daniel): replace the Acceptance Contract lifecycle with `_bmad/custom/story-lifecycle.md`.
  ATDD runs before the code for high-risk stories only, and its tests are not locked. Keep full
  Linear tracking. Stop the `bmad-customisations` sync for Armoury.
- Changed: removed `validate_story_contract.py`, `contract-guard.ts`, `check:contracts`,
  `ci:contracts`, `ci:junit-contract`, `ci:readiness`, `ci:ruleset` and the scorer pin. `mise run
  check` keeps the fast product steps and `api`; `ci:cluster` keeps every step. The BMAD overrides
  in `_bmad/custom/` are rewritten for the lean lifecycle.
- Kept: jj rules, exact pins, LoB and clippy rules, `readiness-enforce.ts` (R1, R20, AGENTS), the
  push gate, `ci-gate` on `main`, CodeQL, e2e.
- Gives up: mechanical proof that each acceptance criterion has a passing test in CI; protection of
  a test against an agent that weakens it (the review layers and CI are the remaining defence);
  the drift check between the GitHub `main` ruleset and `.github/rulesets/main.json`.
- Re-proof: `mise run check` and `mise run check:test-tasks` pass after the change (2026-12-03).
- Revisit: after Epic 1, in its retrospective: escaped defects, weakened tests, and story time.

### SD-19: CodeQL outside `ci-gate` (2026-12-04)

- Trigger: Daniel: CI takes too long. Run 47007905431 took 18 min; `codeql` took 16.5 min (Rust
  extract 5.2, finalize 3.4, analysis 4.7) and was the critical path. `cluster` took 8.2 min, of
  which 2.8 min repeated the fast tier.
- Decision (Daniel): CodeQL runs on pushes to `develop` and `main` only, outside `ci-gate`.
- Changed: new `codeql.yml`; `ci.yml` has `fast`, `cluster`, `e2e` and `ci-gate`; `ci:cluster` runs
  only `api`, `test-db` and `test-tasks-cluster`; the `ARMOURY_CODEQL_SEPARATE_JOB` switch is
  removed; `ci:publish` waits for green `ci-gate` and `codeql` check runs.
- Gives up: a CodeQL result no longer blocks a story or a move of `main`. It arrives about 15 min
  after the push and is fixed in the next change. A pull request gets no CodeQL run. `mise run ci`
  does not run CodeQL.
- Kept: no image reaches GHCR without a green `codeql` check run on its commit.
- Re-proof: `check:workflows` and `check:test-tasks` pass (publish refuses a red or missing
  `codeql` check run). CI timing: record the first run here.
- Revisit: if a CodeQL result reaches `main` unfixed, or if `e2e` becomes the slow job.

### SD-20: File-size warning at 300 lines, at edit time and in CI (2026-12-04)

- Trigger: Daniel asked to keep files small for agentic development and asked if 500 is right.
  Before: `check/lob` warned above 400 only in the gate log and failed above 500.
- Evidence: 191 source files, median 62 lines, p90 261, max 491; 16 above 300, 5 above 400.
  Practitioner guides (no controlled study) converge on "prefer <= 300, must split > 500".
- Options: keep 400/500; warn 300, fail 500; warn 300, fail 400 (5 files must split now).
- Decision (Daniel): warn above 300, fail above 500. Contracts first is guidance in `AGENTS.md`.
- Measured headroom: Rust production code (before `#[cfg(test)]`) median 170, p90 317, max 336;
  web `src` median 39. Every file above 400 is a test or test support; inline tests are 24 %.
- Split guidance (Daniel, option B): `AGENTS.md` and the R7 warning name natural boundaries (module
  folder, `<module>/tests.rs`, behaviour groups, golden fixtures) and forbid `part2`/`misc` names.
  Rejected: a file-name check (no such file exists) and counting only Rust production lines.
- Changed: `check/lob` `WARN_LINES` 300 and a `::warning` annotation in GitHub Actions;
  `readiness-enforce.ts` adds an R7 warning to the tool result after a write above 300 lines.
- Re-proof: `lob.test.mjs` (301 lines warns, annotation only in Actions) and
  `readiness-rules.test.mjs` (301 warns; 300, non-source, failed and read calls do not) pass.
- Gives up: nothing; the warning is soft and the hard limit is unchanged.
- Revisit: if the warnings are ignored for a quarter, or a story splits a file only to pass.

### SD-21: CodeQL back in `ci-gate` (2026-12-04)

- Trigger: Epic 1 retrospective, finding A1. CodeQL was red for 12 hours, from Story 1.3 to the
  epic end, while `ci-gate` was green for each story. SD-19 said "fix it in the next change", but
  no stage owned the fix. One result was a true positive: an unsalted SHA-256 of the bootstrap
  admin password.
- Decision (Daniel, retro DD-4): put CodeQL back in `ci-gate`. This reverses SD-19.
- Changed: the `codeql` job is in `ci.yml` again and `ci-gate` needs it; `codeql.yml` is removed.
  A high-risk story runs `mise run check:codeql` before its push. The loop close prompt reads
  `ci-gate` with CodeQL in it. `ci:publish` still waits for the `codeql` check run.
- Gives up: about 16.5 CI minutes per story close (the SD-19 saving). In the unattended loop this
  costs wall time only.
- Re-proof: `mise run check:workflows` passes (`ci-gate` needs every job); the first `develop` push
  must show `codeql` in `ci-gate` (record the run here).
- Revisit: if CodeQL time grows past 20 minutes, or if CodeQL blocks a story on a false positive
  that the location-scoped dismissal list cannot express.

### SD-22: Portfolio in place of Linear (2026-12-24)

- Trigger: Daniel asked to move the tracking of Armoury to Portfolio, between Stories 5.4 and 5.9, and
  not to wait for the end of Epic 5. Fixes and Infra use it already.
- Evidence: the Linear Project mirrored 443 items and needed about 1,750 lines of rules and sync code.
  Since 2026-12-13 it refused each new issue (free issue limit), so 4.12 to 4.15 were never published.
- Decision (Daniel): Portfolio owns story and epic status, approvals, questions, deferred work and
  decisions. `sprint-status.yaml` is generated by `export`. `deferred-work.md` is read-only history.
- Changed: the `portfolio` MCP server, `_bmad/custom/portfolio-tracker.md`, the BMAD overrides and the
  loop extension. In an unattended run the loop approves a plan in Portfolio as `bmad-loop`, never as Daniel.
  The Linear skill, manifest, rules and helper are removed.
- Gives up: `sprint-status.yaml` cannot be written without Portfolio and the helper in `../veltide`; CI
  needs neither. Portfolio has no login and no backups in its v1.
- Re-proof: `mise run check:test-tasks` passes with the approval tests of the loop
  (`bmad-flow-approval.test.mjs`).
- Revisit: when Portfolio gets authentication, or when an outage blocks a story.

### SD-23: ARC only for `develop` and `main`, CodeQL hosted (2026-12-25)

- Trigger: Fixes and Infra got their own ARC runners. A review of the risk of self-hosted runners in a
  public repository showed that a pull request can edit the `if:` guard out of `ci.yml`, so only the
  manual approval stood between its code and the runner. A probe pod in the runner namespace also reached
  other lab apps, the cluster API, a node and a kubelet.
- Decision (Daniel): the same setup in Armoury, Fixes and Infra. ARC jobs run only for `develop` (and
  `build.yml` for `main`). Every job that needs no cluster runs on a hosted runner.
- Changed here: the `if:` of `cluster` and `e2e`; `codeql` on `ubuntu-24.04`; `build.yml` only for
  `develop` and `main`; `ci:gate` accepts a skipped `cluster` or `e2e` outside `develop`; `ci:publish`
  also needs green `cluster` and `e2e` check runs, because a pull request can now give a commit a green
  `ci-gate` without them; no pull request previews, so `preview-cleanup.yml` and `ci:preview-destroy`
  are removed. `check:workflows` refuses any other ARC job.
- Changed outside: the GitHub runner group accepts only `ci.yml` on `develop` and `build.yml` on `develop`
  and `main`; GitOps `devops/arc` has a network policy for these runners: the internet, Okteto, the dev
  cluster API and the test database, and no other private address. The group is live since 2026-12-25.
  Proof of the policy with a probe pod: GHCR, Okteto, its registry, the dev cluster API and the test
  database answered; another database, Portfolio, the cluster API and a node did not.
  TODO: record the first green run after the policy is live.
- Gives up: a pull request, also one of Renovate, gets no `cluster` or `e2e` result. They run after the
  merge to `develop`. To know before, run `check:api`, `check:test-db`, `check:test-tasks-cluster` and `ci:e2e`
  on the workstation (`ci:cluster` needs the Pod IP of the test database, which the workstation cannot reach).
- Accepted risk: Armoury, Fixes and Infra use one Okteto token, so bad code on `develop` of one of them
  can reach the namespaces of all three.
- Also: `readiness-enforce.ts` now refuses a forbidden path whose folders do not exist yet; `shellcheck`
  and `rust-analyzer` are pinned.
- Re-proof: `check:workflows`, `gate.test.mjs`, `publish.test.mjs` and `readiness-rules.test.mjs`. The
  first `develop` push must show `codeql` on a hosted runner; record its time here (about 25 min on ARC).
- Revisit: if hosted CodeQL takes longer than `cluster` and `e2e`, or if a merged update often breaks `develop`.

## Open items

| ID | Item | Owner | Needed before |
| --- | --- | --- | --- |
| OI-1 | Closed 2026-11-13: Apache-2.0, `LICENSE` committed (SD-6). | Daniel | - |
| OI-2 | Closed 2026-11-12: the Okteto Registry is used (external). | Daniel | - |
| OI-3 | Closed 2026-11-12: a working Okteto context for the workstation and ARC is provided outside this repository. | Daniel | - |
| OI-4 | Correct Course for PROC3, ARCH34, Stories 1.2 and 2.12 (kind/Podman to cluster, Helm 4); Build re-plan of STORY-1.1; ATDD Edit (VAL-1, VAL-7, VAL-9, VAL-11) | PM, Build, TEA | STORY-1.1 approval |
| OI-5 | Closed 2026-11-12: the repository is public (`gh repo view` reports `PUBLIC`). The history scan moves to OI-6. | Daniel | - |
| OI-6 | Closed 2026-11-30: every commit's added lines and every description scanned with gitleaks and `.gitleaks.toml`: 66 commits, no finding. | Vera, Daniel | Phase 3 (`check/secrets`) |

## Phase 3 build list

1. Done 2026-11-30. Fast-tier checks: `check/lob`, `check/workflows`, `check/secrets`, `deny.toml`, workspace lints, `.pi/readiness.rules.json`.
2. Built 2026-11-30; CI proof pending. JUnit adapter `mise-tasks/ci/junit-contract`, `check/contracts` and `ci:contracts`; the report uploads and the `contracts` job in `ci.yml` (SD-6).
3. Done 2026-11-30 (runners online; fork approval set; `main` ruleset). ARC scale set and runner group (external Okteto identity, public repositories allowed). `ci.yml`, `check/codeql` and Renovate moved to Story 1.1 (OQ-7); `renovate.yml` was replaced by the Mend Renovate app (Story 1.1 r3).
4. Done 2026-11-30. GitHub MCP (`actions`, read-only) in `.mcp.json` and `.pi/mcp.json`.
5. Done 2026-11-30. `SECURITY.md`; `.github/CODEOWNERS`. Renovate and `mise.local.toml.example` moved to Story 1.1 (OQ-7).
6. Done 2026-12-01 (fresh-clone Pi discovery confirmed by Daniel): L2, L4, L5, L9, L10, L13 (local and CI) and L16 proven; fresh copy passes.
7. Done 2026-12-01: the scorer is a pinned mise tool (`npm:@danielboothcloud/agent-readiness` 0.3.2); `mise run ci:readiness` runs it with `--no-web` (without it the scorer starts a dashboard and never exits) and runs in the `ci.yml` `readiness` job; `.agent-profile.yml` maps evidence files; result level 3, 39/42.
8. Done 2026-12-02: Status `ready` (SD-12).
