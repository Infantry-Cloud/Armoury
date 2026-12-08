---
title: 'Story 2.12: Prove minute 29 — scripted install-to-posture run'
type: 'feature'
created: '2026-12-08'
status: 'done'
baseline_commit: '332d4d3a9e73c8d198dd9b0b47302372588a6908'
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
- [x] T1 `perf/minute-29/seed-registry.yaml`, `perf/minute-29/record.md` -- fixture with pinned images (`crane digest`) and the record header -- AC 1, 2
- [x] T2 `web/e2e/minute-29.spec.ts`, `web/playwright.config.ts` -- timed customer steps and the visibly-checking wait up to the 30-minute deadline -- AC 1
- [x] T3 `mise-tasks/perf/minute-29` -- namespace, prepare, timed deploy, port-forward, spec, row, exit status, cleanup -- AC 1-3
- [x] T4 `mise-tasks/perf/minute-29.test.mjs`, `mise-tasks/cluster-context.test.mjs` -- matrix rows with shims -- AC 1-3
- [x] T5 `AGENTS.md` -- layout line
- [x] T6 Run `mise run perf:minute-29` once on the dev cluster; commit its row -- AC 1, 2

**Deferred work this story owns or touches:** owns DW-81 (provider APIs against real accounts; needs read-only provider credentials, not in this run), DW-93 (hard-kill rescue delay; not exercised), DW-94 (404 listed repository; the run uses catalog mode), DW-97 (npm scope paging; needs a real npm scope check). None is settled by this story's ACs; the close stage moves each with its reason.

**Acceptance Criteria:**
- Given a fresh, uniquely named Okteto namespace in the dev cluster and a seeded test registry, when the scripted run deploys the chart into that namespace with `okteto deploy` (ARCH34), then times the customer steps — bootstrap sign-in and registry connection — with no other manual step, then Home and Software are live and visibly checking (Checking band, Checked gauge, "Not checked yet" rows) in under 30 minutes, with the elapsed time per step recorded (NFR1), and the script fails if any step needs input beyond the documented values and credentials, and the script deletes the namespace when it finishes, pass or fail.
- Given the run, when it completes, then the timing is appended to a committed performance record, and a miss is raised as a blocking finding against the install path rather than accepted.
- Given the script, when it is invoked, then it runs as its own mise task outside the default `mise run check`, and is reusable by Epic 3 to add the agent install step.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|----|----|----|
| 1 | `mise-tasks/perf/minute-29.test.mjs` (pass, step fails, interrupt: namespace deleted; stdin closed); `cluster-context.test.mjs::perf:minute-29`; real run of `mise run perf:minute-29` (T6) | task unit + manual run | pass: `check:test-tasks` 78/78 (pass, miss, deploy, seed wait, port-forward, spec, no timings, late failure, INT and TERM cases); four real runs passed (2m 31s, 2m 26s, 2m 36s, 1m 51s), each namespace deleted |
| 2 | `minute-29.test.mjs` (pass row, miss row and exit 1, fail row); the committed row from T6 | task unit + manual run | pass: rows asserted by pattern (`miss`, `miss at <step>`, `fail at <step>` with the unfinished step, prepare not in Total); four `pass` rows in `perf/minute-29/record.md` |
| 3 | review: `mise run perf:minute-29` exists, `mise-tasks/check/_default` has no `perf` step, `playwright.config.ts` ignores the spec by default, and the agent step is one more `step()` in `minute-29.spec.ts` | review | pass: `playwright test --list` omits the spec unless `ARMOURY_E2E_MINUTE29=true`; the agent step is one more `STEPS` entry |

## Implementation Notes

- The namespace is `armoury-perf-<time>-<pid>-<random>`; `cluster-context.test.mjs` counts `armoury-perf-*` as the run's own.
- `ready` (`/api/v1/readyz` 200) runs in the spec as the first `STEPS` entry, after the task's port-forward, so no `curl` is needed.
- The spec writes `{steps, failed?, done?}`; the task needs `done`, so a spec that records nothing never passes.
- A failure after the 30 minutes is a `miss` ("not by 30 min"); before it, `fail at <step>`.
- Home polls only while software waits, so the spec reloads each view every 10 s until the deadline.
- Revision: `.git/HEAD` (the parent of the jj working-copy change); the task may not call `jj` or `git` (VAL-15 shims).

## Spec Change Log

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one goal: the measured install-to-posture gate). The epic context was compiled again because `EXPERIENCE.md` was newer; the jj snapshot put that file into the Story 2.11 closure change `rtkwrlkw`, before this planning change started.
- 2026-12-08 -- Unattended: three intent gaps took the recommended option, recorded as D1-D3 in Boundaries: an in-namespace seeded registry (not the public `ghcr.io/stefanprodan/podinfo`), the image build outside the timed install, and the record in `perf/minute-29/record.md`.
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, cryptography or tamper-evidence change; `flow.json` does not list 2.12), so no ATDD stage.
- 2026-12-08 -- Linear: tasks T1-T6 published as INF-273 to INF-278 under INF-42 (Todo, Epic 2 milestone); INF-42 moved to In Progress; `plan --check` exit 0 before and after.
- 2026-12-08 -- Build: T1-T6 done. Two real runs on the dev cluster passed (2m 31s and 2m 26s; prepare 1m 53s and 1m 42s not counted). The second run logged Home "0 of 6 checked (0%)" and Software "Not checked yet 10 — 10 are waiting their turn, all in seed-registry:5000"; both namespaces deleted (`okteto namespace list` shows no `armoury-perf-*`). Both rows stay in the record: the first run had no view logging, so it was run again.
- 2026-12-08 -- Build: `curl`-free readiness (the `ready` step in the spec) and a `done` flag in the timings file; neither changes an AC.
- 2026-12-08 -- Review 1 patch (rows 1-3, 5, 6, 9, 13, 15, 16, 19): a run that fails after the clock starts shows the step in progress as `(unfinished)` and a Total to the failure; past the budget it is `miss at <step>` (still a miss row with the blocking-finding message); test-only `ARMOURY_MINUTE29_BUDGET_MS`; SIGTERM adds no row (exit 143); cleanup ignores a second INT or TERM; 3 tries per `crane copy` and the seed logs on a failed wait; `until()` retries a refused navigation after 1 s; the Software gap row must name `seed-registry:5000`; the connection form must have exactly 3 selects; six new task test cases. A second worker applied them, because the implementation worker cannot be re-engaged.
- 2026-12-08 -- Review 1: `anthropic/claude-fable-5-2` answered HTTP 429 on two launches, so the four layers ran on the session model (review-model rule). 19 findings: 10 patched, 5 rejected as low, 4 false; none deferred.
- 2026-12-08 -- Build: the third real run (patched task) showed `okteto deploy` rebuilding all three images from cache inside the timed install ("Smart builds: git metadata unavailable"), against D2. `okteto deploy --no-build` fixes it: the fourth run deployed the chart with no build (install 1m 25s, total 1m 51s). The record header says that the three earlier rows include that cached rebuild; they stay as run.
- 2026-12-08 -- Build checks after the review patches: `mise run check` exit 0 (Vitest 514/514, api in sync); `mise run check:test-tasks` 78/78. The `mise run dev` deployment was not used: the story changes no product code, and its observable behaviour is the fresh-namespace run itself (four runs; `okteto namespace list` shows no `armoury-perf-*` namespace).
- 2026-12-08 -- Build done: spec `done`, sprint status `review`. Not pushed: the loop's close stage pushes `develop` and closes the story.
- 2026-12-08 -- Linear: INF-42 and INF-273 to INF-278 moved to In Review with activity notes (marker cycle `kuzpvxyz`); `plan --check` exit 0.
- 2026-12-08 -- Close stage: the dev loop was running (`/readyz` and `/api/v1/readyz` 200). In the dev pod, `web/playwright.config.ts`, `perf/minute-29/record.md`, `control-plane/src/main.rs` and `web/build/index.html` equal the local files (md5). The story changes no product code, so the deployment serves the final patch.
- 2026-12-08 -- Close checks on `kuzpvxyz` (`27f4fb43`): `mise run check` exit 0 (only the earlier lob R7 warnings); `mise run e2e` 53/53 (7.9 min); the minute-29 spec stays out of the default run.
- 2026-12-08 -- Push: `jj push --bookmark develop` (fast checks, test-tasks 78/78) moved `develop` from `b44a17272304` to `27f4fb4302dc`. After the push, jj reported "Failed to reset Git HEAD state" (a short `.git/index.lock`); `develop@origin` is `27f4fb43`, so the push is complete.
- 2026-12-08 -- CI run 48011504781 on `27f4fb4302dc`, attempt 1: `fast`, `cluster`, `codeql`, `e2e` and `ci-gate` succeeded. https://github.com/Infantry-Cloud/Armoury/actions/runs/48011504781
- 2026-12-08 -- Closed (closure record `qnryntoq`): `sprint-status.yaml` `done`; Linear INF-42 and INF-273 to INF-278 Done with activity notes (marker `done:27f4fb43`); `plan --check` exit 0. DW-81, DW-93, DW-94 and DW-97 move to new owners (Closure). Not pushed: the closure record goes out with the next push.
- 2026-12-08 -- Unattended: each deferred entry that the story owned moved to the owner that can settle it, because the run did not exercise it (Closure).

### Closure (2026-12-08)

Closed under `_bmad/custom/story-lifecycle.md` step 6 (plan `wlnumyzm`, implementation `kuzpvxyz`, closure record `qnryntoq`).

- Review: Build review layers (four layers on the session model after `anthropic/claude-fable-5-2` answered HTTP 429; 19 findings: 10 patched, 9 rejected, none deferred). Risk `normal`, so no Code Review or TEA test review stage. No required finding is open.
- Local gate on the final patch (`27f4fb4302dc`): `mise run check` exit 0; `check:test-tasks` 78/78; `mise run e2e` 53/53 on the dev deployment; four real `perf:minute-29` runs passed (1m 51s to 2m 36s).
- Push: `develop` moved from `b44a17272304` to `27f4fb4302dc`.
- CI: run 48011504781 (`27f4fb4302dc`) green on attempt 1, `ci-gate` with CodeQL. https://github.com/Infantry-Cloud/Armoury/actions/runs/48011504781
- Deferred work: none resolved, because the run settles none of the four. DW-81 (medium) moves to Daniel: read-only provider credentials, before `main` moves at the end of Epic 2. DW-93 (low) keeps only its path owner `control-plane/src/main.rs`. DW-94 (low) moves to Daniel: the Story 2.5 AC 3 decision through Correct Course. DW-97 (medium) moves to `control-plane/src/inventory/packages/npm.rs`, for Daniel's decision at the Epic 2 end.

## Review Triage Log

Review 1 (2026-12-08): four layers on the session model, because `anthropic/claude-fable-5-2` answered HTTP 429 on two launches. B = Blind Hunter, E = Edge Case Hunter, V = Verification Gap, A = Acceptance Auditor.

| # | Finding (layers) | Verdict | Evidence | Route |
|----|----|----|----|----|
| 1 | A miss or fail from `cleanup()` shows a Total of only the finished steps and drops the step in progress (B, E, A) | medium | a deploy timeout appended `miss \| 0m 00s` (`append_row` summed `steps` only) | patch: unfinished step, Total `now - start`, `miss at <step>` |
| 2 | The miss-after-deadline branch in `cleanup()` is untested; `budget_ms` cannot be set (B, V, A) | medium | V changed `result=miss` and the test still passed | patch: `ARMOURY_MINUTE29_BUDGET_MS`, test case |
| 3 | Seed and port-forward failures are untested; one failed `crane copy` blocks `kubectl wait` for 20 min (B, E, A) | low | `restartPolicy: Never` with the registry container still running keeps the Pod not Ready | patch: 3 tries per copy, seed logs on a failed wait, two test cases |
| 4 | The Revision column names the parent of the measured change (B, A) | low | `record.md` header already says "with jj, the parent of the working-copy change"; the task may not call jj | reject (documented; a fix needs jj in the task) |
| 5 | SIGTERM appends a fail row and exits 1 (B, E) | low | `trap 'exit 143' TERM` left `result` empty | patch: TERM as INT, exit 143, test case |
| 6 | `page.goto` outside the `try` in `until()` fails a step on one refused navigation (B, E) | low | the `catch` covered only `visible()` | patch: `goto` inside the `try`, 1 s pause on retry |
| 7 | A port-forward that dies mid-run is not restarted, so a Pod restart can give a false miss (E) | low | real, but a restart during install is rare and a false miss is loud, not a false pass; the fix adds a monitor | reject |
| 8 | `sprint-status.yaml` still says `in-progress` (B) | false | step 5 sets `review` when Build finishes | reject |
| 9 | The views can pass without the seeded registry in them (B) | low | `software` accepted any "Not checked yet" row | patch: the gap row must name `seed-registry:5000` |
| 10 | `bootstrapAdmin()` kubectl reads count in the sign-in step (B) | false | the operator reads the Secret too (chart `NOTES.txt`), so counting it is the customer step | reject |
| 11 | `okteto build` also builds `control-plane-dev`, which the deploy does not use (B) | false | `okteto deploy` builds every image of the `build` section that is missing, so leaving it out of prepare moves its build into the timed install | reject |
| 12 | All images checked before the views are read gives a false miss (E) | low | in both runs Home read "0 of 6 checked" right after connect; 10 SBOMs and the DB fetch take minutes | reject (unlikely; a false miss is loud) |
| 13 | A second Ctrl-C during cleanup can stop the namespace delete (E) | low | `trap - EXIT INT TERM` restored the default INT action | patch: `trap '' INT TERM` in cleanup |
| 14 | A failure just before the deadline is recorded as a miss (E, claim) | false | `cleanup()` runs within milliseconds of the failing command, and `until()` throws only at the deadline | reject |
| 15 | A run whose spec writes no timings is not tested to fail (V) | medium | V removed the `done` check and the test still passed | patch: `none` shim mode, `fail at spec` case |
| 16 | No test shows that prepare is not counted in Total (V, A) | medium | shim durations were all `0m 00s` | patch: 2 s `okteto build` shim, Total `0m 0[01]s` |
| 17 | Interrupt is tested only during `okteto deploy` (A) | low | Ctrl-C sends SIGINT to the whole process group, so the task's INT trap fires during the spec too | reject |
| 18 | AC-to-test row 3 says `step()`, the code has `STEPS` (A) | low | the fix edits this spec; the row's result already says "one more `STEPS` entry" | reject (spec edit) |
| 19 | The connect form check counts only `input, textarea` (A) | low | a new required `select` would pass | patch: `select` count 3 |

## Verification

**Commands:**
- `mise run check:test-tasks` -- expected: all pass, including `minute-29.test.mjs`
- `mise run check` -- expected: exit 0 (`pins`, `lob`, web lint)
- `mise run perf:minute-29` -- expected: exit 0, one new `pass` row, the namespace gone (`okteto namespace list`)
