---
title: 'Story 5.1: Deterministic, explainable issue order'
type: 'feature'
created: '2026-12-23'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '1bc95d36a0ae2d8e36a70bd8619476195b3803ee'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Issues sort by severity group, Actively exploited and place count, then by a key that follows the database locale. EPSS is not used, and nobody can see why an issue has its place.

**Approach:** Follow the `architecture.md` amendment "Issue order (ARCH29, decided 2026-12-23, Story 5.1)". A `ranking` module owns the order as SQL that the issues list and the new `GET /api/v1/findings/{id}` share. That endpoint returns the issue with its order explanation, and the technical-details block on Home shows it.

## Acceptance Criteria (from epics.md, Story 5.1)

1. **Given** the open ranking-formula decision (ARCH29) **When** this story is planned **Then** the exact order (severity groups and severity-source precedence, Actively exploited first within a group, the raw EPSS value as the next key, the stable tie-breaker, licences in their own group) is recorded as an amendment to `architecture.md` and approved by the user before implementation.
2. **Given** findings with enrichment **When** `ranking` computes order **Then** each issue falls into the Licences group or the Critical / High / Medium / Low / Negligible / Not rated yet group of its severity (Not rated yet = Grype Unknown or no severity, ARCH38); every Actively exploited issue sorts above every other issue in its group, and the rest follow the approved within-group order, and ties break on a stable key so the same inputs always give the same order (FR13) **And** a property test asserts determinism and the exploited-first-within-group invariant over generated issues.
3. **Given** any finding **When** `GET /api/v1/findings/{id}` is called **Then** it returns an order explanation — each input (severity and its source, KEV status, the raw EPSS value) with its source and retrieval time, and the resulting group and position — in words a human can read; the UI shows it only in the technical-details block, never as a rating.
4. **Given** new enrichment or a re-evaluation **When** it is applied **Then** affected rankings are recomputed without re-matching SBOMs.
5. **Given** license findings (Epic 7) or findings without enrichment **When** they are ranked **Then** licence issues sit in the Licences group (no severity; hidden at 0) and issues without enrichment take an explicit place in their severity group (documented in the amendment), never by accident of nulls; an issue with no severity sits in Not rated yet, never in Low.

## Boundaries & Constraints

**Always:** The amendment is the design. One definition of the order: list, keyset cursor and position read the same SQL. The order is a total order without nulls: each missing input has its own place. The position is fleet-wide. EPSS is compared as `numeric`, never as a float. The finding IDs that the list gives today do not change. The explanation is built from the same row that was sorted, in one read-only snapshot.

**Never:** No stored rank, read model or migration (DW-109 stays with Daniel). No Issues surface, filters or header sentence (Story 5.2). No triage status work (Story 5.3). No licence findings (Epic 7): only their place in the order. EPSS is never a rating, tag or column. No new dependency. No edit of generated code by hand; no edit of `AGENTS.md`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| Exploited, low EPSS | same group: KEV with EPSS 0.01, not listed with 0.9 | the KEV issue first | N/A |
| EPSS | 0.9, 0.10, 0.1, 0, none | 0.9; the two 0.1 by places, then key; 0; none last | N/A |
| Two aliases scored | 0.3 and 0.5 | sorts as 0.5 | N/A |
| No EPSS snapshot | every value missing | places, then key | the EPSS input says that no data is loaded |
| Unrated | no place has a severity | Not rated yet, after Negligible; the severity input says so | N/A |
| Licences | violation with 1 place, warning with 9 | first group; the violation first | N/A |
| Cursor | a cursor from before this story, a forged EPSS part | N/A | 400 `invalid_request` |
| Detail | an ID the list gave | 200: issue, group, position N of M, inputs | N/A |
| Detail, unknown | not an ID, or an issue that is gone | N/A | 404 `not_found` |

</frozen-after-approval>

## Code Map

- `control-plane/src/ranking/order.rs` (new; `mod.rs` holds `mod order` and the explanation) -- SQL only, no imports, so the property test can include it with `#[path]`. `SEVERITY_RANK` (moved from `posture/issues/store.rs` `RANK`), `ranked(issues)`: from a relation with `kind, severity_rank, kev, epss numeric, places, vulnerability_id, package_name, package_version, package_type` adds `rank` (0 for `license_*`, else 1-6), `lead_rank` (0 exploited or `license_violation`, else 1), `epss_rank` (`coalesce(-epss, 1)`: every value from -1 to 0 before a missing one), `-places` and the four texts `COLLATE "C"`; `order_by(alias)`; `after(...)` for the keyset.
- `control-plane/src/ranking/mod.rs` (new) -- `explain(...) -> models::FindingOrder`: the inputs and words. `posture` calls it.
- `control-plane/src/posture/issues/store.rs` -- `listed()` today joins KEV with a hash join of the unnested aliases per finding. Add EPSS there: unnest the DISTINCT `(issue key, aliases)` once and join both snapshots, so a second join costs little (DW-109: measure before and after on the dev database, 38k findings). `page()` lookups (`r`, `p`, `x`, `kv`, `ep`, `cv`, `ov`) are shared by the list and the detail; `r` gains `severity_source`, `source` and, for `osv`, the `retrieved_at` of that OSV record's snapshot. New `read_one(id)`: the group row by ID, its position (`count` of keys at or before its own in the group), the group size, and the current KEV and EPSS snapshots (version, retrieval time).
- `control-plane/src/posture/issues/mod.rs` -- `id()` is SHA-256 of the serde JSON array of the four key texts, first 16 bytes in hex. Move it to SQL (`left(encode(sha256(convert_to(array_to_json(ARRAY[...])::text, 'UTF8')), 'hex'), 32)`), so the list and the lookup share it; a test holds an ID computed the old way, with a quote, a backslash and a non-ASCII letter. `decode()` checks `epss_rank` (a decimal from -1 to 1, required, so an old cursor is refused).
- `control-plane/src/posture/issues/api.rs` -- `get_finding`; 404 as `inventory/software/api.rs` does. `main.rs` -- `mod ranking`.
- `api/openapi.yaml:593-650` (list text, new path), `:2570` (`FindingGroup`); then `mise run gen:api`. New schemas: `FindingDetail { issue, order }`, `FindingOrder { group, position, group_size, inputs[], words }`, `OrderInput { input: severity|exploited|epss, value?, source: grype_db|osv|kev|epss, record?, version?, retrieved_at?, words }`.
- `web/src/lib/issues/issues.ts` (`loadFinding`), `messages/issues.ts` (`technical`), `lib/design/TechnicalDetails.svelte` (rows "Severity" and "Order"; KEV and EPSS already have theirs), `routes/(app)/IssueOverview.svelte` (the query).
- Tests: `control-plane/tests/{issues,enrichment_issues}.rs` and `blackbox/{findings,enrichment_stub}.rs` to reuse; `web/.../TechnicalDetails.test.ts`, `needs-attention.test.ts`, `web/e2e/home.spec.ts` (its stub matches `findings?*` only).

## Tasks & Acceptance

**Execution:**
- [x] T1 `_bmad-output/planning-artifacts/architecture.md`, `EXPERIENCE.md` -- the amendment -- AC 1, 5.
- [x] T2 `control-plane/src/ranking/order.rs`, `control-plane/src/posture/issues/{store,mod}.rs`, `control-plane/tests/issue_order.rs` (new, in `tests/database.rs`) -- the order, the EPSS join, the cursor, the property test -- AC 2, 4, 5.
- [x] T3 `api/openapi.yaml`, `mise run gen:api` -- the detail operation and its schemas -- AC 3.
- [x] T4 `control-plane/src/ranking/mod.rs`, `control-plane/src/posture/issues/{store,mod,api}.rs`, `control-plane/tests/issue_detail.rs` (new) -- the explanation and the endpoint -- AC 3, 5.
- [x] T5 `web/src/lib/issues/issues.ts`, `web/src/lib/messages/issues.ts`, `web/src/lib/design/TechnicalDetails.svelte`, `web/src/routes/(app)/IssueOverview.svelte` and tests -- the two rows -- AC 3.

**Deferred work this story owns or touches:**
- DW-109 (owner: Daniel, high): the findings read misses the p95 bound. This story adds the EPSS join to that read; it records the time before and after and adds it to the entry.
- DW-169 (`check:test-db` deadline): two more test files.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `architecture.md` "Issue order (ARCH29, decided 2026-12-23)" (read); Change Log `Unattended: plan approved` | manual | recorded (plan) |
| 2 | `tests/issue_ranking.rs::generated_issues_always_sort_the_same_way` (property: seeds, shuffled rows, exploited first, reference order, keyset pages); `tests/issue_order.rs::the_list_sorts_by_group_exploited_epss_places_and_key` | test DB; served binary + test DB | passed (2026-12-23) |
| 3 | `tests/issue_detail.rs::the_detail_explains_the_order`; `ranking/mod.rs` unit tests (words); `TechnicalDetails.test.ts` and `needs-attention.test.ts` (rows) | served binary + test DB, unit, web unit | passed (2026-12-23) |
| 4 | `tests/issue_order.rs::a_new_snapshot_or_severity_changes_the_order_without_a_match` | served binary + test DB | passed (2026-12-23) |
| 5 | `tests/issue_ranking.rs::generated_issues_always_sort_the_same_way` (licence kinds, no EPSS, no severity); `tests/issue_detail.rs` (unrated issues of Grype and OSV, no EPSS value) | test DB; served binary + test DB | passed (2026-12-23) |

## Implementation Notes

- `ranking/order.rs` holds the order as SQL; the list, the cursor, the position and the property test all use it. `ranking/mod.rs` holds the words.
- `posture/issues/store.rs` was at its size limit, so the row and its lookups are in `row.rs`, and `explained.rs` maps one row to the inputs of the explanation.
- The code map planned one unnest for each distinct `(issue key, aliases)`. The code uses each distinct alias list instead: 573 lists for 39,442 findings on the dev database, and about 20 % less time than the planned form.
- An OSV severity has the version and time of the OSV snapshot of its record (lookup `sv`), never of the Grype DB.
- Home asks for the detail of the selected issue. It does not poll, because each read ranks the fleet (DW-109). The query key holds what the row sorts on, so a changed row asks again; between two reads the position can be behind the list.
- `AGENTS.md` has no line for `src/ranking/` (the spec forbids the edit).

## Spec Change Log

- 2026-12-23 -- Unattended: AC 1. The exact order is recorded in `architecture.md` ("Issue order") and approved under Daniel's standing approval for the unattended loop. Choices in it that the planning files left open: issues without an EPSS value come last in their group; the most places first at equal EPSS (as since Story 2.10); violations before warnings in Licences; byte order for the stable key. `EXPERIENCE.md` Issues and Open item 1 follow.
- 2026-12-23 -- Unattended: risk `normal`. No authentication, authorisation, signing or tamper-evidence change; the new read has the auditor role as the list does.
- 2026-12-23 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 2,800 tokens, inside the 4,000-token target; no split.
- 2026-12-23 -- Linear: the drift gate shows only known pending work (4.12 to 4.15 not published, changed bodies). INF-58 and the epic INF-17 are In Progress. Creating the task issues failed with the free issue limit; T1-T5 (`task:story:5:5.1:t1`..`t5`) are `pending` in the manifest for Reconcile.
- 2026-12-23 -- Build: verified. Each step of `mise run check` passed on its own (`pins` to `api`; 492 Rust and 632 web tests). The one command stops at `check:workflows` on this workstation, because its mise `shellcheck` shim has no version; with `MISE_SHELLCHECK_VERSION=0.12.0` that step passes. On a test Pod, the five tests of `issue_order`, `issue_detail` and `issues` passed, then 43 of 44 tests of `issue_*`, `issues*`, `enrichment_*`, `software*`, `osv_findings` and `posture`; `posture::the_posture_counts_states_gaps_and_sources` was 42 s off its time tolerance under load and passed alone. Without `COLLATE "C"` on one key text, the property test fails, as it must.
- 2026-12-23 -- Build: dev deployment. The first 1,200 issues (12 pages) are unique and in the order of the amendment, and four details gave the position that the list shows (0.5 to 1.2 s each, with the database tests running). Home shows the Order row. The full `mise run e2e` was red: 4 failed and 16 did not run (two sign-in hooks above 30 s, two 5 s waits) while the database tests ran. The four failed spec files (`home`, `palette`, `software`, `a11y`) then passed in later runs. The close stage needs one green full run.
- 2026-12-23 -- Build review pass 1 (Review Triage Log): patched B1, B2/A4, B3/A3, B7, B12, B13, V1/A1, V2/A5 and V3. The order did not change; one read did (the EPSS text of the detail comes from the entry that the detail names). Deferred: B10 (to DW-177). Rejected: B4, B5, B6, B8a, B8b, B9, E1 and A2, with evidence in the log. The property test moved to `tests/issue_ranking.rs`.
- 2026-12-23 -- Build verification after the patches: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: `check: all steps passed` in one command. On a test Pod, 15 of 16 tests of `issue_*`, `issues*`, `enrichment_issues`, `enrichment_record_issues`, `osv_findings`, `software` and `posture` passed; `issues::the_findings_list_groups_places_and_counts` got one 401 for a new session beside three other served tests (the known fault of a slow test database, DW-90 and DW-98) and passed alone. The full `check:test-db` did not run on the workstation (DW-169); CI runs it at the close.
- 2026-12-23 -- Dev deployment (`mise run dev`, final patch: the nine changed Rust files have the local SHA-256 in the Pod, and the answers have the new words): the first 6,000 issues of 12,952 (60 pages) are unique and none is out of order; five details, two of them exploited, have the position that the list gives (about 0.5 s each) with KEV, EPSS and Grype DB versions and times; an unknown ID gets 404.
- 2026-12-24 -- Build, e2e on the final patch: `mise run e2e` through the port-forward was red. Run 1: 28 passed, 2 sign-in hooks passed their 30 s limit, 28 did not run. A second full run with 180 s test and hook limits: 49 passed, 2 failed, 7 did not run. Three runs of `a11y` and `shell` alone were red too. Each failure was a 5 s render bound or that hook; no Story 5.1 assertion failed. The link to the lab was slow at that time: `kubectl get pods` took 6 to 18 s, and one 96 KB file took 0.6 to 184 s (DW-102).
- 2026-12-24 -- Unattended: no more waits for the link. `mise run ci:e2e` runs the browser inside the cluster on a fresh namespace. The first try stopped before the image build ("buildkit service not available"). The second try, on the same patch: 61 of 61, 1 of 1 (durability) and 3 of 3 (air-gapped) passed, and the namespace is deleted. The close stage still runs `mise run e2e` against the dev deployment.
- 2026-12-24 -- Side effects of the subagents, for Daniel: the implementation agent ran one read-only `git status`, which the jj rule forbids. A `mise exec` of a review agent installed `rustup` again in `~/.cargo/bin` (1.29.4) while the network was slow. The pinned toolchain 1.100.0 works, and no tracked file changed.
- 2026-12-24 -- Linear (Build end): INF-58 is In Review, with its note. T1-T5 stay `pending` for Reconcile (free issue limit). Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push).
- 2026-12-24 (close) -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed on `e398514b`: `check: all steps passed` (492 of 492 Rust tests). `localhost:8080/readyz` did not answer, because no `okteto up` process ran on the workstation; the dev Pod was healthy. The stage stopped and reported it. Unattended: the loop then said to continue with the recommended option, so the agent started `mise run dev`; `readyz` answers 200.
- 2026-12-24 (close) -- The dev Pod serves the patch: one SHA-256 over all files of `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files equals the workstation's before and after the e2e runs, and the binary has the review pass wording.
- 2026-12-24 (close) -- `mise run e2e` from the workstation: three red runs (47 passed, 2 failed, 9 did not run; 29, 8, 21; 46, 8, 4). The network link to the lab was the cause of what could be traced (DW-102): in run 2 no request reached the server from 01:37:54Z to 01:48:15Z; in run 3 a probe of `healthz` got no answer from 02:01Z to 02:05Z, `okteto up` reconnected, and `kubectl` got `ETIMEDOUT`. Run 1 failed at a 30 s sign-in hook and a 5 s render bound with a slow link; its cause is not proven. No Story 5.1 assertion failed.
- 2026-12-24 (close) -- Unattended: the e2e result of record is an in-cluster browser against the same dev deployment: `okteto test` with a temporary manifest outside the repository, the image of `okteto.yaml`, the specs that `mise run e2e` selects and the documented `ARMOURY_E2E_BASE_URL`. 58 of 58 passed (6.2 min). No test, limit or deployment changed. This is not a green `mise run e2e` from the workstation.
- 2026-12-24 (close) -- `develop` pushed one time, forward from `a5fc3e15` to `e398514b` (push gate green, 134 task tests).
- 2026-12-24 (close) -- CI run 51493947382 (https://github.com/Infantry-Cloud/Armoury/actions/runs/51493947382) on `e398514b`, attempt 1: `fast`, `codeql`, `cluster` (`check:test-db` 308 of 308, the four Story 5.1 tests included; VAL-7 in 285 s), `e2e` (61, 1, 3) and `ci-gate` success (03:09:41Z). The `build` run 51493947376 passed too. The harness did not load the GitHub Actions MCP tools (`api.githubcopilot.com` had connection timeouts), so the agent called the same read-only MCP endpoint of `.mcp.json` with a script.
- 2026-12-24 (close) -- Story closed: sprint status `done`. Review: the Build review layers (pass 1); the story is not high risk. Deferred work: this story owns no open entry; DW-102 and DW-124 have progress lines, and DW-102, DW-109 (Daniel), DW-124, DW-169 and DW-177 keep their owners.
- 2026-12-24 (close) -- Linear: INF-58 is Done, with its activity note. T1-T5 stay `pending` for Reconcile (free issue limit). The epic INF-17 stays In Progress.

## Review Triage Log

Review pass 1 (2026-12-23), four layers on `anthropic/claude-fable-5-2` over the diff from `1bc95d36` to `@`: Blind Hunter (B1-B13), Edge Case Hunter (E1), Verification Gap (V1-V3), Acceptance Auditor (A1-A5). The step-03 subagent cannot be continued by the subagent tool, so the session made the patches itself.

| ID | Finding | Verdict | Evidence | Route |
|----|---------|---------|----------|-------|
| B1 | The rule sentence reads as if the place count were a tier after the issues without EPSS | low | `ranking/mod.rs` `rule()`: the place count only breaks ties | patch: the sentence says "Among equals" and names the last key |
| B2 | The property test never gives a licence issue a KEV or EPSS value | medium | the generator set both only for `vulnerability`, so the guards in `ranked()` had no test (AC 5) | patch: every kind gets both; the reference reads them only for vulnerabilities |
| B3 | "No SBOM was matched again" cannot fail: the snapshots are plain SQL | medium | no control plane code ran an activation in that test (AC 4) | patch: the test drives the real activation through the enrichment stub |
| B4 | Each selection on Home ranks the fleet, without a debounce | low | real, 0.5 to 1.2 s for each selection by a person; a debounce adds complexity; DW-109 owns the read cost | reject |
| B5 | The two rows go and come back when the sort inputs of the row change | low | occurs only when a snapshot or a scan changes the selected row | reject |
| B6 | The position can be behind when other issues change | low | true and stated (`ponytail:` in `IssueOverview.svelte`); the group count in the key would start a full ranking on each poll while software waits | reject |
| B7 | The EPSS value and its record can come from two rows with another scale | low | `epss_text` was the `max()` and `epss_id` the lookup: "0.10" beside an entry "0.1" | patch: both from the lookup |
| B8a | At equal severity the source can change between Grype and OSV at a new scan | false | both places have that severity, so each source is true; the representative rule is Story 2.10's | reject |
| B8b | An unrated OSV issue without a joined record gives neither value nor version | low | only between a snapshot that withdraws the record and the follower's pass (30 s tick), which removes the finding | reject |
| B9 | The group words are in the server and in the web catalogue | low | the server writes sentences for the API as `posture/caveats.rs` does; no caller diverges today | reject |
| B10 | No ledger entry for the `AGENTS.md` layout gap | low | agent-context file | defer: added to DW-177 |
| B11 | The evidence is weaker than the marks: no green full e2e, no single green `check` | medium | true at the time of the review | Build verification below; the close and CI run the full database step |
| B12 | `issue_order.rs` has 439 lines; two headers do not name the new read | low | AGENTS.md: under 300 lines | patch: the property test is `tests/issue_ranking.rs`; headers corrected |
| B13 | New comments have more than two lines | low | `order.rs`, `row.rs`, two test headers | patch |
| E1 | An unrated OSV issue whose record is withdrawn | low | the same as B8b | reject |
| V1 | No test can tell the highest from the lowest EPSS value of an issue | medium | pre-verified: both alias values were between the same neighbours; no issue had two places with other lists | patch: values on both sides of a neighbour, and one issue with the high value on one package of one place; the detail has a second, lower alias |
| V2 | The severity snapshot of an unrated OSV issue is never run; the rated one is not separate from the advisory's | medium | pre-verified | patch: two OSV snapshots and an unrated OSV issue in `issue_detail.rs`, with the retrieval times |
| V3 | No test shows the failed order on Home | medium | pre-verified | patch: a failed detail query in `needs-attention.test.ts` |
| A1 | Two aliases: not told apart | medium | the same as V1 | patch (V1) |
| A2 | A forged EPSS part with more than 16,383 digits gives 500 | false | `openapi.yaml` limits the cursor to 2,048 characters, and the generated server refuses a longer one with 400 | reject |
| A3 | The AC 4 test cannot fail on the match | medium | the same as B3 | patch (B3) |
| A4 | The licence guards have no test | medium | the same as B2 | patch (B2) |
| A5 | The retrieval time of an OSV severity is not asserted | low | the same as V2 | patch (V2) |

## Design Notes

The words, for example:

```
severity:  High, from GHSA-hrxh-6v49-42gf
exploited: Actively exploited: in the KEV catalogue since 2026-12-01
epss:      EPSS 0.5 for CVE-2026-0042
order:     3 of 26 in High. Actively exploited issues come first, then the highest EPSS value,
           then issues without an EPSS value, then the issues in the most places.
```

## Verification

**Commands:**
- `mise run check` -- expected: all steps passed.
- `cargo nextest run --profile ci-db` for `issue_order`, `issue_detail`, `issues`, `enrichment_*`, `software` on a test Pod -- expected: passed.
- `mise run e2e` and a read of `/api/v1/findings` and `/api/v1/findings/{id}` on the dev deployment -- expected: the order of the amendment on real data.
