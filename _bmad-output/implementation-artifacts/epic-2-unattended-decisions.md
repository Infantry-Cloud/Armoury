# Epic 2: unattended decisions and open deferred work

The BMAD loop wrote this report on 2026-12-08 (`/bmad-decisions 2` writes it again).
Daniel reviews it at the epic end (retro DD-2). Each decision is in the spec Change Log or review findings.

## Unattended decisions

### Story 2.1: Tamper-evident evidence ledger

Spec: `_bmad-output/implementation-artifacts/spec-2-1-tamper-evident-evidence-ledger.md` (high risk)

- 2026-12-04 -- Unattended: kept all goals at the step-1 scope check. The SeaweedFS policy (AC 9) and the storage health (AC 10) could ship alone, but the ACs in `epics.md` set the story scope, and a split needs Correct Course.
- 2026-12-04 -- Unattended: kept the full spec (5,546 tokens, above the 4,000 target). Reason: the ten ACs are copied verbatim (about 1,700 tokens) and a split needs Correct Course. Risk: a long spec for the implementation agent; the Code Map and the task-to-AC links keep it navigable.
- 2026-12-04 -- Unattended: Open Questions 1-3 answered with the recommended option (new auditor `GET /api/v1/health`; `armoury store-check` for the e2e S3 write; "volume size not readable" in air-gapped mode). Recorded under Decisions.
- 2026-12-04 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop"). Status `ready-for-dev`. High risk: the next step is `bmad-testarch-atdd` with this spec path; Build resumes after it.
- 2026-12-04 -- Unattended: Create mode, AI generation and sequential execution taken at the ATDD menus (the first or recommended option each time).
- 2026-12-04 -- Unattended: the review fixes go into a new migration 0007 instead of 0004 and 0005, because the dev database applied those (forward-only migrations). The ATDD chart test forbids `matchExpressions`, so AC 9 uses a dedicated label instead of excluding the CronJob.
- 2026-12-04 -- Unattended: tail removal (verification `intact` after the newest entries are removed) deferred into DW-72 (Story 9.7): the fix needs an anchor outside the ledger, which the spec does not settle.
- 2026-12-04 -- Unattended: the diff has 8,724 lines (limit 3,000). Taken: chunk by file group, with all groups in this session, because the loop has one Code Review stage. Generated code, `Cargo.lock` and the Linear manifest were left out of the reviewed diff.
- 2026-12-04 -- Unattended: "Apply every patch" taken for the 25 patch findings. The decision-needed finding (fold 0007 and 0008 into 0004 and 0005) has no recommended fix, so it is deferred to DW-78. The partition TRUNCATE fix is a new migration 0008, because the dev database applied 0007.
- 2026-12-05 -- Unattended: Create mode taken at the test review menu (the first option). The review set is the test files of the story range; the registry severities were not lowered for the month change, which the code review rejected as low.
- 2026-12-05 -- Unattended: the workers disagreed on registry row M4 (ungrouped `node:test` files). Ruled "not fired" from a measured failure output of `node --test` (the file is printed with each failure); recorded in the report.
- 2026-12-05 -- Unattended: the Build review layers read only this stage's diff (`8255df272a2c..vylvxnps`, the spec left out), not the range from `baseline_commit`. Reason: Code Review and the test review already read the full story range; this stage changes 10 test files.
- 2026-12-05 -- Unattended: Create mode taken at the test review menu (the first option). The report recommendation (Approve with Comments) comes from the registry rows only. The story verdict follows the team policy: the AC 7 finding has no registry row, and its severity (medium) is the one that the Build review gave to "paging past 1,000 entries is not tested" (Review Triage Log, row 1).
- 2026-12-05 -- Unattended: the M2 finding in `control-plane/src/httpapi/tests.rs` (an earlier Story 1.3 test) is a patch for this pass and not a deferred entry: the fix is one constant. The M3 and L6 findings in Story 1.2 tests stay in DW-79.
- 2026-12-05 -- Unattended: the Build review layers read only this stage's diff (`04fc9f23e8d1..zswzzomw`, the spec left out), as in iteration 2. Reason: Code Review and two test reviews already read the full story range; this stage changes 4 test files.
- 2026-12-05 -- Unattended: Create mode taken at the test review menu (the first option). Six subagents on `anthropic/claude-fable-5-2`: four dimension workers and two AC reviewers (AC 1 to 6, AC 7 to 10 with the fixes of the second review).
- 2026-12-05 -- Unattended: the five low items of the AC check stay low and go to DW-80. Reason: each one needs a product change that nobody makes by accident (a page checked alone, `endPort` on the rule, `suspend: true`), and each AC clause has an assertion that fails for the plain mistake. The second review rated a plain mistake that passed (a loop that stops after one page) as medium. No Build pass follows a `passed` verdict, so the ledger is the owner of the items.
- 2026-12-05 -- Unattended: no checkpoint or question came up in the close stage.
- 5 · B5, E6, A1 · Removing the newest entries still verifies `intact` · medium · defer · Real; the fix needs an anchor outside the ledger, which the spec does not settle. Unattended: deferred into DW-72 (Story 9.7).
- [x] [Review][Decision] Fold migration 0007 (and 0008) into 0004 and 0005 before `main` moves (B) — 0005 keeps four function bodies that 0007 replaces, and the 0004 NOTE on the default revoke is wrong. A fold needs a reset of each database that applied 0004 to 0007; sqlx refuses a changed applied migration. The reviewer gave no recommended fix. Unattended: deferred to DW-78 for Daniel; the forward-only decision of Build stays.

### Story 2.2: Connect a container registry and enumerate its images

Spec: `_bmad-output/implementation-artifacts/spec-2-2-connect-a-container-registry-and-enumerate-its-images.md`

- 2026-12-05 -- Unattended: kept all goals at the step-1 scope check (one user goal; the ACs in `epics.md` set the scope, and a split needs Correct Course).
- 2026-12-05 -- Unattended: kept the full spec (about 4,600 tokens, above the 4,000 target). Reason: the five ACs are copied verbatim and the three provider APIs need their names in the plan; a split needs Correct Course.
- 2026-12-05 -- Unattended: the intent gaps (empty Home action, master key source, catalog client, provider detection, prefix syntax, delete semantics, air-gapped endpoints, risk) took the recommended option; recorded under Decisions.
- 2026-12-05 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-05 -- Unattended: the Build review ran on a diff without generated code, `Cargo.lock` and the Linear manifest (`/tmp/story-2-2-review.patch`, 311 kB). 57 findings triaged (Review Triage Log): 45 patched, 6 rejected, 3 deferred into DW-82 and DW-84, 1 table correction; no loopback, because each fix stays inside the frozen intent.
- 2026-12-05 -- Unattended: the implementation subagent could not be continued (the subagent tool has no resume action), so a fresh worker applied the review patches from the triage list.
- 2026-12-05 -- Unattended: the I/O matrix row "Edit a failing connection" names `jobs().retry`; the patch cancels the waiting job and inserts a fresh one in the same transaction, which keeps the row's outcome (the job runs now, one job per connection) and resets the backoff (row 29). The frozen block is unchanged.
- 2026-12-05 -- Unattended: the red `codeql` job was fixed in the close stage instead of stopping it, because each result was a test-code defect with a fix that keeps every assertion (story-lifecycle.md "Gate and CI": a red check is a defect to fix).

### Story 2.3: Central SBOM generation with Syft

Spec: `_bmad-output/implementation-artifacts/spec-2-3-central-sbom-generation-with-syft.md`

- 2026-12-05 -- Unattended: kept all goals at the step-1 scope check (one user goal; the four ACs in `epics.md` set the scope).
- 2026-12-05 -- Unattended: the intent gaps (where `sbom_failed` is visible, the meaning of "keyed by digest", the worker default, the scratch volume and limits, the platform of a multi-platform index, risk) took the recommended option; recorded under Decisions. Spec about 3,500 tokens, inside the 4,000 target.
- 2026-12-05 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-05 -- Unattended: review finding G1 (no `linux/amd64` variant) touched the frozen Argv rule; it took the recommended fix (read the manifest, then pick the platform) instead of a loopback, because the rule's stated purpose (the same SBOM on every node for a multi-platform index) holds and only images that failed before now get an SBOM. The frozen block is unchanged.
- 2026-12-05 -- Unattended: the review patches were applied by a fresh worker (the subagent tool has no resume action). Its `cargo fmt --all` reformatted the generated server crate; `mise run gen:api` rewrote it, and the diff of `httpapi/server/generated`, `auth/generated` and `web/src/lib/api` is empty again.
- 2026-12-05 -- Unattended: 4 findings deferred into existing entries (DW-86 scratch eviction, DW-40 proxy and CA for Syft, DW-81 exchanged-token redaction) and one new entry from the dev check (DW-87: signatures and attestations enumerated as images); 4 rejected; the rest patched (Review Triage Log).
- 2026-12-05 -- Unattended: the close stage stopped at the red `ci-gate` (the "Unattended loop" rule: stop and report when a stage cannot finish without a green check). Rejected options: a third push (the volume is still full, and only one push per close), a workflow step that deletes the shared cache (a CI design and devops/arc change), and `done` on a red result. The infrastructure defect is DW-88 (high, owner Daniel). After Daniel frees the volume and reruns run 47512902105 green, the close stage resumes: `sprint-status.yaml` and Linear `done`, CI run record, deferred-work close, `mise run clean`.
- 2026-12-05 -- Unattended (continue message): checked again through the GitHub Actions MCP; no new run or rerun exists, and run 47512902105 is still red. The recommended option stays "stop and report": the agent has no write access to Actions and no permission to clear the devops/arc cache volume (AGENTS.md D3), and the rule never allows `done` on a red result.
- 2026-12-05 -- Unattended (second continue message): no new run or rerun; run 47512902105 is still red (attempt 1). Same decision: the stage stays stopped at the DW-88 blocker.
- 2026-12-06 -- Daniel grew the ARC cache PVC `arc-runners-cache` from 20Gi to 60Gi (GitOps `devops/arc/values.yaml`, his push); Argo CD `arc-ops-microcloud-k8s` Synced and Healthy; `/cache` 60G, 21G used. DW-88 lowered to medium (pruning still open). Unattended: the agent cannot rerun a job (read-only Actions access), so it pushed `develop` forward to this record change (`zwtslqut`) for a new `ci-gate` run (jj-vcs.md: after a red job, push `develop` again).

### Story 2.4: Uniform vulnerability scanning of stored SBOMs

Spec: `_bmad-output/implementation-artifacts/spec-2-4-uniform-vulnerability-scanning-of-stored-sboms.md`

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal; the nine ACs in `epics.md` set the scope).
- 2026-12-06 -- Unattended: N1, N2, N3 and N10 took the recommended decisions, recorded in `architecture.md` ("Aliases, key ID and severity") and approved under Daniel's standing approval for the unattended loop; they rest on Grype 0.122.1's `normalizeByCVE` and on a real run against a stored SBOM (podinfo and node:18-alpine; about 100 MB and 3 s per scan; v6 DB 3.5 GB unpacked).
- 2026-12-06 -- Unattended: the other intent gaps (where "reported" shows, finding provenance through the scan row, DB version and folder, feeds volume, workers, DB age check off) took the recommended option; recorded under Decisions. Spec about 3,980 tokens, inside the 4,000 target.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-06 -- Unattended: the review patches were applied by a fresh worker (the subagent tool has no resume action). Groups G1 to G8 patched (Review Triage Log); 3 findings deferred into DW-40, DW-86 and the new DW-89; 7 rejected.
- 2026-12-06 -- CI run 47652201851 on `1b2f6ea248dc` is red: `fast`, `cluster` and `codeql` succeeded; `e2e` failed, so `ci-gate` failed. The one failed test (`a11y.spec.ts:297`) stopped at its first `kubectl` call: the CI test container could not resolve the cluster API host (DNS `i/o timeout`). The other 41 tests and `e2e-airgap` passed; recorded as DW-91 (low). The `build` run 47652201932 succeeded. Unattended: the agent cannot rerun a job (read-only Actions access), so it pushed `develop` forward to this record change for one new `ci-gate` run, as in the Story 2.3 close. The story stays open until `ci-gate` is green.

### Story 2.5: Continuous onboarding within one hour

Spec: `_bmad-output/implementation-artifacts/spec-2-5-continuous-onboarding-within-one-hour.md`

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal; the three ACs in `epics.md` set the scope). The epic context was compiled again: `architecture.md` changed after it (Story 2.4 N1 to N10).
- 2026-12-06 -- Unattended: the intent gaps (backlog as a SQL function, the estimate rule, scope changes mark artifacts removed, `images_found` counts present artifacts, a ledger entry per removal and return, a run at leader start) took the recommended option; recorded under Decisions and Always. Spec about 3,100 tokens, inside the 4,000 target.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage.
- 2026-12-06 -- Unattended: the review patches were applied by a fresh worker (the subagent tool has no resume action). Groups P1 to P5 patched (Review Triage Log); B4, A1 (rest) and E14 deferred as DW-92, DW-93 and DW-94; 15 findings rejected. E14 took the recommended option: keep the spec rule (a run that ends `Missing` marks nothing), so a permission change never writes false `artifact.removed` evidence; Daniel can reopen it through DW-94.
- 2026-12-06 -- Fix (change `wtwswxmk`, not pushed): the served tests re-enumerate every 10 s (`tests/blackbox/onboarding.rs::every_ten_seconds`); assertions and the 60 s limits are unchanged. The AC 1 test row now reads "interval `10s`". `mise run check:fast` exit 0. `check:test-db` 103/104: `onboarding_runs::a_tick_keeps_a_waiting_jobs_backoff` got a create 500 from a pool timeout 7.4 s after its server started (DW-90, start-up window). Unattended: stopped the close stage, because the rest is the DW-90 pool sizing in `postgres/mod.rs`, a production change outside this story's scope; no second push on a suite known to be flaky. Sprint status stays `review`; Linear stays In Review.
- 2026-12-06 -- Unattended: the loop resumed the close stage and took the recommended option, "fix DW-90 in this stage" (DW-90's owner is the next change to `postgres/mod.rs`). Change `wtwswxmk`: the application pool has one connection per job worker plus 8 shared (`postgres::pool_size`, was 5), the acquire timeout is 10 s (was 3 s), and `readyz` bounds its database check at 3 s itself (`health::DATABASE_TIMEOUT`), so the probe timing is unchanged. The test Pod allows `max_connections=400` with a 2Gi memory limit; the chart README states the connection count for an external database.
- E14, A2 · A listed repository that answers 404 never gets its artifacts marked · low · True by the spec rule: the run ends `Missing`, the connection shows `not_found` naming it, and nothing is removed (UX: an unreachable source removes nothing); GHCR answers 401 for a name it lacks · reject; Unattended decision, DW-94

### Story 2.6: Package feed connections — npm and PyPI

Spec: `_bmad-output/implementation-artifacts/spec-2-6-package-feed-connections-npm-and-pypi.md`

- 2026-12-06 -- Unattended: kept all goals at the step-1 scope check (one user goal: package feeds as connections; the five ACs set the scope).
- 2026-12-06 -- Unattended: intent gaps (filter field, PyPI file choice, Syft cataloger flag, URL default by `air_gapped`, kind immutable, Basic or anonymous only, the caveat's place) took the recommended option; recorded under Decisions and Always.
- 2026-12-06 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 3,450 tokens, inside the 4,000 target.
- 2026-12-06 -- Unattended: the review patches (P1 to P7) were applied by a fresh worker (the subagent tool has no resume action). 23 patch rows in 7 groups; B11 deferred as DW-97 (medium, unverified); 11 findings rejected (Review Triage Log). Known limit: a tar entry whose pax `size` differs from its header size is refused as unreadable by the raw pass.
- 2026-12-07 -- Unattended: the agent cannot rerun a job (read-only Actions access), so it pushes `develop` forward to this record change for one new `ci-gate` run, as in the Story 2.3 and 2.4 closes. Rejected: a longer wait in the two tests in this stage (they belong to Stories 2.4 and 2.5, and the slowdown was the runner, not this story); `done` on a red result.

### Story 2.7: Package feed connections — Maven, Cargo and Go modules

Spec: `_bmad-output/implementation-artifacts/spec-2-7-package-feed-connections-maven-cargo-and-go-modules.md`

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: JVM, Rust and Go packages covered; the three ACs set the scope).
- 2026-12-07 -- Unattended: intent gaps (Maven group listing, Go digest, known-version reuse, DW-95 out of scope) took the recommended option; recorded under Decisions.
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 3,500 tokens, inside the 4,000 target.
- 2026-12-07 -- Unattended: triage row 4 (the Cargo crate or Go module itself is not in its SBOM) is decision-needed with no recommended fix inside the ACs; deferred as DW-100 (high, Daniel's decision at the Epic 2 end). AC-to-test row 3 now names the seeded dependents.
- 2026-12-07 -- Close stage re-run (loop): the dev loop was not running (`localhost:8080` refused), so `mise run dev` started it again; then `/api/v1/readyz` 200 (schema 15), and a refused POST without its body answered 401 after 2.1 s (the final patch). `mise run check` exit 0 (test-rust 188/188, web 418/418, api in sync); `mise run e2e` 43/43. `develop@origin` is `7a97b0830819`, and `ci-gate` of run 47845062946 (attempt 3) is green on it, so no new push; the closure record `xsxxvkkt` goes out with the next push. Linear INF-37 and INF-241 to INF-246 read Done. Unattended: the stage started the stopped dev loop instead of a stop, because AGENTS.md says to fix an unhealthy loop first.

### Story 2.8: OCI artifacts beyond container images

Spec: `_bmad-output/implementation-artifacts/spec-2-8-oci-artifacts-beyond-container-images.md`

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal).
- 2026-12-07 -- Unattended: intent gaps (gap shown as data until 2.9, signatures as gaps, one `GET` per new digest) took the recommended option; recorded under Decisions.
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal`, so no ATDD stage. Spec about 2,800 tokens, inside the 4,000 target.
- 2026-12-07 -- Close stage: the dev loop was not running (`localhost:8080` refused), so `mise run dev` started it again. Unattended: the stage started the stopped dev loop instead of a stop, because AGENTS.md says to fix an unhealthy loop first. Then `/api/v1/readyz` 200 (schema 16); the files synchronised and `cargo run` found the build fresh, so the deployment serves `d644dd73`.

### Story 2.9: Home summary — checking, coverage and freshness

Spec: `_bmad-output/implementation-artifacts/spec-2-9-home-summary-checking-coverage-and-freshness.md`

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: the Home summary).
- 2026-12-07 -- Unattended: intent gaps took the recommended option and are recorded under Decisions (O18 placement, the AC 5 one-liner deferred, gap and summary copy, the Connections label).
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change; `flow.json` does not list 2.9), so no ATDD stage. Spec about 3,100 tokens, inside the 4,000 target.

### Story 2.10: Home — Needs attention and open issues by severity

Spec: `_bmad-output/implementation-artifacts/spec-2-10-home-needs-attention-and-open-issues-by-severity.md`

- 2026-12-07 -- Unattended: kept all goals at the step-1 scope check (one user goal: the issues on Home).
- 2026-12-07 -- Unattended: Q2 and Q4 (AC 1, AC 2) took the recommended option and are recorded in `architecture.md`, `EXPERIENCE.md` and `DESIGN.md` and under Decisions; Open item 18 (summary rows not links) and the fix words also took the recommended option.
- 2026-12-07 -- Unattended: kept the full spec (about 3,300 words-based tokens, 4,100 by characters; at the 4,000 target edge, one goal).
- 2026-12-07 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change; `flow.json` does not list 2.10), so no ATDD stage.

### Story 2.11: Software list and software detail

Spec: `_bmad-output/implementation-artifacts/spec-2-11-software-list-and-software-detail.md`

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one user goal: the Software surface). The epic context was compiled again because planning artifacts were newer.
- 2026-12-08 -- Unattended: O4, Open items 15, 18, 28 and 32, the step count, row line 2, DW-108 and DW-110 took the recommended option (Decisions) and are recorded in `EXPERIENCE.md`.
- 2026-12-08 -- Unattended: kept the full spec (about 3,500 word-based and 4,700 character-based tokens, above the 4,000 target; one goal, and the verbatim ACs are about 1,100).
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no auth, crypto or tamper-evidence change: Check again uses the existing ledger append; `flow.json` does not list 2.11), so no ATDD stage.

### Story 2.12: Prove minute 29 — scripted install-to-posture run

Spec: `_bmad-output/implementation-artifacts/spec-2-12-prove-minute-29-scripted-install-to-posture-run.md`

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one goal: the measured install-to-posture gate). The epic context was compiled again because `EXPERIENCE.md` was newer; the jj snapshot put that file into the Story 2.11 closure change `rtkwrlkw`, before this planning change started.
- 2026-12-08 -- Unattended: three intent gaps took the recommended option, recorded as D1-D3 in Boundaries: an in-namespace seeded registry (not the public `ghcr.io/stefanprodan/podinfo`), the image build outside the timed install, and the record in `perf/minute-29/record.md`.
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, cryptography or tamper-evidence change; `flow.json` does not list 2.12), so no ATDD stage.
- 2026-12-08 -- Unattended: each deferred entry that the story owned moved to the owner that can settle it, because the run did not exercise it (Closure).

### Story 2.13: Prove the scale anchor — initial-evaluation load test

Spec: `_bmad-output/implementation-artifacts/spec-2-13-prove-the-scale-anchor-initial-evaluation-load-test.md`

- 2026-12-08 -- Unattended: kept all goals at the step-1 scope check (one goal: the measured scale-anchor gate). The Epic 2 context was valid (newer than every planning artifact).
- 2026-12-08 -- Unattended: six intent gaps took the recommended option, recorded as D1-D6 in Boundaries: fleet size (300 × 10 from 30 real bases), a run to completion, default chart values, an in-cluster probe at Home's 10 s cadence, tool costs from new log fields, and measure-and-raise without tuning.
- 2026-12-08 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Risk `normal` (no authentication, authorisation, cryptography or tamper-evidence change; `flow.json` does not list 2.13), so no ATDD stage. The advisor answered HTTP 429, so the plan went on without it.
- 2026-12-08 -- Unattended: the throughput miss is recorded and raised, not tuned (D6). The story's ACs are met as measure-and-raise: the record holds the miss and DW-111 blocks it.
- 2026-12-08 -- Unattended: the story closes with the throughput miss open as DW-111 (high, blocking, owner Daniel), because the ACs ask for a miss to be recorded and raised, not fixed (AC 3, D6). Each other deferred entry that the story owned moved to the owner that can settle it, because the stopped run could not (Closure).
- 2026-12-08 -- Unattended: epic end trace (`bmad-testarch-trace`, Create mode, the first option): the gate decision for Epic 2 is FAIL by the deterministic rules (P0 16 of 23 FULL, P1 20 of 28, all 44 of 64; DW-111 and DW-100 open), so no commands for `main` and the tag are shown. New findings are DW-112, DW-113 and DW-114. Report: `_bmad-output/test-artifacts/traceability/epic-2-trace.md`.

## Open deferred work from this epic

| ID | Severity | Owner | Summary |
| --- | --- | --- | --- |
| DW-72 | medium | Story 9.7 | Ledger verification after the archive of old partitions |
| DW-73 | low | Story 9.1 | History tables have no index for point-in-time reads |
| DW-76 | low | Story 4.8 (the next scale-anchor run, on a fully evaluated fleet) | Ledger verification reads the ledger three times and queues its callers |
| DW-78 | low | Daniel (decision before `main` moves at the end of Epic 2) | Evidence migrations 0004 to 0008 keep replaced definitions |
| DW-79 | medium | `mise-tasks/check/chart.test.mjs`, `control-plane/tests/migrate.rs`, `mise-tasks/check/api.test.mjs`, `mise-tasks/check/chart-external.test.mjs` (the next change that touches each) | Story 1.2 tests with several subjects in one test, and two unexplained floors |
| DW-80 | low | `control-plane/tests/evidence_verification.rs` (Story 9.7, with DW-72), `mise-tasks/check/chart-evidence.test.mjs`, `control-plane/tests/blackbox/mod.rs` (the next change that touches each) | Story 2.1 tests: five low gaps from the third test review |
| DW-81 | medium | Daniel (read-only ECR, Artifact Registry and Docker Hub credentials, before `main` moves at the end of Epic 2) | Provider APIs are proven against stubs only |
| DW-84 | medium | `control-plane/src/inventory/registry/` (the next change that touches it) | Enumeration reads one digest at a time |
| DW-86 | low | Story 4.1 (the Grype DB download, staging and its storage) | One SBOM run holds the whole SBOM in memory, per connection |
| DW-88 | medium | Daniel (GitOps devops/arc, the ARC shared cache volume) | The ARC runner cache volume fills up and nothing prunes it |
| DW-89 | low | Story 4.9 (end-of-life data for packages) | Grype's coverage alerts are not kept |
| DW-91 | low | `web/e2e/cluster.ts` (`kubectl`), the next change that touches it | An e2e test fails when the CI test container cannot resolve the cluster API host |
| DW-93 | low | `control-plane/src/main.rs` (`RESCUE_AFTER`), the next change that touches it | A job left running by a hard kill still delays its connection's re-enumeration |
| DW-94 | low | Daniel (decision on Story 2.5 AC 3, through Correct Course, at the end of Epic 2) | A listed repository that answers 404 keeps its artifacts present |
| DW-95 | medium | `control-plane/src/inventory/packages/mod.rs` (the next change to feed auth) | Package feeds that need a bearer token cannot be connected |
| DW-96 | low | `control-plane/src/inventory/packages/` (`archive::LOCK_FILES`, the `go` below 1.17 caveat) and `control-plane/src/scan/` (a model's scan), the next change that touches them | An sdist-only PyPI version without `egg-info` gets an SBOM with no package |
| DW-97 | medium (unverified) | `control-plane/src/inventory/packages/npm.rs` (a check of a large scope on `registry.npmjs.org`), for Daniel's decision at the Epic 2 end | npm scope paging over search may miss reordered names |
| DW-99 | low | `control-plane/src/inventory/packages/{maven,go,measure}.rs` (the next change that touches them) | A Maven or Go version without a measurable digest is left out with only a warning |
| DW-100 | high | `control-plane/src/inventory/sbom/` (the package SBOM), for Daniel's decision at the Epic 2 end | A Cargo crate or Go module version is not itself in its SBOM, so its own vulnerabilities are not found |
| DW-102 | low | `web/e2e/sign-in.spec.ts` (the next change to the e2e specs or the app start) | The first page load of an e2e test sometimes does not render within 5 s on the dev deployment |
| DW-104 | low | `control-plane/src/inventory/sbom/` (the next change that touches it) | `unsupported` SBOM jobs wait in the Syft queue and count in the backlog |
| DW-105 | low | `control-plane/tests/oci_artifacts.rs` (the next change that touches it) | Story 2.8 rules without a test |
| DW-106 | low | `control-plane/src/inventory/registry/media.rs` (the next change that touches it) | An empty index or an unreadable manifest still goes to Syft as an image |
| DW-107 | medium | Story 3.2 (agent install one-liner) | Empty Home has no copy-paste one-liner to connect a registry |
| DW-109 | medium | Story 4.8 (the next scale-anchor run: the read p95 on a fully evaluated fleet) | The issue reads compute every finding group on each request |
| DW-111 | high | Daniel (blocking finding: decide through Correct Course before `main` moves at the Epic 2 end; R11) | Initial evaluation misses the 18-hour gate at the scale anchor (Grype costs about 67 s per scan) |
| DW-112 | medium | Daniel (decision at the Epic 2 end), then `okteto.yaml` (the `test.e2e` spec list) | Three Epic 2 Playwright spec files do not run in `ci:e2e` |
| DW-113 | medium | Daniel (decision at the Epic 2 end: one test change before `main` moves, or a waiver); G7 and G14 go to Stories 4.3, 5.3 and 7.4 | Epic 2 trace: acceptance-criterion clauses without a test |
| DW-114 | medium | Daniel (Correct Course on `epics.md`, at the Epic 2 end) | `epics.md` differs from the decided product for Story 2.9 AC 3 and Story 2.11 AC 1 |

Totals: 86 unattended decisions; 29 open deferred entries; 13 stories in the epic.
