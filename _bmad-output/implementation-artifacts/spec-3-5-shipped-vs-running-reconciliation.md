---
title: 'Story 3.5: Shipped-vs-running reconciliation'
type: 'feature'
created: '2026-12-10'
status: 'done'
baseline_commit: 'f7a2fa5f561f6d6cee5c7f6df46a409ba1ac5fc2'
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
- [x] T1 `control-plane/migrations/0022_reconciliation_indexes.sql` -- the two digest indexes -- AC 1, AC 4
- [x] T2 `api/openapi.yaml` + `mise run gen:api` -- the schemas of the Decisions -- AC 1 to AC 4
- [x] T3 `control-plane/src/inventory/software/{deployment.rs,store.rs,mod.rs,row.rs,detail.rs}` -- the match predicate, runtime aggregates, order and cursor, locations, counts -- AC 1, AC 3, AC 4
- [x] T4 `control-plane/src/agentgw/running/page.rs` -- `match` on each running container -- AC 2
- [x] T5 `web/src/lib/messages/software.ts`, `lib/software/software.ts`, `routes/(app)/software/{+page.svelte,SoftwareList.svelte,SoftwareOverview.svelte,SoftwareInfo.svelte}` -- summary, groups and hint, line 2, Where it runs, Runs in and Copies -- AC 3
- [x] T6 the tests of the AC-to-test table, with the code
- [x] T7 `_bmad-output/planning-artifacts/architecture.md` (reconciliation storage), `AGENTS.md` (inventory/software line), `deferred-work.md` -- documents and ledger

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
| 1 | `control-plane/tests/software_deployment.rs::{a_running_digest_links_its_artifacts_and_their_locations, a_tag_never_links_another_digest, before_any_agent_reports_software_has_no_deployment}`; review: `software_deployment_history.rs::a_running_location_before_its_first_heartbeat_was_last_seen_at_its_newest_copy` | served | Pass: `check:test-db` 193/193 (Build); after the review patches 195/195, the links test now also ages one cluster's heartbeat (2 h, still counted) and reads `matched` for the shared digest. Dev: a `ghcr.io/stefanprodan/podinfo:6.9.4` Pod matched the enumerated `6.9.4` image by the kubelet's digest. |
| 2 | `software_deployment.rs::each_running_container_says_whether_it_matched` (unmatched with image and location, unresolved, removed artifact; review: an image whose connection was deleted) | served | Pass (195/195). The count for coverage reporting is Story 3.6 (DW-135). Dev: the agent, control plane, SeaweedFS and Postgres rows read `unmatched`, the podinfo Pod `matched`. |
| 3 | `software_deployment.rs::the_list_puts_deployed_first_with_fleet_counts_across_pages` (review: an OCI artifact with a running digest stays Not deployed); `web/src/routes/(app)/software/software-deployment.test.ts::{the list splits into Deployed and Not deployed with the summary, the Not deployed hint shows on focus, a page of not deployed software only has one heading and no rule above it, with no software yet, the summary says so and the list has no heading}`; `software-detail.test.ts::{where it runs lists each location as a path, software that runs nowhere says so, with when it last ran}`; `lib/software/software.test.ts::deployment words: line 2, the groups, Runs in and Where it runs`; review: `web/e2e/software.spec.ts::once an agent reports, the Not deployed hint shows on focus and on hover (Story 3.5)` | served + component + unit + e2e (stubbed) | Pass: `check:web` 552/552; `software.spec.ts` 7/7 against the dev deployment, and the new e2e case fails when `Tooltip.Content` is removed. |
| 4 | `software_deployment_history.rs::{a_stopped_artifact_keeps_its_past_locations_with_end_times, a_revoked_cluster_ends_its_copies_at_revocation}`; review: `a_revocation_still_ends_the_copies_after_the_cluster_enrols_again` | served | Pass (195/195). Dev: after the podinfo Pod was deleted, its location kept `ended_at` and the list read "Last deployed". |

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

- The match rule has one home: `inventory/software/deployment.rs` `links` (an `image` in posture's scope with the digest) and `running_match` (`matched`, `unmatched`, `unresolved`), re-exported as `inventory::running_match` for `agentgw/running/page.rs`. The `runtime` CTE is empty until any heartbeat exists, so the list is not split and sorts as before; `reported` gates every API field.
- Deployed: `copies > 0` (open rows in clusters that are not revoked). Packages and OCI content never join `runtime`, so they sort into Not deployed and keep their host on line 2. The cursor carries `deployed` (an old cursor without it is refused as 400).
- Locations: while a location has copies, `last_seen_at` is the cluster's last heartbeat, else its newest copy's first sighting (the frozen rule; review R2 reverted a `GREATEST` variant). Running locations sort by name, past ones by latest end, 100 at most.
- Re-enrolment (review R1): `agentgw/store.rs` `enrolled` first ends the rows that a revoked cluster left open at `GREATEST(revoked_at, first_seen_at)`, so the history keeps the revocation as their end.
- Web (review R10): with agents reporting, a detail without `deployment` reads "Not deployed" only for a non-image; an image keeps "Unknown" and "No cluster agent connected" (its answer is from before the first report).
- Web: `lib/software/deployment.ts` holds the words of line 2, the groups, Runs in and Where it runs (`software.ts` would pass 300 lines). The Not deployed hint is the shadcn Tooltip (bits-ui opens it on focus and hover); SSR tests can only assert the focusable trigger, so the dev check below confirmed the focus behaviour in a browser. A package's detail after any agent has reported says "Not seen running in any connected cluster." and Runs in "Not deployed" (the list's `deployment` counts tell the detail that an agent reported), not "No cluster agent connected".

## Spec Change Log

- 2026-12-10 -- Plan (unattended run, BMAD loop stage `build`, planning change `krsxsokw` `docs(story-3.5): plan shipped-vs-running reconciliation`). The Epic 3 context was compiled again (`architecture.md` was newer than it); the jj snapshot put the new `epic-3-context.md` into the Story 3.4 closure change `unsvlpnu`, because it was written before this planning change started.
- 2026-12-10 -- Unattended: no open question stays. The plan takes the recommended option for each choice in the frozen Decisions (query-time storage, images only, API shapes, order, words).
- 2026-12-10 -- Unattended: `risk: 'normal'`: the story implements no authentication, authorisation, cryptographic identity, signing or tamper evidence (story-lifecycle "High-risk stories"), so no ATDD stage.
- 2026-12-10 -- Spec size about 3,000 tokens (12,200 characters): inside the 4,000-token target, no split.
- 2026-12-10 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). Status `ready-for-dev`.
- 2026-12-10 -- Sprint status `ready-for-dev`. Linear: drift gate `plan --check` exit 0; INF-48 moved to In Progress. The 7 task issues are not published: `save_issue` answered HTTP 400 (the free issue limit of the workspace), so they are `pending` in the manifest and Reconcile tries again.
- 2026-12-10 -- Build: T1 to T7 done. A served test caught a real defect: `running_match("digest")` inside `EXISTS (SELECT 1 FROM inventory.artifacts m ...)` resolved the bare `digest` to `m.digest`, so every digested row read `matched`; `page.rs` now passes `agentgw.containers.digest`, and the helper has a NOTE. Change within the plan: the web tests of the list groups live in `software-deployment.test.ts` and the words in `lib/software/deployment.ts`, both split to stay under 300 lines; the AC-to-test table names them.
- 2026-12-10 -- Build: `last_seen_at` of a running location is the later of the cluster's heartbeat and its newest open sighting (Implementation Notes), so it never precedes `first_seen_at` of a copy seen after the last heartbeat; within the Decisions' "else its latest first_seen_at".
- 2026-12-10 -- Build checks: `mise run check:test-db` 193/193 pass (7 new); `check:pins`, `lob`, `secrets`, `rust`, `test-rust` (305/305), `web` (551/551), `chart`, `api` pass. `check:workflows` passes with `MISE_SHELLCHECK_VERSION=0.12.0`: on this host the `shellcheck` shim has no version (`mise.toml` pins `actionlint` only), an environment gap unrelated to the story.
- 2026-12-10 -- Dev (`mise run dev:migrate`; `_sqlx_migrations` at 22, `containers_digest` and `artifacts_digest` present; `/readyz` 200): cluster `build-check-3-3` reports. One owner-login row (`inventory.artifacts` `01a26000-0000-7000-8000-00000000d3e5`, image `apache/age` with the running `armoury-postgres-age` digest, under the npm connection) was added and stays for the next stages. `GET /api/v1/artifacts`: `deployment {deployed 1, not_deployed 473}`, the image first with `{copies 2, clusters 1, cluster build-check-3-3}`; its detail lists 2 running locations then past ones with `ended_at` (including the revoked `review-check-3-2` ended at its revocation); `GET /api/v1/clusters/{id}/containers` shows `matched` for the two `apache/age` rows and `unmatched` for the agent, control plane and SeaweedFS. Software in Chromium: summary "474 pieces of software. 1 deployed, 473 not deployed.", headings "Deployed 1" and "Not deployed 473", line 2 "build-check-3-3 · 2 copies", Where it runs as two paths, Runs in "build-check-3-3", Copies 2, and focus on the Not deployed heading opens "Not seen running in any connected cluster.".
- 2026-12-10 -- Deferred work: DW-126 records the history that Software now reads (Also line; the close re-owns it); DW-133 is new (a running platform-manifest or mirror digest never matches the indexed digest).
- 2026-12-10 -- Review pass 1 (four layers on `anthropic/claude-fable-5-2`): 21 findings, triage in the Review Triage Log. Patched (applied by Build, as the implementation subagent cannot be continued): R1, R2, R3, R5, R6, R7, R10, R15, R16 (comments and `MICROS`), R20, R21. Deferred: R13 (DW-134, Story 3.6), R19 (DW-135, Story 3.6). Rejected: R4, R8, R9, R11, R12, R14, R16 (`links` part), R17, R18. No intent gap or spec defect: no loopback.
- 2026-12-10 -- Correction to the Build line on `last_seen_at`: the `GREATEST` variant was outside the frozen rule (review R2); the code now follows it, and `api/openapi.yaml` says "before the first one, its newest copy's first sighting".
- 2026-12-10 -- Test split: the history tests moved to `control-plane/tests/software_deployment_history.rs` (declared in `tests/database.rs`), so `software_deployment.rs` stays under 300 lines.
- 2026-12-10 -- After the review patches: `check:test-db` 195/195; `check:web` 552/552; `cargo clippy -p armoury --tests` clean; `web/e2e/software.spec.ts` 7/7 against the dev deployment, and its new case fails with the hint's `Tooltip.Content` removed (then restored).
- 2026-12-10 -- Dev after the review patches (the dev binary built at 11:16 UTC, after the 11:15 edits; `/readyz` 200): the owner-login artifact of the Build check had left scope (re-enumeration of its npm connection set `removed_at`), and the Postgres row then read `unmatched`: the scope rule live. A real match instead: Pod `s35-podinfo` (`ghcr.io/stefanprodan/podinfo:6.9.4`, created and then deleted by name in `danielboothcloud`) reported digest `sha256:b1e97402…`, which equals the enumerated `stefanprodan/podinfo 6.9.4` image: the list read `deployment {deployed 1, not_deployed 472}` with that image first (`copies 1, clusters 1, cluster build-check-3-3`), its detail one running location (`Pod/s35-podinfo`), and the containers API `matched`. After the delete: `copies 0`, `last_deployed_at` and the location's `ended_at` 11:36:56 UTC, counts back to 0 / 473.
- 2026-12-10 -- `mise run check` on the final patch: first run failed at `workflows` because the host's `shellcheck` shim has no version (an environment gap outside the story; DW-136); with `MISE_SHELLCHECK_VERSION=0.12.0` (so `shellcheck` runs, nothing skipped) every step passed: pins, workflows, lob (warnings only: `web/e2e/software.spec.ts` 313 lines, `tests/blackbox/mod.rs` 464, DW-80), secrets, rust, test-rust 305/305, web 552/552, chart, api. Exit 0.
- 2026-12-10 -- Build done: spec `done`, sprint status `review`. Next: the loop's close stage (`mise run e2e`, push `develop`, `ci-gate`).
- 2026-12-10 -- Linear: INF-48 moved to In Review with its activity note (marker `...:story:3:3.5:in-review:a9af13701e20`); the 7 task issues stay `pending` (free issue limit).
- 2026-12-10 -- Close stage (unattended run, BMAD loop stage `close`) on `usolvlzm` (`605c9c93`). `mise run check` exit 0 with `MISE_SHELLCHECK_VERSION=0.12.0` (DW-136; nothing skipped): Rust 305 of 305, Vitest 552 of 552, chart and `api` passed. Dev: `/readyz` 200; `armoury` started at 11:34:22 UTC, after the last control-plane edit (11:16:20 UTC); the served `index.html` has the same SHA-256 as the local `web/build`. `mise run e2e` 55 of 55 against `localhost:8080` (9.1 min). Live API: `GET /api/v1/artifacts` `deployment {deployed 0, not_deployed 473}` (the podinfo Pod of the Build check is deleted); the `podinfo 6.9.4` detail reads `copies 0`, `last_deployed_at` 11:36:56 UTC (AC 4); the containers API of `build-check-3-3` reads `unmatched` for its 4 rows. `develop` pushed to `605c9c93`.
- 2026-12-10 -- CI run 48542008797 on `605c9c93` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48542008797): `fast`, `codeql` and `e2e` passed; `cluster` failed 1 of 195: `health_storage::unreadable_volume_reports_sizes_only` ("binding 127.0.0.1:33295: Address already in use"). The harness had reserved and released 33295 for HTTP, and the server's own agent listener (port 0) took it first. `ci-gate` red. A harness race, not a defect of the story code.
- 2026-12-10 -- Close stage fix (change `kqmzypox`, `fix(story-3.5): start a served control plane again when its port is taken`): `blackbox::Settings::serve` starts again on a new port, up to three times, when a start fails with "Address already in use". No test weakened; no new test, because the collision cannot be forced from outside the server. After the fix: `check:test-db` 195 of 195, `mise run check` exit 0 (Rust 305 of 305, Vitest 552 of 552). The fix changes a test file only, so the dev and e2e results above still apply. `develop` pushed to `48faabc3`.
- 2026-12-10 -- CI run 48549225549 on `48faabc30ebb` (https://github.com/Infantry-Cloud/Armoury/actions/runs/48549225549), read through the GitHub Actions MCP: `fast`, `cluster` (`check:test-db` 195 of 195), `codeql`, `e2e` (58 of 58; durability 1 of 1; air gap 1 of 1) and `ci-gate` succeeded. Story closed: sprint status `done`.
- 2026-12-10 -- Deferred work at close: DW-126 (owner was Story 3.5) moves to Story 9.7 (retention with archiving), because no Story 3.5 AC and no later Epic 3 story covers retention; severity stays medium. DW-133 (registry enumeration), DW-134 and DW-135 (Story 3.6) and DW-136 (`check/workflows`) stay open with their owners.
- 2026-12-10 -- Linear: drift gate `plan --check` exit 0; INF-48 moved from In Review to Done with its activity note (comment `01095459`, marker `done:48faabc30ebb`), saved in the manifest with `local_status: done` and the CI evidence. The 7 task issues stay `pending` (the free issue limit), so no task moved to Done; Reconcile retries them. Story 3.5 is not the last story of Epic 3, so the epic issue does not move. Then `mise run clean`.

## Review Triage Log

Review pass 1 (2026-12-10; Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor on `anthropic/claude-fable-5-2`; diff `f7a2fa5f..@`).

| # | Layer | Finding | Verdict | Evidence | Route |
|---|-------|---------|---------|----------|-------|
| R1 | blind, edge | Re-enrolment clears `revoked_at`, so rows left open at a revocation count as copies again and later end at the re-enrol time | medium | `agentgw/store.rs` `enrolled` set `revoked_at = NULL`; `deployment.rs` `COPY`/`END` read `cl.revoked_at` | patch: `enrolled` ends the open rows at `GREATEST(revoked_at, first_seen_at)` first; served test |
| R2 | blind, auditor, gap | `last_seen_at` of a running location used `GREATEST(heartbeat, newest first sighting)`, not the frozen rule; neither branch tested | medium | `deployment.rs` `locations`; frozen Always says the heartbeat, else the latest `first_seen_at` | patch: `coalesce(heartbeat, newest copy's first sighting)`; OpenAPI text; served test without a heartbeat |
| R3 | blind | `listArtifacts` still says "by name, version and ID" and does not name the old-cursor 400 | low | `api/openapi.yaml` operation 200 and 400 text | patch: operation text + `gen:api` |
| R4 | blind, edge | An old cursor without `deployed` is refused (400) and untested | low | `store.rs` `After` requires `deployed`; met only by a client paging across the upgrade; a `serde(default)` would silently restart in the wrong group | reject: rare, and the 400 is the documented answer (R3) |
| R5 | blind, gap, auditor | "Images only" has no served test | medium | all served artifacts were images; dropping `artifact_type = 'image'` failed nothing | patch: OCI artifact with a running digest in the paging test (no `deployment`, Not deployed, row `unmatched`) |
| R6 | gap | `match` for an image whose connection was deleted is unpinned | medium | `links` `connection_id IS NOT NULL`; `0009` `ON DELETE SET NULL` | patch: orphaned row in the match test |
| R7 | blind, auditor | Stale and disconnected clusters still count: no test | low | every test heartbeat was `now()` | patch: DEV heartbeat 2 h old in the links test, same counts |
| R8 | blind, edge | The 100-location cap is silent; no history beyond it | low | frozen Decision "at most 100"; one digest in more than 100 workloads is rare | reject: the frozen ponytail; the fix adds API surface |
| R9 | blind | Where it runs drops the workload kind: two kinds with one name show one path twice | low | `deployment.ts` `runningPaths`; frozen path is `cluster/namespace/workload` | reject: rare, and the path form is frozen |
| R10 | blind | A detail cached before the first report reads an image as Not deployed | low | `+page.svelte` `reported` from the list; `SoftwareInfo`/`SoftwareOverview` fallback | patch: the fallback applies only to a non-image; component test |
| R11 | edge | A package's detail before the list loads reads "No cluster agent connected" | low | transient: the Software surface loads the list with the detail | reject: transient; fix adds API surface |
| R12 | blind | `reported` stays true after every cluster is revoked | false | the frozen rule: runtime shows after any agent has reported; "Not seen running in any connected cluster" stays true with none connected | reject |
| R13 | blind, gap | Runtime grouping runs twice per list and once per detail; the scale anchor seeds no running rows, so the `ponytail:` trigger cannot fire; DW-126 index text outdated | maybe-false (medium) | cost unmeasured; `perf/scale-anchor/driver.mjs` has no agentgw rows | defer: DW-134 (Story 3.6); `ponytail:` and architecture point to it; DW-126 Also line |
| R14 | blind | Dev check used a fabricated owner-login artifact row and left it | low | Change Log names the row; dev-only data, recorded for the close stage | reject: dev namespace only; the close stage may remove it |
| R15 | blind, gap, auditor | "The Not deployed hint shows on focus" never observes the hint | medium | SSR test asserts only the trigger and the catalogue constant | patch: stubbed Playwright case in `web/e2e/software.spec.ts` (focus, Escape, hover, axe) |
| R16 | blind | Comment length rules; `MICROS` third copy; `links` third copy of the scope predicate | low | `runtime()` doc 4 lines, `page.rs` header 3 lines; `MICROS` in three files | patch: comments to 2 lines, `MICROS` from `store.rs`; reject the `links` part (`SCOPE` is a CTE of another shape) |
| R17 | blind | Spec `in-review` while sprint status is `in-progress` | low | step 5 sets the sprint status | reject: step 5 syncs it |
| R18 | edge | Keyset order changes when `deployed` flips between page requests | low | any keyset over changing data; rows may repeat or skip once | reject: rare; no stable key without a snapshot cursor |
| R19 | edge, auditor | AC 2's "counted for coverage reporting" has no count | medium | frozen Never excludes posture coverage counts (Story 3.6) | defer: DW-135 (Story 3.6) |
| R20 | gap | Empty Software summary after a report is untested | low | `+page.svelte` `page.total > 0` | patch: component test |
| R21 | auditor | Two-repositories matrix row never reads `match` | low | links test asserted only deployment | patch: all PROD rows `matched` |
