---
title: 'Story 5.3: Record triage decisions as evidence'
type: 'feature'
created: '2026-12-24'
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

**Problem:** Nobody can record how an issue is handled. The status of every issue is fixed to `untriaged` in SQL, so Home and Issues count every issue as not reviewed.

**Approach:** A new `triage` module stores each decision as one insert-only row with its ledger entry, and one operation records it. The issue reads compute the current status from the decisions at read time, so every surface that reads the findings API shows it. The design is in `architecture.md`, "Triage decisions".

## Acceptance Criteria (from epics.md, Story 5.3)

1. **Given** the N3 decision recorded in Story 2.4 planning (key ID changes) **When** a finding's key ID changes after a DB update **Then** its recorded decisions and history stay attached to the issue and it does not return to Not reviewed yet, proven by a test.
2. **Given** an analyst or admin, using the decision API (the form arrives in Story 5.4) **When** they `POST` a decision with status (`not_affected` / `mitigated` / `accepted` / `fix_planned`) and a justification — required for `not_affected`, `mitigated` and `accepted`, optional for `fix_planned` (D7) **Then** it is stored with author, UTC timestamp and UUIDv7, and appended to the evidence ledger in the same transaction (FR14, NFR11, ARCH15) **And** a missing required justification or a status outside the locked enum is rejected with 422 **And** the UI shows the statuses as Not impacted, Mitigated, Risk accepted and Fix planned, and the derived `untriaged` as Not reviewed yet; the API enums, exports and VEX keep the technical terms (ARCH15).
3. **Given** an existing decision **When** a new decision is recorded for the same issue **Then** it supersedes the old one; both remain in history, and there is no update or delete endpoint **And** every decision in this story has scope All places (`all_places`): this vulnerability or licence in this package version on every piece of software that has it, including software found later (FR14, ARCH38); the issue-wide status is the latest All places decision, or Not reviewed yet when there is none; per-software decisions ("Only this software") arrive in Story 5.8.
4. **Given** an auditor **When** they attempt to record a decision **Then** the API returns 403 (Story 5.4 keeps the review panel absent for auditors).
5. **Given** a recorded decision **When** Home, Issues, Software detail and the posture API render **Then** they show the current status and use it in counts, counting issues, not places (for example "2 Critical not reviewed yet"), consistently across every surface (FR14 propagation) **And** the findings API returns the current decision on every finding, so other teams can consume it (FR14 team consumption; VEX export follows in Story 5.6, the `triage_status` metric label in Story 8.3).
6. **Given** a finding that is resolved by a feed update and later reappears **When** it reappears **Then** its previous decisions are still attached and visible.

## Boundaries & Constraints

**Always:** The amendment in `architecture.md` is the design. The row and its ledger entry commit together. The database login of the application can only insert and read decisions. Status and counts come from the server. The justification is stored as the person wrote it (outer whitespace trimmed), HTML characters included. The author is the signed-in user, never a field of the body.

**Never:** No review panel, History tab or other new UI (5.4, 5.5), no `artifact` scope and no Mixed (5.8), no VEX (5.6, 5.7), no metric (8.3), no licence issues (Epic 7). No update or delete operation. No status column on `scan.findings` and no read model (DW-109). No new dependency. No hand edit of generated code or `AGENTS.md`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| Record | `{"status":"not_affected","justification":" The lookup is off. "}` | 201 with the decision: `id`, `status`, `justification` trimmed, `scope`, `vulnerability_id`, `author`, `decided_at` | N/A |
| Fix planned | no, `null` or blank justification | 201, no `justification` | N/A |
| Justification missing | the other three statuses with none, `null` or blank | nothing stored | 422 `invalid_decision` |
| Bad value | `status` `untriaged`, `fixed` or absent; `scope` `artifact`; above 4,000 characters; NUL | nothing stored | 422 `invalid_decision` |
| Not JSON | a cut body; another content type | nothing stored | 400 `invalid_request`; 415 |
| HTML in the reason | `We escape <script> & "x"` | stored and returned unchanged | N/A |
| No such issue | unknown, malformed or resolved ID | nothing stored | 404 `not_found` |
| Auditor; no session | valid body | nothing stored | 403; 401 |
| Two at once | parallel decisions on one issue | all kept, each supersedes the one before, the last applies | N/A |
| Write fails | the row cannot be inserted | no ledger entry | 500 |
| Other package version | same vulnerability, other version or type | stays `untriaged` | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/migrations/0034_triage.sql` (new) -- schema `triage`, table `triage.decisions` (`id` PK, `entry_seq` unique, `vulnerability_id`, `package_type`, `package_name`, `package_version`, `scope`, `status`, `justification`, `decided_by`, `user_name`, `decided_at`, `supersedes`), its checks, an index on the package, `evidence.enable_history` as in `0030_signatures.sql`. Grants (SELECT, INSERT) in `src/postgres/migrate.rs::grant`.
- `control-plane/src/evidence/mod.rs` -- `append` passes `supersedes => NULL`. Add `append_superseding(tx, fact, Option<Uuid>)`; `append` calls it. `hold_chain` takes the chain lock early. `evidence.append` needs READ COMMITTED.
- `control-plane/src/triage/{mod,store,api}.rs` (new) -- `Triage` (pool); `store.rs`: `record`, `attached` (every decision of an issue) and the SQL that the issue reads share; `api.rs`: the operation. The generated handler cannot serve it: `check_xss_string` refuses HTML in any string, and `httpapi::error_envelopes` turns its 422 into 400. So `api.rs` takes over the route inside RBAC, as `feeds/bundle/import/api.rs::take_over` does: `axum::Json::<models::TriageDecisionInput>::from_request`, `Claims` from the extensions, `error_body`/`envelope`; the trait method is a stub that logs an error.
- `control-plane/src/posture/issues/store.rs::listed` -- `status` is the constant `'untriaged'` in `places`, and `triage_status` in `listed`. Replace both: a CTE `decided` (the latest attached decision per group key; `aliases @> ARRAY[..]` uses the GIN index), joined in `grouped`. The `bool_or(status = ..)` columns, `STATUS` and `counts.rs` stay.
- `control-plane/src/posture/issues/row.rs` -- `id(alias)` is the issue ID in SQL: `triage` uses it. `select` gains one lateral join for the current decision's columns (it has `x.aliases`). `mod.rs::item` maps them; `detail` adds `decisions`.
- `control-plane/src/{main,httpapi/mod}.rs`, `httpapi/{tests,route_test}.rs` -- `Api.triage`, the route layer.
- `api/openapi.yaml` -- `recordDecision` under `/api/v1/findings/{id}/decisions` (tag `triage`, `x-armoury-role: analyst`); schemas `DecisionStatus`, `DecisionScope`, `TriageDecisionInput`, `TriageDecision`; `FindingGroup.decision` (optional), `FindingDetail.decisions` (required). Then `mise run gen:api`.
- `web/src/lib/messages/catalogue.ts` (`REVIEW_STATUSES`), `lib/design/StatusChip.svelte`, `lib/issues/{IssueRow,IssueOverview}.svelte`, `routes/(app)/OpenIssues.svelte` -- they already read `triage_status` and the counts. No change; the `FindingDetail` fixtures (`needs-attention.test.ts`, `e2e/{home,issues}.spec.ts`) gain `decisions`.
- Tests to reuse: `tests/blackbox/findings.rs` (`served`, `finding`, `resolve`), `evidence.rs`, `store.session_for(role)`, `tests/roles.rs`, `tests/issue_filters.rs`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `architecture.md` "Triage decisions", `epic-5-context.md` -- the build rules -- all ACs.
- [ ] T2 `0034_triage.sql`, `postgres/migrate.rs`, `evidence/mod.rs` -- the store, its grants and the superseding entry -- AC 2, 3.
- [ ] T3 `api/openapi.yaml`, `mise run gen:api`, `src/triage/`, `httpapi/mod.rs`, `main.rs` -- the operation -- AC 2, 3, 4.
- [ ] T4 `posture/issues/{store,row,mod}.rs` -- the current status, the decision on each issue, every decision in the detail -- AC 1, 3, 5, 6.
- [ ] T5 `control-plane/tests/{decisions,decision_attachment}.rs` (new, in `tests/database.rs`), `issue_filters.rs`, `roles.rs` -- the matrix, the attachment and a row in each status -- AC 1 to 6.
- [ ] T6 `web/` fixtures and a test that each surface shows a reviewed issue and its counts -- AC 2, 5.

**Deferred work this story owns or touches:**
- DW-206 (owner: Story 5.3 for a row in each status, medium): `issue_filters.rs` gets one issue in each status. The licence rows stay with Story 7.4, Mixed with Story 5.8.
- DW-113 (the Epic 2 trace gaps): G7 (a key change keeps the decision) and the reviewed branch of G14 close here; the licence branch stays with Story 7.4.
- DW-109 (owner: Daniel, high): the same reads gain a join. Record the list times before and after.
- DW-177 (`AGENTS.md` layout), DW-169 (`check:test-db` deadline): two more files.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 | `tests/decision_attachment.rs::a_decision_stays_on_its_issue_when_the_key_id_changes` | served binary + test DB | |
| 2 | `tests/decisions.rs::{a_decision_is_stored_with_its_ledger_entry, a_bad_decision_stores_nothing, a_failed_write_leaves_no_ledger_entry}`; `catalogue.test.ts` (the five labels) | served binary + test DB; web unit | |
| 3 | `tests/decisions.rs::{a_new_decision_supersedes_the_last, decisions_at_once_form_one_chain, the_application_cannot_change_a_decision}`; `tests/decision_attachment.rs::a_decision_covers_software_found_later` | served binary + test DB | |
| 4 | `tests/decisions.rs::only_an_analyst_or_admin_records_a_decision`; `tests/roles.rs` (route test) | served binary + test DB | |
| 5 | `tests/issue_filters.rs::each_review_status_filters_and_counts`; web tests of Home, Issues and Software rows with a reviewed issue | served binary + test DB; web unit | |
| 6 | `tests/decision_attachment.rs::a_finding_that_comes_back_keeps_its_decisions` | served binary + test DB | |

## Implementation Notes

## Spec Change Log

- 2026-12-24 -- Unattended: choices that the planning files left open, recorded in `architecture.md` "Triage decisions". (a) The decision's ID, time and order are those of its ledger entry. (b) The operation is `POST /api/v1/findings/{id}/decisions` with an optional `scope` that accepts only `all_places`, so a client that asks for one piece of software gets 422 and not a fleet-wide decision. (c) The code is `invalid_decision`; a justification has at most 4,000 characters. (d) The history is `decisions` in the issue detail; Story 5.5 builds the audit trail. (e) Two decisions at once are both kept and the later one applies; EXPERIENCE Open item 30 stays open for Story 5.4.
- 2026-12-24 -- Unattended: "the posture API" in AC 5 is the findings list of the `posture` module, whose `page.counts` Home, Issues and the badge read. `GET /api/v1/posture` holds coverage and the open-issue trend; a reviewed issue stays open (EXPERIENCE Home: "312 not reviewed yet · 782 reviewed" of 1,094 open), so it does not change.
- 2026-12-24 -- Unattended: risk `normal`. The story writes through the existing ledger function and the existing role check; it changes neither, and `flow.json` does not list it.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,700 tokens, inside the 4,000-token target; no split.

## Review Triage Log

## Design Notes

- **Finding the issue of an ID:** the ID is a hash of the key, so `record` hashes the keys of the findings in scope and keeps the match. It does this before the chain lock, so other ledger writers do not wait for it.
- **`supersedes` across a split:** when a GHSA key becomes two CVE keys, its decision applies to both issues. A new decision on one supersedes it there only; the other issue keeps it, because attachment and not `supersedes` decides what applies.
- **Time:** the row takes `recorded_at` and `seq` from its ledger entry in the same statement that inserts it.

## Verification

**Commands:**
- `mise run check` -- expected: all steps passed.
- `cargo nextest run --profile ci-db` for `decision*`, `issue*`, `evidence_*`, `roles`, `grants` on a test Pod -- expected: passed.
- `mise run dev:migrate`, then record a decision on the dev deployment with the API -- expected: Home, Issues, the badge and Software detail show the status and the same counts; the ledger verifies; the list time is recorded for DW-109.
