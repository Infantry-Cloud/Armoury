---
title: 'Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent'
type: 'feature'
created: '2026-12-10'
status: 'done'
baseline_commit: '28377a2d9743e508e59bf9de74a385a063b39a8f'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '3-6-runtime-coverage-on-home-and-software-and-minute-29-with-the'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-3-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Software splits into Deployed and Not deployed (Story 3.5), but nothing says how complete that runtime picture is: Home does not show how many clusters report, a quiet cluster's copies look current, and running digests that match no source are invisible in the posture.

**Approach:** Extend the posture answer with runtime coverage (cluster states, running, matched, unmatched and unresolved counts), two gap kinds and their caveats; mark a quiet cluster's copies "as of" its last heartbeat in Software; show "N clusters reporting" on Home's freshness strip; extend the minute-29 run with the agent install.

## Boundaries & Constraints

**Always:**
- One state rule: a cluster's connection comes from `agentgw::Config::connection` (stale after `staleAfter`, disconnected after `disconnectedAfter`, the Helm values); `main.rs` passes the agent port's `Config` to `Posture` and `Software`. One match rule: `inventory::running_match` / `links` (Story 3.5).
- Running counts use open rows in clusters that are not revoked (a copy, Story 3.5). Runtime data shows only after any agent has reported (a row in `agentgw.heartbeats`); before that, the posture and Software answers are as today.
- "As of" is a time, never a removal: a quiet cluster's rows still count as copies.

**Never:**
- No change to the agent, the report path, the match rule, the cluster states or the stored rows. No new migration unless a measured query needs an index. No retention (DW-126, Story 9.7). No platform-digest matching (DW-133).

**Decisions (unattended, 2026-12-10; Daniel can reverse each):**
- **API:** `Coverage.runtime` (`RuntimeCoverage`, present after any agent has reported): `reporting`, `stale`, `disconnected` (enrolled clusters by state); `running`, `matched`, `unmatched` (distinct running digests; `running` = `matched` + `unmatched`); `unresolved` (running containers without a digest).
- **Gaps:** `GapKind` adds `not_reporting` (one per enrolled cluster that is `stale` or `disconnected`; new `cluster` (`GapCluster`: `cluster_id`, `name`); `since` = its last heartbeat, absent before the first; `count` = its copies) and `unmatched` (`count` = unmatched digests). Order: after `unreachable`, `not_reporting` then `unmatched`. Both link to Settings → Connections.
- **Caveats:** "The cluster prod-eu-west has not reported since <time>; its 4 running containers are as of then." ("…has not reported yet." before a heartbeat); "37 running image digests match no image from a connected source."; "3 running containers have no image digest, so they match no software."
- **As of:** `ArtifactDeployment.as_of` (the earliest last heartbeat among the `stale` or `disconnected` clusters where it has copies) and `RunningLocation.as_of` (its cluster's last heartbeat while that cluster is `stale` or `disconnected` and the location has copies). A cluster without a heartbeat gives no `as_of` (as `stale_as_of` of the containers API).
- **Words:** strip item "2 clusters reporting", or "1 of 2 clusters reporting" in amber with the dot and clock when any enrolled cluster is not reporting; term "agents"; no heartbeat on the strip. Gap `unmatched`: heading "Running, not matched", sentence "37 running fingerprints we can't match to any connected source. Their issues are unknown, not absent." Gap `not_reporting`: heading "Can't be updated right now", sentence "prod-eu-west has not reported for 2 h. Its 4 running copies show what we knew then. Anything started or stopped since then is unknown, not absent." ("prod-eu-west's agent has not reported yet." before a heartbeat). Software line 2 "As of 14:02 · prod-eu-west · 4 copies" in amber with the clock; Where it runs "prod-eu-west/payments/payments-api · 4 copies · as of 14:02".
- **Minute 29:** `okteto.yaml` deploy adds `--set agent.enrollment.token="${ARMOURY_AGENT_TOKEN:-}"` (empty: as today). Prepare (not counted) also starts `seed-workload`: podinfo 7.0.0 from its public source by its linux/amd64 manifest digest, the digest the seed copies. New timed steps: `agent` (Settings → Connections, Add a cluster `minute-29`, the token from the one-liner, then `okteto deploy --no-build --wait --var ARMOURY_AGENT_TOKEN=<token>`, the Helm install through Okteto) and `runtime` (Home: "1 cluster reporting" and the `unmatched` gap row; Software: "Deployed 1", line 2 "minute-29 · 1 copy").

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior |
|----------|--------------|---------------------------|
| No agent yet | No heartbeat row | No `coverage.runtime`, no runtime gap, caveat or strip item |
| All reporting | 2 enrolled clusters, fresh heartbeats, every digest matched | `reporting 2`; no runtime gap or caveat; strip "2 clusters reporting" |
| Quiet cluster | Heartbeat 2 h old, 4 copies | `disconnected 1`; `not_reporting` gap (count 4, since); caveat; its software `as_of`; still Deployed |
| Pending, revoked | Pending or revoked cluster | Not counted in any state; a revoked cluster's rows are not running |
| Unmatched | 3 rows, 2 distinct unmatched digests | `unmatched 2`; gap count 2; caveat |
| Unresolved | Running row without a digest | `unresolved 1`; caveat; no gap row |

</frozen-after-approval>

## Code Map

- `control-plane/src/posture/{mod.rs (answer :79, gaps :131, caveats :217), store.rs (read :76; one repeatable-read snapshot)}` -- add the runtime read (cluster rows with their quiet time, the distinct running digests by `running_match`, unresolved count, each quiet cluster's copies) to `Facts`; mapping in a new `posture/runtime.rs` (mod.rs is 283 lines). `Posture::new` takes `agentgw::Config`.
- `control-plane/src/agentgw/{mod.rs (Config :68, connection :89), store.rs (COLUMNS :13, quiet_us)}` -- reuse; do not change the rule.
- `control-plane/src/inventory/software/{deployment.rs (runtime :38, COLUMNS :55, deployment :69, locations :101), store.rs, mod.rs}` -- `as_of` per digest and per location: needs `stale_after` (the `runtime()` CTE and `locations` take its seconds); `Software::new` takes `agentgw::Config` or the threshold.
- `control-plane/src/main.rs:229-231`, `control-plane/src/httpapi/tests.rs:85-87` -- wiring.
- `api/openapi.yaml` -- `Coverage` :1791, `GapKind` :1685, `PostureGap` :1696, `ArtifactDeployment` :2191, `RunningLocation` (after :2245); then `mise run gen:api`.
- Web: `web/src/lib/posture/posture.ts` (`gapLink`, `gapSentence`, `gapHeading`, `freshnessItems`), `lib/posture/Gaps.svelte`, `lib/messages/home.ts`, `lib/software/{deployment.ts (deploymentWords, runningPaths), software.ts (secondLine :166)}`, `lib/messages/software.ts` (`asOf` :63), `routes/(app)/software/SoftwareList.svelte` (`data-as-of` :92), `SoftwareOverview.svelte`; `lib/design/FreshnessStrip.svelte` (an item without an age).
- Tests: served `control-plane/tests/` with helpers `blackbox/deployment.rs` (`cluster`, `heartbeat`, `running`, `fleet`) and `blackbox/posture.rs`; declare new files in `tests/database.rs`. `software_deployment.rs:39` ages DEV's heartbeat 2 h, so its `deployment` gains `as_of`. Web: `lib/posture/posture.test.ts`, `routes/(app)/home.test.ts` + `home-fixtures.ts`, `lib/software/software.test.ts`, `routes/(app)/software/{software-deployment.test.ts, software-detail.test.ts}`.
- Minute 29: `mise-tasks/perf/minute-29` (prepare :124), `web/e2e/minute-29.spec.ts` (`STEPS` :104; `e2e/cluster.ts` has `kubectl`), `perf/minute-29/{seed-registry.yaml, record.md}`, `okteto.yaml` deploy; `mise-tasks/perf/minute-29.test.mjs` must stay green. The one-liner text is in `web/src/lib/clusters/install.ts` (`--set enrollment.token=`).

## Tasks & Acceptance

**Execution:**
- [x] T1 `api/openapi.yaml` + `mise run gen:api` -- the schemas of the Decisions -- AC 1, AC 2
- [x] T2 `control-plane/src/posture/{runtime.rs,store.rs,mod.rs}`, `main.rs`, `httpapi/tests.rs` -- runtime coverage, the two gaps, caveats -- AC 1, AC 2
- [x] T3 `control-plane/src/inventory/software/{deployment.rs,store.rs,mod.rs}` -- `as_of` on deployment and locations -- AC 2
- [x] T4 `web/src/lib/{posture,messages,software,design}`, `routes/(app)/software/*` -- strip item, gap rows, "As of" line 2 and Where it runs -- AC 1, AC 2
- [x] T5 the tests of the AC-to-test table, with the code
- [x] T6 `okteto.yaml`, `perf/minute-29/{seed-registry.yaml,record.md}`, `mise-tasks/perf/minute-29`, `web/e2e/minute-29.spec.ts` -- the agent and runtime steps; run `mise run perf:minute-29` and keep its row -- AC 3
- [x] T7 DW-134: on the dev deployment, seed fleet-sized running rows (owner login; 10 clusters, about 5,000 open and 50,000 ended rows), time `GET /api/v1/artifacts`, `GET /api/v1/artifacts/{id}` and `GET /api/v1/posture` (p95 of 50 each), then delete the seeded rows; record the numbers in DW-134
- [x] T8 `_bmad-output/planning-artifacts/architecture.md` (runtime coverage in item 15 / honest degradation), `AGENTS.md` (posture line), `deferred-work.md` -- documents and ledger

**Deferred work this story owns or touches:** DW-135 (medium, owner 3.6: the unmatched count; T2 settles it). DW-134 (medium, owner 3.6: the read cost with running rows; T7 measures it; the close resolves it or moves it to `perf/scale-anchor/` with the numbers). DW-133 (open, owner registry enumeration): the minute-29 workload runs a platform digest on purpose so it matches.

**Acceptance Criteria:**

**Given** connected agents
**When** Home and Software render
**Then** the Software summary line counts deployed and not-deployed software, and the freshness strip shows "N clusters reporting" (each cluster's last heartbeat is in Settings → Connections) (FR16, UX-DR15).

**Given** a stale or disconnected agent, or unmatched running digests
**When** Home and Software render
**Then** a disconnected cluster's runtime data is marked "as of 14:02", not removed, and each gap appears as a plain gap row ("37 running fingerprints we can't match to any connected source" — copy to confirm with UX) linking to its cause (FR5, UX-DR12, UX-DR30, NFR8)
**And** the posture API's `provenance.coverage` includes these counts and a caveat when runtime data is partial (ARCH14).

**Given** the Story 2.12 install-to-posture script
**When** it is extended with the agent `helm install` step
**Then** Home and Software show deployed software and runtime coverage within the 30-minute gate, and the timing is recorded (NFR1).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|------------------------------|-------|--------|
| 1 | `control-plane/tests/posture_runtime.rs::the_posture_counts_clusters_and_running_fingerprints`, `::before_any_agent_reports_the_posture_has_no_runtime`; `web/src/lib/posture/posture.test.ts::freshness: clusters reporting`; `web/src/routes/(app)/home.test.ts::the freshness strip says how many clusters report`; summary: Story 3.5 `software-deployment.test.ts::the list splits into Deployed and Not deployed with the summary` | served + unit + component | pass (`check:test-db` 199/199; vitest 558/558) |
| 2 | `posture_runtime.rs::a_quiet_cluster_and_unmatched_digests_are_gaps_with_caveats`; `control-plane/tests/software_as_of.rs::a_quiet_clusters_copies_read_as_of_its_last_heartbeat`; `posture.test.ts::gap rows: a cluster not reporting and unmatched fingerprints`; `lib/software/software.test.ts::line 2 of software in a quiet cluster reads As of`; `software-detail.test.ts::where it runs marks a quiet cluster as of` | served + unit + component | pass (`check:test-db` 199/199; vitest 558/558) |
| 3 | Manual: `mise run perf:minute-29` pass row in `perf/minute-29/record.md` with the `agent` and `runtime` steps; `mise-tasks/perf/minute-29.test.mjs` (`check:test-tasks`) | perf + unit | pass: 2026-12-10T14:20Z row, total 6m 54s (agent 0m 47s, runtime 4m 00s); `minute-29.test.mjs` pass |

## Design Notes

The posture runtime read, in the same snapshot as the other parts:

```sql
SELECT count(DISTINCT k.digest) FILTER (WHERE m = 'matched') AS matched, ... unmatched,
       count(*) FILTER (WHERE k.digest IS NULL) AS unresolved
FROM (SELECT k.*, <running_match('k.digest')> AS m FROM agentgw.containers k
      JOIN agentgw.clusters cl ON cl.id = k.cluster_id WHERE <COPY>) k
```

Cluster states come from the cluster rows with `quiet_us` (as `agentgw::store::COLUMNS`) and `Config::connection` in Rust, so the SQL never restates the thresholds; only Software's `as_of` needs `stale_after` in SQL (`last_heartbeat_at <= now() - make_interval(secs => $n)`, the same `>=` boundary).

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db`, `mise run check:test-tasks` -- the new tests pass

**Manual checks:**
- Dev (`/readyz` 200): the dev cluster reports; Home shows "1 cluster reporting" and the `unmatched` gap row; after its heartbeat is aged by the owner login (or the agent is scaled to 0 for over 5 min), Home shows "0 of 1 cluster reporting" in amber and the `not_reporting` row, and a deployed row reads "As of HH:MM · …". `mise run perf:minute-29` passes.

## Implementation Notes

- Posture: `posture/runtime.rs` reads the runtime facts in the posture's snapshot (`agentgw::clusters` = `store::list` with `quiet_us`, copies per cluster by `inventory::COPY`, digests by `running_match`) and maps coverage, gaps and caveats; the state is `Cluster::connection(&Config)` only. `posture/caveats.rs` took the caveats out of `mod.rs` (it passed 300 lines). Served: `tests/posture_runtime.rs`; unit: `posture/tests.rs::runtime_coverage_counts_enrolled_clusters_and_gaps_follow_unreachable`.
- Software: `deployment::runtime(stale_after)` and `locations(.., stale_after)` add `as_of` by `h.last_heartbeat_at <= now() - make_interval(secs => staleAfter)` (the setting as a literal, never a client value); `Software::new` takes `&agentgw::Config`. Served: `tests/software_as_of.rs`; `software_deployment.rs` now expects DEV's `as_of`.
- Web: strip item "N clusters reporting" / "R of N clusters reporting" (term "agents", no age; amber with the dot and clock while any is quiet); gap headings, sentences and links by `GapKind` records; line 2 "As of 14:02 · prod-eu-west · 4 copies" (amber, clock); Where it runs lines `{ text, asOf }` with "· as of 14:02" in amber with the clock. The spec's manual check "1 of 1 cluster reporting" for one quiet cluster reads "0 of 1 cluster reporting" (reporting of enrolled).
- Minute 29: `okteto.yaml` `--set agent.enrollment.token="${ARMOURY_AGENT_TOKEN:-}"` (`check/chart.test.mjs` now allows that key); `seed-workload` runs podinfo by `sha256:34a16c34…` (`crane digest --platform linux/amd64` of the seeded index). The agent step's `okteto deploy` restarts the control plane (the chart's `release-revision` pod annotation), which ended the script's port-forward on the first run (interrupted, no row); the task now keeps the forward on its first port in a loop. The `runtime` step's 4 min is the wait for podinfo's check: line 2 shows the step ("Reading packages…") before where it runs.
- DW-134 measured on dev (numbers in the ledger entry); DW-135 implemented (ready to resolve at the close).

## Spec Change Log

- 2026-12-10 -- Plan (unattended run, BMAD loop stage `build`, planning change `yuqpnplp` `docs(story-3.6): plan runtime coverage on Home and Software, and minute 29 with the agent`). The Epic 3 context was compiled again (`architecture.md` was newer than it); it was written before this planning change started, so the jj snapshot put it into the Story 3.5 closure change `zrpvrwnx`.
- 2026-12-10 -- Unattended: no open question stays; the plan takes the recommended option for each choice in the frozen Decisions (API shapes, gap kinds, caveats, "as of", words, the minute-29 agent step). The unmatched copy "running fingerprints we can't match to any connected source" is the epics text, taken as is (UX confirmation is listed for Daniel).
- 2026-12-10 -- Unattended: `risk: 'normal'`: no authentication, authorisation, cryptographic identity, signing or tamper evidence, so no ATDD stage.
- 2026-12-10 -- Spec size about 3,600 tokens (14,300 characters): inside the 4,000-token target, no split.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Status `ready-for-dev`.
- 2026-12-10 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-49 moved to In Progress. The 8 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace, request `a67c9ad54eec9627`), so they are `pending` in the manifest and Reconcile tries again.
- 2026-12-10 -- Build: implemented T1-T8. `mise run check` exit 0 (with `MISE_SHELLCHECK_VERSION=0.12.0`: the host's stray `shellcheck` shim, DW-136); `check:test-db` 199/199; `check:test-tasks` 106/107, the one failure the same DW-136 shim (`workflows.test.mjs`). Dev (`/readyz` 200): Home strip "1 of 3 clusters reporting" in amber (two review clusters enrolled without a heartbeat), their `not_reporting` rows and the `unmatched` row (4). `perf:minute-29`: the first run was interrupted at `runtime` (the redeploy ended the port-forward; no row), the second passed (6m 54s). Changes inside the plan: `check/chart.test.mjs` allows `agent.enrollment.token` (the Decisions' okteto value); `posture/caveats.rs` split from `mod.rs` (300 lines).
- 2026-12-10 -- Review model: `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) on two launches, 3 minutes apart, so the four review layers ran on the session model (the REVIEW MODEL rule's fallback).
- 2026-12-10 -- Review pass 1: 18 findings, triage in the Review Triage Log. Patched by Build (the implementation subagent cannot be continued): R11 (singular caveats), R13 (`clock` from `deployment.ts`, `Line`), R16 (minute-29 strip check not stale), R17 (`software_as_of.rs`: a second quiet cluster, the earliest heartbeat), R18 (`software-deployment.test.ts`: amber line 2 and the runtime gap rows on Software). Deferred: R7 (DW-137), R9 (DW-138), R10 (DW-134 Also line). Rejected: R1-R6, R8, R12, R14, R15. No intent gap or spec defect: no loopback.
- 2026-12-10 -- After the review patches: `check:test-db` 199/199 (the new `software_as_of` case included); `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` exit 0 (DW-136: the host's stray `shellcheck` shim; nothing skipped): Rust 307/307, Vitest 559/559, chart and `api` pass. The patched `perf:minute-29` spec check was not run again (one more perf namespace run); the close stage may run it.
- 2026-12-10 -- Dev after the review patches (`/readyz` 200; the dev binary built at 14:44:00 UTC, after the last control-plane edit at 14:43:50 UTC): `GET /api/v1/posture` reads `coverage.runtime` `{reporting 1, stale 0, disconnected 2, running 4, matched 0, unmatched 4, unresolved 0}`, two `not_reporting` gaps (the review clusters enrolled without a heartbeat, count 0), one `unmatched` gap (4) and their caveats; `GET /api/v1/artifacts` `deployment {deployed 0, not_deployed 473}`.
- 2026-12-10 -- Build done: spec `done`, sprint status `review`. Next: the loop's close stage (`mise run e2e`, push `develop`, `ci-gate`).
- 2026-12-10 -- Linear: drift gate `plan --check` exit 0; INF-49 moved to In Review with its activity note (comment `ec4803a7`, marker `...:story:3:3.6:in-review:0829f73368d9`); the 8 task issues stay `pending` (free issue limit).
- 2026-12-10 -- Close stage (unattended run, BMAD loop stage `close`) on `tklyoyzv` (`5a2b75e4`). First `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` (DW-136): failed at `test-rust`, 305 of 307: `tools::tests::a_run_past_its_timeout_is_killed_and_reported` and `::dropping_a_running_run_kills_the_tool` found no `pid` file (host load average 15; this story changes nothing in `tools`). New entry DW-139. The unchanged second run: exit 0 (Rust 307/307, Vitest 559/559, chart and `api` passed; nothing skipped). Dev: `/readyz` 200; the synced `posture/runtime.rs`, `software/deployment.rs` and `web/build/index.html` in the dev container have the same SHA-256 as the local files; the dev binary was built at 14:44:00 UTC, after the last source edit (14:43:50 UTC). `mise run e2e` 55 of 55 against `localhost:8080` (8.8 min). The patched `perf:minute-29` spec check was not run again (optional, one more perf namespace run). `develop` pushed to `5a2b75e4` (forward from `48faabc3`; the Story 3.5 closure change went out with it).
- 2026-12-10 -- CI run 48578952946 on `5a2b75e4b1b8` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48578952946, attempt 1), read through the GitHub Actions MCP: `fast` (Rust 307/307, Vitest 559/559, tasks 107/107), `cluster` (`check:test-db` 199 of 199), `codeql` ("codeql: no results"), `e2e` (58 of 58; durability 1 of 1; air gap 1 of 1) and `ci-gate` succeeded. Story closed: sprint status `done`; Linear INF-49 Done with its activity note (comment `071619fd`, marker `...:story:3:3.6:done:5a2b75e4b1b8`); the 8 task issues stay `pending` (free issue limit).
- 2026-12-10 -- Deferred work at close: DW-135 resolved (the unmatched and unresolved counts in `coverage.runtime`, CI green). DW-134 moves to `perf/scale-anchor/`: measured on a debug build by hand (all p95 below 1 s, posture 975 ms), but no Story 3.6 AC and no later Epic 3 story has a load test; severity stays medium. DW-137 (`lib/software/deployment.ts`), DW-138 (`perf/minute-29`) and the new DW-139 (`tools/tests.rs`) stay open, low, with their owners. DW-133 and DW-136 stay open with their owners.

## Review Triage Log

Review pass 1 (2026-12-10; Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor on the session model: `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) on two launches; diff `28377a2d..@`).

| # | Layer | Finding | Verdict | Evidence | Route |
|---|-------|---------|---------|----------|-------|
| R1 | blind, edge | An enrolled cluster with copies but no heartbeat gives no `as_of`, so its copies look current | low | frozen Decision "A cluster without a heartbeat gives no `as_of`"; the agent sends its first heartbeat seconds after the snapshot, so the window is short | reject: rare, and the fix contradicts the frozen Decision |
| R2 | blind, edge | "has not reported yet" with a count above 0 contradicts the count | low | the same short window before the first heartbeat | reject: rare; a new branch |
| R3 | blind, edge | A quiet cluster with 0 copies reads "Its 0 running copies" | low | an enrolled cluster always runs its own agent Pod, whose open row stays when it goes quiet | reject: rare; a new branch |
| R4 | blind | One gap row per quiet cluster, no cap | low | the requirement is up to ten clusters (epic context, Scale) | reject: bounded at 10 |
| R5 | blind | The stale rule has a second home in Software's SQL | low | spec Design Notes chose this; `quiet()` names `Config::connection` and the `>=` boundary | reject: documented, planned |
| R6 | blind | The counts query joins heartbeats for an unused `as_of` | false | `agentgw.heartbeats` has one row per cluster (primary key, `0019`), at most 10 | reject |
| R7 | blind, edge | "As of 14:02" has no day for data days old | low | `clock()` is the Story 2.11 format, reused; Home's gap row gives the age in words | defer: DW-137 |
| R8 | blind | Spec `in-review` while sprint status is `in-progress` | false | step 5 syncs the sprint status | reject |
| R9 | blind, gap | The port-forward loop has no test; `pgrep` before `kill` can leave a `kubectl` | low | `minute-29.test.mjs` shim never forwards twice; perf task outside check, CI and e2e; the pass row exercised it | defer: DW-138 |
| R10 | blind | The DW-134 seed and timing were not committed | medium | DW-134 Measured line; `perf/scale-anchor/driver.mjs` seeds no running row | defer: DW-134 Also line |
| R11 | blind, auditor | Rust caveats say "1 running containers have" | low | `posture/runtime.rs` `caveat`, `unresolved`; count 1 is common | patch: singular at 1; two assertions updated |
| R12 | blind, edge | All clusters revoked: strip shows "0 clusters reporting" in plain text; no link to Settings → Connections | low | the words are true: none is enrolled, none is quiet; the AC names Connections as where heartbeats are, not a link | reject |
| R13 | blind | `software.ts` re-exports `clock` and aliases `SecondLine` | low | only `surfaces.test.ts` imported `clock` from there | patch: import from `deployment.ts`, use `Line` |
| R14 | blind | `AGENTS.md` does not list `posture/caveats.rs` | false | the layout names selected files only (`posture/freshness.rs` is not listed either) | reject |
| R15 | blind | The token is on the `okteto deploy` command line and in its log | low | architecture ARCH10 item 12 accepts the token on the `helm install` line (1 h, single use); perf namespace deleted after the run | reject |
| R16 | edge, auditor | The minute-29 `runtime` check passes on "0 of 1 cluster reporting" | low | `toContainText('1 cluster reporting')` | patch: a strip item with `data-stale="false"` whose text starts "1 cluster reporting" |
| R17 | gap | Nothing pins that `ArtifactDeployment.as_of` is the earliest of two quiet clusters | medium | every served test has one quiet cluster per digest; `min` to `max` fails nothing | patch: `software_as_of.rs` adds a 2 h quiet cluster on the same digest |
| R18 | auditor | Software's side of AC 2 has no component test (amber line 2, runtime gap rows) | low | only `secondLine` unit and Home component tests | patch: `software-deployment.test.ts::software in a quiet cluster reads As of, and the runtime gaps show on Software` |
