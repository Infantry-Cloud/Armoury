---
title: 'Story 3.5: Shipped-vs-running reconciliation'
type: 'feature'
created: '2026-12-10'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
story_key: '3-5-shipped-vs-running-reconciliation'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-3-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Agents record running containers (`agentgw.containers`) and connections record artifacts (`inventory.artifacts`), but nothing links them. Software cannot say whether a piece of software runs anywhere, and a running image that matches no artifact is invisible.

**Approach:** Link the two at query time by digest equality (never by tag): the Software list and detail read each image's copies, locations and end times from `agentgw.containers`, and each running container carries its match result. No link table and no job: the rows that 3.2 stores are the record, so an artifact enumerated after its pod was seen links at once.

## Boundaries & Constraints

**Always:**
- The match rule, in one place: a running row matches an artifact when `digest` equals the digest of an `image` artifact in scope (`removed_at IS NULL AND connection_id IS NOT NULL`, posture's scope). Else `unmatched` (a digest) or `unresolved` (no digest).
- A copy is an open row (`ended_at IS NULL`) in a cluster that is not revoked. The open rows of a revoked cluster count as ended at `revoked_at`. Stale and disconnected clusters still count (Story 3.6 marks their "as of").
- A location is (cluster, namespace, workload kind, workload name): `first_seen_at` = the earliest row; while it has copies, `last_seen_at` = the cluster's last heartbeat (else its latest `first_seen_at`) and no `ended_at`; after, `ended_at` = `last_seen_at` = the latest end.
- Runtime data shows only after any agent has reported (a row in `agentgw.heartbeats`); before that, the API omits it and the UI is as Story 2.11 left it.

**Never:**
- No AGE graph writes (Story 6.1), no posture coverage counts, gap rows, freshness strip or "as of" marking (Story 3.6), no change to the agent or the report path, no deletion of running rows.
- No match by tag or image reference.

**Decisions (unattended, 2026-12-10; Daniel can reverse each):**
- **Storage:** query-time derivation over the relational rows (the architecture's "derived at query time, never stored" rule for cluster states). Migration `0022` adds only indexes: `agentgw.containers (digest)` and `inventory.artifacts (digest)`.
- **Images only:** only `image` artifacts can run. Packages and OCI artifacts have no `deployment` and sort into Not deployed with their source host on line 2.
- **API:** `Artifact.deployment` (`ArtifactDeployment`: `copies`, `clusters`, `cluster` (the first cluster name by name while it has copies), `last_deployed_at` (latest end while it has none)); `ArtifactList.deployment` (`DeploymentCounts`: `deployed`, `not_deployed`); `ArtifactDetail.deployment` and `locations` (`RunningLocation`: `cluster_id`, `cluster`, `namespace`, `workload_kind`, `workload_name`, `copies`, `first_seen_at`, `last_seen_at`, `ended_at`), running ones first, then by latest end; `ponytail:` at most 100. `RunningContainer.match` (`RunningMatch`: `matched`, `unmatched`, `unresolved`).
- **Order:** the list sorts deployed first, then `(name, version, id)`; the cursor carries `deployed`.
- **Words:** summary "3,847 pieces of software. 1,126 deployed, 2,721 not deployed." (EXPERIENCE:80). Group headings "Deployed N" / "Not deployed N" (fleet counts) above the first row of each group on a page; the Not deployed heading has the hint "Not seen running in any connected cluster." in a tooltip, on hover and on focus. Line 2 of an image row, after the step and the amber "As of": "prod-eu-west · 4 copies", "prod-eu-west · 1 copy", "3 clusters · 9 copies", "Last deployed 12 days ago", "Never deployed". Where it runs: one line per running location, path `cluster/namespace/workload` ("prod-eu-west/payments/payments-api"), with "· 4 copies" above 1 copy; with none: "Not seen running in any connected cluster." and the last-deployed words. Info: Runs in = the cluster name, "3 clusters" or "Not deployed"; Copies = the number.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior |
|----------|--------------|---------------------------|
| Same tag, other digest | Pod runs `app:1.0` with digest B; artifact `app:1.0` has digest A | Artifact not deployed; the row is `unmatched` |
| Two repositories, one digest | One digest under two connections | Both artifacts deployed; the row `matched` |
| Removed artifact | Its digest still runs | Row `unmatched`; the artifact is out of scope |
| Unresolved | Runtime gave no digest | Row `unresolved`, image kept; no link |
| Stopped | All rows ended 12 days ago | Not deployed, "Last deployed 12 days ago"; location with `ended_at` |
| Revoked cluster | Open rows, cluster revoked | Those copies are past, ended at `revoked_at` |
| No agent yet | No heartbeat row | No `deployment` anywhere; list not split |

</frozen-after-approval>

## Code Map

- `control-plane/src/inventory/software/store.rs` (176 lines) -- `listed()` CTE over posture `SCOPE`, `page()` keyset `(name, version, id)`, `After`, `detail()`. Add the runtime aggregates and `deployed` to the sort and cursor here; put the new SQL (the runtime CTE by digest, the locations query, the "any agent reported" check, the match predicate) in a new `software/deployment.rs`.
- `control-plane/src/inventory/software/{mod.rs (list :75, detail :116), row.rs (item), detail.rs (answer)}` -- map the new fields; `mod.rs` is 270 lines, so mapping goes in `deployment.rs`.
- `control-plane/src/posture/store.rs:9` -- `SCOPE`; reuse, do not change.
- `control-plane/src/agentgw/running/page.rs` (`read` :128, `Row::shown` :49) -- add `match` with the shared predicate from `inventory::software::deployment`.
- `control-plane/migrations/0022_reconciliation_indexes.sql` -- new; `agentgw.containers` has only open-row indexes (0019), `inventory.artifacts` only `UNIQUE (connection_id, repository, digest)` (0009).
- `api/openapi.yaml` -- `Artifact` :2150, `ArtifactList` :2185, `ArtifactDetail` :2240, `RunningContainer` :2445; then `mise run gen:api`.
- `web/src/lib/messages/software.ts` (`summary` :44, `noAgent` :81), `web/src/lib/software/software.ts` (`secondLine` :166), `web/src/routes/(app)/software/{+page.svelte (summary :129), SoftwareList.svelte, SoftwareOverview.svelte (:57), SoftwareInfo.svelte (:49)}`, `web/src/lib/components/ui/tooltip/` (reuse, as `Sidebar.svelte`).
- Tests: `control-plane/tests/software.rs` (fleet seed, SQL rows by the owner login), helpers `tests/blackbox/{posture.rs (artifact, digest), running.rs}`; declare the new file in `tests/database.rs`. Web: `routes/(app)/software/{software.test.ts (:30 asserts no "deployed"; :117 "Runs in Unknown"), software-detail.test.ts, software-fixtures.ts}`, `lib/software/software.test.ts`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/migrations/0022_reconciliation_indexes.sql` -- the two digest indexes -- AC 1, AC 4
- [ ] T2 `api/openapi.yaml` + `mise run gen:api` -- the schemas of the Decisions -- AC 1 to AC 4
- [ ] T3 `control-plane/src/inventory/software/{deployment.rs,store.rs,mod.rs,row.rs,detail.rs}` -- the match predicate, runtime aggregates, order and cursor, locations, counts -- AC 1, AC 3, AC 4
- [ ] T4 `control-plane/src/agentgw/running/page.rs` -- `match` on each running container -- AC 2
- [ ] T5 `web/src/lib/messages/software.ts`, `lib/software/software.ts`, `routes/(app)/software/{+page.svelte,SoftwareList.svelte,SoftwareOverview.svelte,SoftwareInfo.svelte}` -- summary, groups and hint, line 2, Where it runs, Runs in and Copies -- AC 3
- [ ] T6 the tests of the AC-to-test table, with the code
- [ ] T7 `_bmad-output/planning-artifacts/architecture.md` (reconciliation storage), `AGENTS.md` (inventory/software line), `deferred-work.md` -- documents and ledger

**Deferred work this story owns or touches:** DW-126 (medium, owner 3.5: retention of ended rows; not in these ACs, and AC 4 needs past locations, so Build records that history need in its Detail and the close re-owns it). Build records a new entry for running platform-manifest or mirror digests that cannot match an index digest (inventory stores only the tag's digest).

**Acceptance Criteria:**

**Given** running containers and registry artifacts
**When** reconciliation runs
**Then** running records are linked to artifacts by image digest (not tag), and each artifact exposes its running locations (cluster/namespace/workload) with first-seen and last-seen times (FR4)
**And** the links are stored in relational tables only; Story 6.1 projects them into the AGE graph.

**Given** a running digest that matches no artifact from any connected source (unconnected registry, mirror digest, mutable tag, third-party sidecar)
**When** reconciliation runs
**Then** it is recorded as `unmatched` with its image reference and location, and counted for coverage reporting (ARCH11, R7).

**Given** Software detail
**When** a piece of software runs somewhere
**Then** the Where it runs cell lists each copy as a path ("prod-eu-west/payments"), replacing the "No cluster agent connected" message from Story 2.11, and the Software list splits into **Deployed N** (line 2 "prod-eu-west · 4 copies") and **Not deployed N** (line 2 "Last deployed 12 days ago" or "Never deployed"; hint "Not seen running in any connected cluster.", also on focus), with the summary "N deployed, M not deployed" (FR18, UX-DR25).

**Given** an artifact no longer running anywhere
**When** reconciliation runs
**Then** its past running locations remain queryable with their end times.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|------------------------------|-------|--------|
| 1 | `control-plane/tests/software_deployment.rs::{a_running_digest_links_its_artifacts_and_their_locations, a_tag_never_links_another_digest, before_any_agent_reports_software_has_no_deployment}` | served | |
| 2 | `software_deployment.rs::each_running_container_says_whether_it_matched` (unmatched with image and location, unresolved, removed artifact) | served | |
| 3 | `software_deployment.rs::the_list_puts_deployed_first_with_fleet_counts_across_pages`; `web/src/routes/(app)/software/software.test.ts::{the list splits into Deployed and Not deployed with the summary, the Not deployed hint shows on focus}`; `software-detail.test.ts::where it runs lists each location as a path`; `lib/software/software.test.ts::deployment words` | served + component + unit | |
| 4 | `software_deployment.rs::{a_stopped_artifact_keeps_its_past_locations_with_end_times, a_revoked_cluster_ends_its_copies_at_revocation}` | served | |

## Design Notes

The runtime aggregates group the running rows by digest once, then join the scope:

```sql
runtime AS (SELECT k.digest, count(*) FILTER (WHERE k.ended_at IS NULL AND cl.revoked_at IS NULL) AS copies,
  ... min(cl.name) FILTER (...) AS cluster, max(coalesce(k.ended_at, cl.revoked_at)) AS last_end
  FROM agentgw.containers k JOIN agentgw.clusters cl ON cl.id = k.cluster_id
  WHERE k.digest IS NOT NULL GROUP BY k.digest)
```

`ponytail:` this scans every running row per list page, as the version sort already scans the scope; DW-126 and a stored per-digest summary are the upgrade if the scale anchor misses the list p95.

## Verification

**Commands:**
- `mise run check` -- exit 0
- `mise run check:test-db` -- the new served tests pass

**Manual checks:**
- Dev (`/readyz` 200, after `mise run dev:migrate`): the dev agent reports; give one running digest an artifact in scope (a registry connection to its image, or an owner-login row); `GET /api/v1/artifacts` shows `deployment`, the detail shows its locations; `GET /api/v1/clusters/{id}/containers` shows `matched` and `unmatched`; Software shows the groups, line 2 and Where it runs.

## Implementation Notes

## Spec Change Log

- 2026-12-10 -- Plan (unattended run, BMAD loop stage `build`, planning change `krsxsokw` `docs(story-3.5): plan shipped-vs-running reconciliation`). The Epic 3 context was compiled again (`architecture.md` was newer than it); the jj snapshot put the new `epic-3-context.md` into the Story 3.4 closure change `unsvlpnu`, because it was written before this planning change started.
- 2026-12-10 -- Unattended: no open question stays. The plan takes the recommended option for each choice in the frozen Decisions (query-time storage, images only, API shapes, order, words).
- 2026-12-10 -- Unattended: `risk: 'normal'`: the story implements no authentication, authorisation, cryptographic identity, signing or tamper evidence (story-lifecycle "High-risk stories"), so no ATDD stage.
- 2026-12-10 -- Spec size about 3,000 tokens (12,200 characters): inside the 4,000-token target, no split.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Status `ready-for-dev`.
- 2026-12-10 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-48 moved to In Progress. The 7 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.

## Review Triage Log
