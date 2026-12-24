---
title: 'Story 5.3: Record triage decisions as evidence'
type: 'feature'
created: '2026-12-24'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '18b8101cf17662048e0d6571ffc00d8db0fbe75a'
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
- [x] T1 `architecture.md` "Triage decisions", `epic-5-context.md` -- the build rules -- all ACs.
- [x] T2 `0034_triage.sql`, `postgres/migrate.rs`, `evidence/mod.rs` -- the store, its grants and the superseding entry -- AC 2, 3.
- [x] T3 `api/openapi.yaml`, `mise run gen:api`, `src/triage/`, `httpapi/mod.rs`, `main.rs` -- the operation -- AC 2, 3, 4.
- [x] T4 `posture/issues/{store,row,mod}.rs` -- the current status, the decision on each issue, every decision in the detail -- AC 1, 3, 5, 6.
- [x] T5 `control-plane/tests/{decisions,decision_attachment}.rs` (new, in `tests/database.rs`), `issue_filters.rs`, `roles.rs` -- the matrix, the attachment and a row in each status -- AC 1 to 6.
- [x] T6 `web/` fixtures and a test that each surface shows a reviewed issue and its counts -- AC 2, 5.

**Deferred work this story owns or touches:**
- DW-206 (owner: Story 5.3 for a row in each status, medium): `issue_filters.rs` gets one issue in each status. The licence rows stay with Story 7.4, Mixed with Story 5.8.
- DW-113 (the Epic 2 trace gaps): G7 (a key change keeps the decision) and the reviewed branch of G14 close here; the licence branch stays with Story 7.4.
- DW-109 (owner: Daniel, high): the same reads gain a join. Record the list times before and after.
- DW-177 (`AGENTS.md` layout), DW-169 (`check:test-db` deadline): two more files.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 | `tests/decision_attachment.rs::a_decision_stays_on_its_issue_when_the_key_id_changes` | served binary + test DB | test DB passed |
| 2 | `tests/decisions.rs::{a_decision_is_stored_with_its_ledger_entry, a_failed_write_leaves_no_ledger_entry}`; `tests/decision_refusals.rs::{a_bad_decision_stores_nothing, an_issue_that_goes_while_the_decision_waits_gets_none}`; `web/src/routes/(app)/reviewed-issues.test.ts` "Issues and Software show the status of each decision on its row" (the five labels) | served binary + test DB; web unit | test DB passed; web unit passed |
| 3 | `tests/decisions.rs::{a_new_decision_supersedes_the_last, decisions_at_once_form_one_chain}`; `tests/decision_refusals.rs::the_application_cannot_change_a_decision`; `tests/decision_attachment.rs::a_decision_covers_software_found_later` | served binary + test DB | test DB passed |
| 4 | `tests/decision_refusals.rs::only_an_analyst_or_admin_records_a_decision`; `tests/roles.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller` | served binary + test DB | test DB passed |
| 5 | `tests/issue_filters.rs::each_review_status_filters_and_counts`; `web/src/routes/(app)/reviewed-issues.test.ts` (its three tests: rows, selected issue, counts) | served binary + test DB; web unit | test DB passed; web unit passed; seen on dev |
| 6 | `tests/decision_attachment.rs::a_finding_that_comes_back_keeps_its_decisions` | served binary + test DB | test DB passed |

## Implementation Notes

- **Body check:** `api.rs` reads the body as `Json<serde_json::Value>` and then as `TriageDecisionInput`, not directly: `serde_json` calls `"status": null` (or a number) a syntax error, so axum answered 400 and the matrix asks for 422. Any other field gives 422 (review finding B4).
- **`supersedes`** is in the row and in the ledger entry and not in the API answer; `decisions` is newest first, and the first one applies.
- **List times (DW-109):** on the dev deployment (39,442 findings, 12,952 issues, end to end over a slow link, medians of 8 reads): before 1.04 s (default list), 1.10 s (`status=untriaged`), 0.87 s (Needs attention); after, with 2 decisions, 1.65 to 1.77 s, 1.47 to 1.93 s and 1.0 to 1.63 s in three runs, two of them beside a test run. In `psql` the join adds about 0.1 s to each ranking (171 to 388 ms before, 298 to 427 ms after), and a request ranks two times. With 10,000 decisions in a temporary table one ranking took about 1.1 s. Two other forms (the newest decision found inside `places`; a hash aggregate and not `DISTINCT ON`) were not faster, so the planned form stays.
- **Seen on dev (2026-12-24, schema 34):** two decisions on `CVE-2026-111497` in `brotli-libs` 1.0.9-r5 (they stay in the dev ledger). The needs-attention count of the API went from 1,193 to 1,192, and Home, Issues and the badge show 1,192; Home reads "12,951 not reviewed yet · 1 reviewed"; the Issues row, its Overview and the Software row show Not impacted; the ledger verifies (`intact`).

## Spec Change Log

- 2026-12-24 -- Unattended: choices that the planning files left open, recorded in `architecture.md` "Triage decisions". (a) The decision's ID, time and order are those of its ledger entry. (b) The operation is `POST /api/v1/findings/{id}/decisions` with an optional `scope` that accepts only `all_places`, so a client that asks for one piece of software gets 422 and not a fleet-wide decision. (c) The code is `invalid_decision`; a justification has at most 4,000 characters. (d) The history is `decisions` in the issue detail; Story 5.5 builds the audit trail. (e) Two decisions at once are both kept and the later one applies; EXPERIENCE Open item 30 stays open for Story 5.4.
- 2026-12-24 -- Unattended: "the posture API" in AC 5 is the findings list of the `posture` module, whose `page.counts` Home, Issues and the badge read. `GET /api/v1/posture` holds coverage and the open-issue trend; a reviewed issue stays open (EXPERIENCE Home: "312 not reviewed yet · 782 reviewed" of 1,094 open), so it does not change.
- 2026-12-24 -- Unattended: risk `normal`. The story writes through the existing ledger function and the existing role check; it changes neither, and `flow.json` does not list it.
- 2026-12-24 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"). The spec is about 3,700 tokens, inside the 4,000-token target; no split.
- 2026-12-24 -- Linear: INF-60 is In Progress. Creating the task issues failed with the free issue limit; T1-T6 (`task:story:5:5.3:t1`..`t6`) are `pending` in the manifest for Reconcile.
- 2026-12-24 -- Build review pass 1 (Review Triage Log): patched B3/E1, B4, B6/V2, B9/A3, B11/A6 (the tests), V1, V3, A1, A2, A4, A5. Deferred: B1 (DW-109), B8 (DW-208), B11 for `main.rs` (DW-209). Rejected with evidence: B2, B5, B7, B10, E2. New from the Build: DW-210 (Story 9.7) and DW-211 (a test). `architecture.md` now says that `supersedes` is for each issue and that another field in the body gives 422.
- 2026-12-24 -- Database tests on the review patches, each run on a Pod of its own over the port-forward: 95 of 96 passed (decisions, issues, posture, software, evidence, roles, grants, OSV, enrichment issues, end of life, re-evaluation runs). The failure, `issue_detail::the_detail_explains_the_order`, passed in the next run (DW-211). In that run `decisions_at_once_form_one_chain` failed: 8 decisions that wait for each other passed the test client's read limit over the port-forward. It now sends 4 at once, and the 8 tests of `decisions` and `decision_refusals` passed again. The full `check:test-db` did not run (DW-169); CI runs it at the close.
- 2026-12-24 -- `mise run e2e` against `localhost:8080` on the patch: 38 passed, 4 failed, 26 did not run; the specs of Home and Issues passed. The failures were three 30 s sign-in hooks and one 5 s render bound (DW-102). The four spec files with a failure then passed in a run of their own (30 of 30), so each of the 68 tests passed, but not in one run. The close stage must run `mise run e2e`.
- 2026-12-24 -- On the dev deployment (schema 34, the patched build) the refusals answer 422 `invalid_decision`, also for `"scopes"` and `"scope": "artifact"`; the decided issue keeps its two decisions, the counts are 12,951 not reviewed yet and 1 reviewed, and the ledger is `intact` (7,549 entries).
- 2026-12-24 -- Build verification on the final patch: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check`: all steps passed (495 Rust, 677 web tests); `check:test-tasks` 134 of 134 with the same variable (DW-136). Linear: INF-60 is In Review, with its note. Build ends: spec `done`, sprint status `review`; the loop runs the close stage next (no push). The session stops its `mise run dev`, so the close stage must start it.
- 2026-12-24 (close) -- `localhost:8080` did not answer at the start, because the Build session had stopped `mise run dev`. Unattended: the agent started it, as the Build record asks, and did not stop the stage. `/api/v1/readyz` then answered `{"status":"ready","schema_version":34}` (`/readyz` is answered by the web app, DW-207). One SHA-256 over `control-plane/src`, `control-plane/migrations`, `web/build` and the Cargo files was equal in the Pod and on the workstation, before and after the e2e runs.
- 2026-12-24 (close) -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on the final patch: `check: all steps passed` (DW-136 is the reason for the variable).
- 2026-12-24 (close) -- `mise run e2e` from the workstation: 38 passed, 2 failed, 28 did not run. Both failures were the 30 s sign-in hook (`issues.spec.ts`, `palette.spec.ts`), while one `kubectl` call took 8 to 10 s (DW-102). So there is **no green `mise run e2e` from the workstation** on the final patch.
- 2026-12-24 (close) -- Unattended: as at the closes of Stories 5.1 and 5.2, the e2e result of record is a browser inside the cluster against the same dev deployment (`okteto test` with a temporary manifest outside the repository, the image of `okteto.yaml`, the specs that `mise run e2e` selects). 68 of 68 passed (7.5 min). No test, limit or deployment changed.
- 2026-12-24 (close) -- `develop` pushed one time, forward from `f0ae09e0` to `5fd137ae`; the push gate passed (`check:test-tasks` 134 of 134).
- 2026-12-24 (close) -- CI run 51614403428 (https://github.com/Infantry-Cloud/Armoury/actions/runs/51614403428) on `5fd137ae`, attempt 1, read through the GitHub Actions MCP: `fast`, `codeql`, `cluster` (`check:test-db` 321 of 321, with each test of the AC table; VAL-7 in 311 s), `e2e` (71, 1, 3) and `ci-gate` success (15:53:01Z). This is the first full `check:test-db` run of the story. The `build` run 51614403460 passed too.
- 2026-12-24 (close) -- Story closed: sprint status `done`. Review: the Build review layers (pass 1); the story is not high risk. Deferred work: DW-113 moves to Story 7.4 and Daniel, because this story closed G7 and the reviewed branch of G14; the part of DW-206 for this story was closed in the Build. This story owns no open entry. DW-109 (Daniel), DW-208 and DW-211 (Story 5.4), DW-209 (Story 5.5 at the latest), DW-210 (Story 9.7), DW-102, DW-124, DW-136, DW-169, DW-177 and DW-207 keep their owners.
- 2026-12-24 (close) -- Linear: INF-60 is Done, with its activity note. T1-T6 stay `pending` for Reconcile (free issue limit). The drift gate shows no step that needs Daniel; its 18 open steps are of other stories and stay for Reconcile. The epic INF-17 stays In Progress.

## Review Triage Log

Review pass 1 (2026-12-24), four layers on `anthropic/claude-fable-5-2` over the diff from `18b8101c` to `@`: Blind Hunter (B1-B11), Edge Case Hunter (E1-E2), Verification Gap (V1-V3), Acceptance Auditor (A1-A6). The step-03 subagent cannot be continued by the subagent tool, so the session made the patches itself.

| ID | Finding | Verdict | Evidence | Route |
| B1 | The status join reads every finding again and does not use the GIN index | medium | true at few decisions. Measured on the dev database (best of 5; 2, 100, 1,000 and 11,000 decisions): this form 84, 46, 197 and 945 ms; a lateral join from the decisions 22, 82, 1,151 and 9,581 ms; an equality join on the unnested aliases 113, 89, 104 and 714 ms. No form is better at each size, and the read was above its bound before this story | defer: DW-109 |
| B2 | Each `POST` hashes the key of every finding | low | 187 ms at 39,442 findings, one time for each decision of a person, before the chain lock | reject; the number is in DW-109 |
| B3 | A decision can be recorded on an issue that left the scope while it waited | medium | the issue is read before the chain lock, and its aliases after it | patch: no alias left gives 404, with a test |
| B4 | An unknown field is ignored on a permanent, fleet-wide write | medium | `"scopes": "artifact"` recorded an `all_places` decision | patch: 422, in the contract too (`additionalProperties: false`), with tests |
| B5 | Immutability and the tie to the ledger rest on the grants | false | the application login has no UPDATE or DELETE; a change by the owner login writes the old version to `triage.decisions_history`, the rule of every evidence table, and the ledger holds the full content | reject |
| B6 | `supersedes` says more than is true when a decision covers several issues | medium | the test of AC 1 has this case | patch: `architecture.md` says that it is for each issue, and the test reads the stored value |
| B7 | A decision reaches an issue with another key ID through a shared alias | false | this is the decided rule (N3, `architecture.md`), and `decision.vulnerability_id` names the ID it was made on | reject |
| B8 | No protection against a repeated `POST`, and no precondition | medium | true; EXPERIENCE Open item 30 has no rule yet, and no form sends decisions before Story 5.4 | defer: DW-208 |
| B9 | The contract does not say what `null` is and that the limit is after the trim | low | true | patch: the description. Reject the rest: no other operation declares its 413 |
| B10 | `posture` and `triage` import each other, and the scope rule has copies | low | true; the copies in `posture` are older than this story, and `triage` uses the shared `IN_SCOPE` | reject |
| B11 | `main.rs` has two lines left; `tests/decisions.rs` is above 300 lines | medium | 498 lines, and the gate fails above 500 | patch: the tests are in two files; defer `main.rs`: DW-209 |
| E1 | The issue goes while the `POST` waits | medium | the same as B3 | patch (B3) |
| E2 | A reason of invisible characters passes | low | true, and "." passes too; the server cannot judge a reason | reject |
| V1 | No test shows a 404 for an issue only on software out of scope | medium | pre-verified | patch: one case |
| V2 | `supersedes` through an alias is not asserted | medium | pre-verified | patch (B6) |
| V3 | A reason of 4,000 characters never reaches Postgres in a test | medium | pre-verified | patch: 4,000 `é`, read back |
| A1 | The "posture API" reading has no test | low | true | patch: the trend and the issue count of a piece of software stay after decisions. The reading is in the Change Log for Daniel |
| A2 | "UTC" has no assertion that can fail | low | true | patch: `decided_at` ends with `Z` |
| A3 | Contract and handler disagree on `justification` | low | the same as B9 | patch (B9) |
| A4 | Three rows of the AC table name no test, and the web labels come from the map under test | low | true | patch: the names, and literal labels in the web test |
| A5 | The recorded run misses tests that read the changed SQL; DW-169 has no note | medium | true | patch: a wider run (Change Log) and the note |
| A6 | `tests/decisions.rs` has 369 lines | low | the same as B11 | patch (B11) |

## Design Notes

- **Finding the issue of an ID:** the ID is a hash of the key, so `record` hashes the keys of the findings in scope and keeps the match. It does this before the chain lock, so other ledger writers do not wait for it.
- **`supersedes` across a split:** when a GHSA key becomes two CVE keys, its decision applies to both issues. A new decision on one supersedes it there only; the other issue keeps it, because attachment and not `supersedes` decides what applies.
- **Time:** the row takes `recorded_at` and `seq` from its ledger entry in the same statement that inserts it.

## Verification

**Commands:**
- `mise run check` -- expected: all steps passed.
- `cargo nextest run --profile ci-db` for `decision*`, `issue*`, `evidence_*`, `roles`, `grants` on a test Pod -- expected: passed.
- `mise run dev:migrate`, then record a decision on the dev deployment with the API -- expected: Home, Issues, the badge and Software detail show the status and the same counts; the ledger verifies; the list time is recorded for DW-109.
