---
title: 'Story 5.1: Deterministic, explainable issue order'
type: 'feature'
created: '2026-12-23'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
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
- [ ] T1 `_bmad-output/planning-artifacts/architecture.md`, `EXPERIENCE.md` -- the amendment -- AC 1, 5.
- [ ] T2 `control-plane/src/ranking/order.rs`, `control-plane/src/posture/issues/{store,mod}.rs`, `control-plane/tests/issue_order.rs` (new, in `tests/database.rs`) -- the order, the EPSS join, the cursor, the property test -- AC 2, 4, 5.
- [ ] T3 `api/openapi.yaml`, `mise run gen:api` -- the detail operation and its schemas -- AC 3.
- [ ] T4 `control-plane/src/ranking/mod.rs`, `control-plane/src/posture/issues/{store,mod,api}.rs`, `control-plane/tests/issue_detail.rs` (new) -- the explanation and the endpoint -- AC 3, 5.
- [ ] T5 `web/src/lib/issues/issues.ts`, `web/src/lib/messages/issues.ts`, `web/src/lib/design/TechnicalDetails.svelte`, `web/src/routes/(app)/IssueOverview.svelte` and tests -- the two rows -- AC 3.

**Deferred work this story owns or touches:**
- DW-109 (owner: Daniel, high): the findings read misses the p95 bound. This story adds the EPSS join to that read; it records the time before and after and adds it to the entry.
- DW-169 (`check:test-db` deadline): two more test files.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | `architecture.md` "Issue order (ARCH29, decided 2026-12-23)" (read); Change Log `Unattended: plan approved` | manual | recorded (plan) |
| 2 | `tests/issue_order.rs::generated_issues_always_sort_the_same_way` (property: seeds, shuffled rows, exploited first, reference order, keyset pages); `tests/issue_order.rs::the_list_sorts_by_group_exploited_epss_places_and_key` | test DB; served binary + test DB | planned |
| 3 | `tests/issue_detail.rs::the_detail_explains_the_order`; `ranking/mod.rs` unit tests (words); `TechnicalDetails.test.ts` (rows) | served binary + test DB, unit, web unit | planned |
| 4 | `tests/issue_order.rs::a_new_snapshot_or_severity_changes_the_order_without_a_match` | served binary + test DB | planned |
| 5 | `tests/issue_order.rs::generated_issues_always_sort_the_same_way` (licence kinds, no EPSS, no severity); `tests/issue_detail.rs` (an unrated issue, no EPSS value) | test DB; served binary + test DB | planned |

## Implementation Notes

## Spec Change Log

- 2026-12-23 -- Unattended: AC 1. The exact order is recorded in `architecture.md` ("Issue order") and approved under Daniel's standing approval for the unattended loop. Choices in it that the planning files left open: issues without an EPSS value come last in their group; the most places first at equal EPSS (as since Story 2.10); violations before warnings in Licences; byte order for the stable key. `EXPERIENCE.md` Issues and Open item 1 follow.
- 2026-12-23 -- Unattended: risk `normal`. No authentication, authorisation, signing or tamper-evidence change; the new read has the auditor role as the list does.
- 2026-12-23 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 2,800 tokens, inside the 4,000-token target; no split.
- 2026-12-23 -- Linear: the drift gate shows only known pending work (4.12 to 4.15 not published, changed bodies). INF-58 and the epic INF-17 are In Progress. Creating the task issues failed with the free issue limit; T1-T5 (`task:story:5:5.1:t1`..`t5`) are `pending` in the manifest for Reconcile.

## Review Triage Log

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
