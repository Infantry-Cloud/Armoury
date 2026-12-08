---
title: 'Story 2.12: Prove minute 29 — scripted install-to-posture run'
type: 'feature'
created: '2026-12-08'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '2-12-prove-minute-29-scripted-install-to-posture-run'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-2-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** NFR1 (install to a visibly checking posture in under 30 minutes) is a claim: nothing measures it, so a slower install path can ship unnoticed.

**Approach:** A mise task `perf:minute-29` creates a fresh Okteto namespace with a seeded test registry, times `okteto deploy` and the customer steps (bootstrap sign-in and registry connection, driven in the browser by a Playwright spec), waits until Home and Software visibly check, appends the per-step timing to a committed record, fails on a miss and always deletes the namespace.

## Boundaries & Constraints

**Always:**
- Decisions (unattended, recommended options): (D1) the seeded test registry is an in-namespace OCI distribution registry Pod with a Service `seed-registry:5000`, seeded before the timed run with `crane copy --platform linux/amd64` from a pinned list of public images (by digest; no Docker Hub sources, for its pull limits); Armoury connects to it anonymously in the default `catalog` mode. (D2) The image build is preparation: `okteto build` runs before the clock starts and its time is recorded but not counted, since a customer installs published images. The clock starts when `okteto deploy` starts. (D3) The record is `perf/minute-29/record.md`: one table row per run (date, revision, result, total, steps), appended on pass, miss and fail.
- "Visibly checking" = in one signed-in browser session, Home shows the Checking band ("X of Y checked (Z%)") and the Checked gauge, and Software shows a "Not checked yet" gap row. The total is the time from the start of `okteto deploy` to the moment both views meet this.
- Steps recorded in order: `prepare` (not counted), `install`, `ready` (`/api/v1/readyz` 200), `sign-in`, `connect`, `home`, `software`. The spec records steps through one `step(name, fn)` list, so Epic 3 adds the agent install as one more step.
- Every command gets stdin from `/dev/null`, and the spec uses only documented values: the bootstrap credential from the chart Secret, the registry URL, Sign-in `anonymous`. Any other prompt, page or field fails the run.
- D3 context rules: every `okteto` call passes `--context "$ARMOURY_OKTETO_CONTEXT"`, every `kubectl` call `--context "$ARMOURY_KUBE_CONTEXT"` and `--namespace`. The namespace is created with `--use=false` and deleted on exit, pass or fail, including an interrupt (as `ci:e2e`).
- Runs locally against the namespace through `kubectl port-forward` (as `check:test-db`), so every step is timed on one clock.

**Never:** part of `mise run check`, `ci:*` or the default `mise run e2e`; a miss accepted or recorded as a pass; a deletion of any namespace the run did not create; a change to the chart, the control plane or the web app to make the run pass (a miss is a blocking finding against the install path, raised as a `deferred-work.md` entry with severity high).

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Pass | all steps done, total < 30 min | row `pass`, exit 0, namespace deleted | N/A |
| Miss | views visible after 30 min, or not by 30 min | row `miss`, exit 1, message names the blocking finding | namespace deleted |
| Step fails | deploy, seed, port-forward or a spec step fails | row `fail at <step>` with the steps done, exit 1 | namespace deleted |
| Interrupt | Ctrl-C during any step | no row; exit 130 | namespace deleted |

</frozen-after-approval>

## Code Map

- `mise-tasks/ci/e2e` -- model: fresh namespace name, `okteto namespace create --use=false`, `okteto deploy --wait --timeout`, trap that deletes only the created namespace.
- `mise-tasks/check/test-db` L21-55 -- model: `kubectl create` of a fixture Pod, `kubectl wait`, `port-forward --address 127.0.0.1 :<port>` with the port read from its log.
- `mise-tasks/perf/minute-29` (new, bash) -- the task (`#MISE description=`); env overrides for tests: `ARMOURY_MINUTE29_RECORD` (record path).
- `mise-tasks/perf/minute-29.test.mjs` (new) -- `node --test` with shims on PATH as `mise-tasks/ci/ci.test.mjs`; `check:test-tasks` picks it up.
- `mise-tasks/cluster-context.test.mjs` L110-119 -- add `perf:minute-29` to `CASES` (explicit context and namespace on every call).
- `perf/minute-29/seed-registry.yaml` (new) -- Pod (registry by digest; `crane:debug` seed container that copies the list to `localhost:5000`, then a readiness file) and Service `seed-registry`. `check:pins` checks its `image:` digests.
- `perf/minute-29/record.md` (new) -- the rule (30 min, a miss is a blocking finding) and the table.
- `web/e2e/minute-29.spec.ts` (new) -- the customer steps; reuse `bootstrapAdmin()` and `SESSION_COOKIE` from `e2e/cluster.ts` (target via `ARMOURY_KUBE_CONTEXT`, `ARMOURY_NAMESPACE`); sign-in labels in `routes/sign-in/+page.svelte` L46-58; connection form in `(app)/settings/connections/ConnectionForm.svelte` (as `e2e/connections.spec.ts`); words in `lib/messages/home.ts` L51-59 and `software.ts` L68. Writes step end times (epoch ms) as JSON to `ARMOURY_MINUTE29_TIMINGS`.
- `web/playwright.config.ts` L17-20 -- ignore `minute-29.spec.ts` unless `ARMOURY_E2E_MINUTE29=true`.
- Control-plane Service: `armoury-control-plane`, port 8080 (as `okteto.yaml` `test.e2e`).
- `AGENTS.md` layout -- one line for `perf/`.
- Do not change: `okteto.yaml`, the chart, `control-plane/`, `web/src/`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `perf/minute-29/seed-registry.yaml`, `perf/minute-29/record.md` -- fixture with pinned images (`crane digest`) and the record header -- AC 1, 2
- [ ] T2 `web/e2e/minute-29.spec.ts`, `web/playwright.config.ts` -- timed customer steps and the visibly-checking wait up to the 30-minute deadline -- AC 1
- [ ] T3 `mise-tasks/perf/minute-29` -- namespace, prepare, timed deploy, port-forward, spec, row, exit status, cleanup -- AC 1-3
- [ ] T4 `mise-tasks/perf/minute-29.test.mjs`, `mise-tasks/cluster-context.test.mjs` -- matrix rows with shims -- AC 1-3
- [ ] T5 `AGENTS.md` -- layout line
- [ ] T6 Run `mise run perf:minute-29` once on the dev cluster; commit its row -- AC 1, 2

**Deferred work this story owns or touches:** owns DW-81 (provider APIs against real accounts; needs read-only provider credentials, not in this run), DW-93 (hard-kill rescue delay; not exercised), DW-94 (404 listed repository; the run uses catalog mode), DW-97 (npm scope paging; needs a real npm scope check). None is settled by this story's ACs; the close stage moves each with its reason.

**Acceptance Criteria:**
- Given a fresh, uniquely named Okteto namespace in the dev cluster and a seeded test registry, when the scripted run deploys the chart into that namespace with `okteto deploy` (ARCH34), then times the customer steps — bootstrap sign-in and registry connection — with no other manual step, then Home and Software are live and visibly checking (Checking band, Checked gauge, "Not checked yet" rows) in under 30 minutes, with the elapsed time per step recorded (NFR1), and the script fails if any step needs input beyond the documented values and credentials, and the script deletes the namespace when it finishes, pass or fail.
- Given the run, when it completes, then the timing is appended to a committed performance record, and a miss is raised as a blocking finding against the install path rather than accepted.
- Given the script, when it is invoked, then it runs as its own mise task outside the default `mise run check`, and is reusable by Epic 3 to add the agent install step.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `mise-tasks/perf/minute-29.test.mjs` (pass, step fails, interrupt: namespace deleted; stdin closed); `cluster-context.test.mjs::perf:minute-29`; real run of `mise run perf:minute-29` (T6) | task unit + manual run | |
| 2 | `minute-29.test.mjs` (pass row, miss row and exit 1, fail row); the committed row from T6 | task unit + manual run | |
| 3 | review: `mise run perf:minute-29` exists, `mise-tasks/check/_default` has no `perf` step, `playwright.config.ts` ignores the spec by default, and the agent step is one more `step()` in `minute-29.spec.ts` | review | |

## Implementation Notes

## Spec Change Log

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one goal: the measured install-to-posture gate). The epic context was compiled again because `EXPERIENCE.md` was newer; the jj snapshot put that file into the Story 2.11 closure change `rtkwrlkw`, before this planning change started.
- 2026-12-08 -- Unattended: three intent gaps took the recommended option, recorded as D1-D3 in Boundaries: an in-namespace seeded registry (not the public `ghcr.io/stefanprodan/podinfo`), the image build outside the timed install, and the record in `perf/minute-29/record.md`.
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, cryptography or tamper-evidence change; `flow.json` does not list 2.12), so no ATDD stage.
- 2026-12-08 -- Linear: tasks T1-T6 published as INF-273 to INF-278 under INF-42 (Todo, Epic 2 milestone); INF-42 moved to In Progress; `plan --check` exit 0 before and after.

## Review Triage Log

## Verification

**Commands:**
- `mise run check:test-tasks` -- expected: all pass, including `minute-29.test.mjs`
- `mise run check` -- expected: exit 0 (`pins`, `lob`, web lint)
- `mise run perf:minute-29` -- expected: exit 0, one new `pass` row, the namespace gone (`okteto namespace list`)
