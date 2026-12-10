---
title: 'Story 3.6: Runtime coverage on Home and Software, and minute 29 with the agent'
type: 'feature'
created: '2026-12-10'
status: 'ready-for-dev'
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
- [ ] T1 `api/openapi.yaml` + `mise run gen:api` -- the schemas of the Decisions -- AC 1, AC 2
- [ ] T2 `control-plane/src/posture/{runtime.rs,store.rs,mod.rs}`, `main.rs`, `httpapi/tests.rs` -- runtime coverage, the two gaps, caveats -- AC 1, AC 2
- [ ] T3 `control-plane/src/inventory/software/{deployment.rs,store.rs,mod.rs}` -- `as_of` on deployment and locations -- AC 2
- [ ] T4 `web/src/lib/{posture,messages,software,design}`, `routes/(app)/software/*` -- strip item, gap rows, "As of" line 2 and Where it runs -- AC 1, AC 2
- [ ] T5 the tests of the AC-to-test table, with the code
- [ ] T6 `okteto.yaml`, `perf/minute-29/{seed-registry.yaml,record.md}`, `mise-tasks/perf/minute-29`, `web/e2e/minute-29.spec.ts` -- the agent and runtime steps; run `mise run perf:minute-29` and keep its row -- AC 3
- [ ] T7 DW-134: on the dev deployment, seed fleet-sized running rows (owner login; 10 clusters, about 5,000 open and 50,000 ended rows), time `GET /api/v1/artifacts`, `GET /api/v1/artifacts/{id}` and `GET /api/v1/posture` (p95 of 50 each), then delete the seeded rows; record the numbers in DW-134
- [ ] T8 `_bmad-output/planning-artifacts/architecture.md` (runtime coverage in item 15 / honest degradation), `AGENTS.md` (posture line), `deferred-work.md` -- documents and ledger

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
| 1 | `control-plane/tests/posture_runtime.rs::the_posture_counts_clusters_and_running_fingerprints`, `::before_any_agent_reports_the_posture_has_no_runtime`; `web/src/lib/posture/posture.test.ts::freshness: clusters reporting`; `web/src/routes/(app)/home.test.ts::the freshness strip says how many clusters report`; summary: Story 3.5 `software-deployment.test.ts::the list splits into Deployed and Not deployed with the summary` | served + unit + component | |
| 2 | `posture_runtime.rs::a_quiet_cluster_and_unmatched_digests_are_gaps_with_caveats`; `control-plane/tests/software_as_of.rs::a_quiet_clusters_copies_read_as_of_its_last_heartbeat`; `posture.test.ts::gap rows: a cluster not reporting and unmatched fingerprints`; `lib/software/software.test.ts::line 2 of software in a quiet cluster reads As of`; `software-detail.test.ts::where it runs marks a quiet cluster as of` | served + unit + component | |
| 3 | Manual: `mise run perf:minute-29` pass row in `perf/minute-29/record.md` with the `agent` and `runtime` steps; `mise-tasks/perf/minute-29.test.mjs` (`check:test-tasks`) | perf + unit | |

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
- Dev (`/readyz` 200): the dev cluster reports; Home shows "1 cluster reporting" and the `unmatched` gap row; after its heartbeat is aged by the owner login (or the agent is scaled to 0 for over 5 min), Home shows "1 of 1 cluster reporting" in amber and the `not_reporting` row, and a deployed row reads "As of HH:MM · …". `mise run perf:minute-29` passes.

## Implementation Notes

## Spec Change Log

- 2026-12-10 -- Plan (unattended run, BMAD loop stage `build`, planning change `yuqpnplp` `docs(story-3.6): plan runtime coverage on Home and Software, and minute 29 with the agent`). The Epic 3 context was compiled again (`architecture.md` was newer than it); it was written before this planning change started, so the jj snapshot put it into the Story 3.5 closure change `zrpvrwnx`.
- 2026-12-10 -- Unattended: no open question stays; the plan takes the recommended option for each choice in the frozen Decisions (API shapes, gap kinds, caveats, "as of", words, the minute-29 agent step). The unmatched copy "running fingerprints we can't match to any connected source" is the epics text, taken as is (UX confirmation is listed for Daniel).
- 2026-12-10 -- Unattended: `risk: 'normal'`: no authentication, authorisation, cryptographic identity, signing or tamper evidence, so no ATDD stage.
- 2026-12-10 -- Spec size about 3,600 tokens (14,300 characters): inside the 4,000-token target, no split.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Status `ready-for-dev`.
- 2026-12-10 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-49 moved to In Progress. The 8 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace, request `a67c9ad54eec9627`), so they are `pending` in the manifest and Reconcile tries again.

## Review Triage Log
