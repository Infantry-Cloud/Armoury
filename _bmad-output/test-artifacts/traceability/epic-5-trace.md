---
epic_end: 'pending'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-map-criteria', 'step-04-analyze-gaps', 'step-05-gate-decision']
lastStep: 'step-05-gate-decision'
lastSaved: '2026-12-26'
workflowType: 'testarch-trace'
gateType: 'epic'
gateDecision: 'FAIL'
coverageBasis: 'acceptance_criteria'
oracleConfidence: 'high'
oracleResolutionMode: 'formal_requirements'
oracleSources: ['_bmad-output/planning-artifacts/epics.md#epic-5', '_bmad-output/implementation-artifacts/spec-5-*.md']
externalPointerStatus: 'not_used'
collectionMode: 'contract_static'
inputDocuments:
  - '_bmad-output/planning-artifacts/epics.md'
  - '_bmad-output/implementation-artifacts/spec-5-1 to spec-5-10 (AC-to-test tables)'
  - '_bmad-output/implementation-artifacts/epic-5-unattended-decisions.md'
  - 'Portfolio: list_decisions and list_items (2026-12-26)'
---

# Traceability Report: Epic 5 (Prioritise and triage findings)

- **Target:** Epic 5, Stories 5.1 to 5.10, 54 acceptance criteria (ACs) from `epics.md`
- **Date:** 2026-12-26
- **Evaluator:** TEA trace workflow (`bmad-testarch-trace`), unattended BMAD loop
- **Code under trace:** `3c907d0422d9` (`develop`), CI run 51943315301
- **Machine-readable matrix:** `epic-5-trace.json` (each AC with its priority, coverage, main tests, gaps, weak spots,
  and the errors of each spec table)

## Gate Decision: FAIL

| Rule | Required | Actual | Result |
| --- | --- | --- | --- |
| 1. P0 criteria with FULL coverage | 100 % | 94 % (16 of 17) | **NOT MET** |
| 2. All criteria with FULL coverage | 80 % or more | 94 % (51 of 54) | MET |
| 3. P1 criteria with FULL coverage | 80 % or more (90 % for PASS) | 89 % (17 of 19) | CONCERNS |
| No criterion without a test | 0 with NONE | 0 | MET |
| Latest CI `ci-gate` on the code under trace | green | green (run 51943315301, attempt 1) | MET |

**Reason.** One P0 criterion is PARTIAL: Story 5.6 AC 4 (the VEX export). When one registry is behind two connections,
and an analyst makes an "Only this software" decision for one of the two copies, the OpenVEX file gives **two different
statuses for the same product**. A probe gave `affected` and `not_affected` for one product and one vulnerability. A
scanner that reads the file can then hide a real match. This is a product defect without a test (Portfolio item 163).

**This was a close call, and you can see both sides.** The first reviewer rated the criterion FULL and named the case as a
weak spot. After the probe, a second reviewer rated it PARTIAL, because `architecture.md` promises one statement for such a
product. If you read "product" as one row in Armoury, the criterion is FULL and the gate is CONCERNS (P1 is 89 %). The
trace takes the stricter reading. The priority P0 was set before the reviews and did not change.

**What closes it.** The fix is small: one rule in `control-plane/src/triage/vex/openvex.rs`, one unit test and one sentence
in `architecture.md`. With that fix and the small browser test of G2, P0 is 100 %, P1 is 94 % and the gate is PASS.

## Coverage Summary

| Priority | Criteria | FULL | Coverage | Status |
| --- | --- | --- | --- | --- |
| P0 | 17 | 16 | 94 % | **FAIL** (100 % required) |
| P1 | 19 | 17 | 89 % | CONCERNS (80 % minimum, 90 % for PASS) |
| P2 | 18 | 18 | 100 % | information |
| P3 | 0 | 0 | n/a | n/a |
| **Total** | **54** | **51** | **94 %** | PASS (80 % minimum) |

- PARTIAL: 3 criteria. NONE: 0 criteria.
- DOCUMENT: 8 planning criteria ask for a recorded and approved decision. The table counts them as FULL. Each approval is
  your standing approval for the loop; you did not read these plans.
- P0 is authorisation, tamper evidence, lost decisions, and the rule that a gap or a finding that waits never shows as
  clean. The VEX export is P0 because a wrong status there can hide a vulnerability. P1 is the primary journey of a
  story. P2 is the rest.

## Method

1. The oracle is the current text of the ACs in `epics.md`. A script counted 54 ACs in the 10 stories.
2. Five fresh-context reviewers with read tools judged two stories each from the test bodies. A sixth judged only
   Story 5.6 AC 4 from zero, after a probe proved the defect. No rating was changed by hand.
3. **Model:** `anthropic/claude-fable-5-2` had a rate limit (429) in both tries of each reviewer. So the reviewers ran on
   the session model, `anthropic/claude-opus-5-6`, as the team policy permits. That is also the model that built the
   stories. The advisor had the same limit, so no other model saw this trace.
4. A script confirmed that each of the 223 test references exists in its file. Each Rust test and each browser test of
   the matrix is in the log of run 51943315301 as passed. Vitest prints only totals: 822 of 822.
5. The probe was a test in a copy of the crate in `/tmp`. The trace changed no code and no test.

## Latest Test Results

| Where | Run | Commit | Result |
| --- | --- | --- | --- |
| CI `fast` | 51943315301, attempt 1 | `3c907d0422d9` | success: nextest 526 of 526, Vitest 822 of 822 in 66 files, task and chart tests 140 of 140 |
| CI `cluster` | 51943315301 | `3c907d0422d9` | success: nextest `ci-db` 355 of 355 in 806 s, 0 skipped; VAL-7 1 of 1 |
| CI `e2e` | 51943315301 | `3c907d0422d9` | success: 117 of 117, durability 1 of 1, air gap 3 of 3 |
| CI `codeql`, `ci-gate` | 51943315301 | `3c907d0422d9` | success |
| CI, all jobs | 51958965103, attempt 1 (the epic end push) | `cdf56e835b24` (documents only) | **failure** of one test in `cluster`: a race in the test (item 166); see "Epic End" |
| `mise run e2e` | dev deployment, 2026-12-26 | the code under trace | 114 of 114 in 13.8 min |

**Dev deployment** (`localhost:8080`, `/api/v1/readyz` 200, schema 37). The 935 source, contract, migration and web files in
the Pod equal the workstation's (SHA-256). A read-only browser script on the real data (13,196 findings) showed:

- The list has the same order in two reads. The detail explains it in words, for example "1 of 1165 in Critical".
- `/issues?review=all` opens `/findings?review=all`. The list keeps its scroll place after a click, `J` and `K`.
- Reports says "Chain intact — 8,634 entries, verified just now", with the latest checkpoint and the offline command.
- Both VEX formats have 21 statements. No product has two answers, because this data has no registry behind two
  connections.

## Traceability Matrix

"Where" names the CI job: `fast`, `cluster` or `e2e`. `document` is a planning artifact, `manual` a diff that was read.
Paths are short: `x.rs:N` without a folder is `control-plane/tests/`, a path that starts with a module name is
`control-plane/src/`, `routes/` and `lib/` are `web/src/`, `*.spec.ts` is `web/e2e/`. The stories are in build order.

### Story 5.1: Deterministic, explainable issue order

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: The exact order (groups, severity-source precedence, exploited first, raw EPSS, stable key, Licences group) is an approved architecture.md amendment. | P2 | DOCUMENT | `architecture.md:330` Issue order (ARCH29, decided 2026-12-23, Story 5.1 amendment), lines 330-336 | document |  |
| 2: Each finding falls in its group, exploited sorts first in the group, then EPSS, places and a byte-wise stable key; a property test checks determinism and exploited-first. | P1 | FULL | `issue_ranking.rs:226` generated_issues_always_sort_the_same_way; `issue_order.rs:55` the_list_sorts_by_group_exploited_epss_places_and_key; `issues.rs:131` the_findings_list_groups_places_and_counts; `enrichment_issues.rs:224` a_kev_listed_issue_below_critical_needs_attention; `scan/grype/tests.rs:120` an_unknown_severity_takes_the_first_rated_related_record | cluster, fast |  |
| 3: GET /findings/{id} gives severity, KEV and EPSS with source, version and retrieval time, the group and the position, in words; the UI shows them only in the technical details. | P2 | FULL | `issue_detail.rs:56` the_detail_explains_the_order; `ranking/mod.rs:174` each_input_and_the_place_read_as_words; `ranking/mod.rs:199` a_missing_input_says_whether_its_data_is_loaded; `lib/design/TechnicalDetails.test.ts:209` Story 5.1: the severity names its record, source and retrieval day; the order says why the finding is there; `routes/(app)/needs-attention.test.ts:308` the technical details say why the selected finding has its place, and nowhere else (Story 5.1); `routes/(app)/needs-attention.test.ts:242` a KEV-listed finding: the pill with a grey KEV tag, and the technical details with every source (Story 4.3) | cluster, fast |  |
| 4: A new KEV or EPSS snapshot, or a changed severity, changes the order at the next read, with no new scan job and no new evaluation time. | P1 | FULL | `issue_order.rs:176` a_new_snapshot_or_severity_changes_the_order_without_a_match; `enrichment_issues.rs:119` a_new_snapshot_rejoins_issues_by_any_alias_without_a_scan | cluster |  |
| 5: Licence findings sort in the Licences group (no severity, hidden at 0), findings without EPSS come last in their group, and findings with no severity are in Not rated yet. | P0 | FULL | `issue_ranking.rs:226` generated_issues_always_sort_the_same_way; `issue_order.rs:55` the_list_sorts_by_group_exploited_epss_places_and_key; `issue_detail.rs:56` the_detail_explains_the_order; `ranking/mod.rs:235` licences_follow_their_own_rule; `lib/issues/issues.test.ts:62` summary rows hide Licences, Negligible and Not rated yet at 0, never the others; `routes/(app)/findings/issues-list.test.ts:122` the groups are in order with their counts; at 0, Medium stays and Licences, Negligible and Not rated yet are hidden, as on Home | cluster, fast |  |

### Story 5.2: Issues list — severity groups, filters and the Home summary

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: N4 is recorded: the search matches name, version and any alias, and Story 6.3 builds the vulnerability-ID results in the palette. | P2 | DOCUMENT | `EXPERIENCE.md:76` Findings: Search (N4, decided 2026-12-24, Story 5.2); `epics.md:1751` Story 5.2, N4 decided 2026-12-24; `epics.md:2130` Story 6.3, the palette (added 2026-12-24, N4, Story 5.2 planning) | document |  |
| 2: N9 is recorded: status counts follow type and search, type counts follow the search, and group counts follow every filter. | P2 | DOCUMENT | `EXPERIENCE.md:77` Findings: Counts (N9, decided 2026-12-24, Story 5.2); `architecture.md:338` Issues filters and counts (ARCH38, N4 and N9, decided 2026-12-24, Story 5.2), lines 338-343 | document |  |
| 3: Q5 is recorded: the URL value is review=needs-attention, and Review all N clears the type filter and the search. | P2 | DOCUMENT | `EXPERIENCE.md:78` Findings: URL (Q5, decided 2026-12-24, Story 5.2) | document |  |
| 4: Findings shows its title, summary line, groups with counts, rows with chip or Mixed, 'N more' rows, a pager of 25, gap rows, the order in words, no EPSS, and the OSV-only source. | P1 | FULL | `routes/(app)/findings/issues-list.test.ts:107` the summary, the scope and the order in words, then the pager and the gap rows; `routes/(app)/findings/issues-list.test.ts:122` the groups are in order with their counts; at 0, Medium stays and Licences, Negligible and Not rated yet are hidden, as on Home; `routes/(app)/findings/issues-list.test.ts:132` a row: name and version, severity, Actively exploited, where, the key ID, the source when only OSV found it, and the chip; `routes/(app)/findings/issues-list.test.ts:144` a long group ends in "16 more High", one with no row here is "Show all 169 Low"; both open it alone; `routes/(app)/findings/issues-list.test.ts:387` places that differ: the Mixed chip, the finding-wide decision, and the first five places with their own for every role (Story 5.8); `issues.rs:131` the_findings_list_groups_places_and_counts | fast, cluster |  |
| 5: Type, status and search narrow the list on the server with the order kept; scope line, fleet-wide Needs attention count, Mixed in each status, counts of findings, '/' and both empty sentences. | P1 | FULL | `issue_filters.rs:76` the_filters_narrow_the_list_and_its_counts; `issue_filters.rs:171` each_review_status_filters_and_counts; `issue_filters.rs:250` a_mixed_issue_filters_and_counts_under_each_status; `routes/(app)/findings/issues-list.test.ts:209` the types and the statuses have their counts; Licences 0 and Needs attention stay; `routes/(app)/findings/issues-list.test.ts:273` ?%s says what was checked and gives a way out; `issues.spec.ts:276` / focuses the search, which asks the server and starts at page 1; the type and status narrow it; Clear search gives it back | cluster, fast, e2e |  |
| 6: Home uses the same groups, order and counts as Findings, and the Needs attention number is the same on Home, in the summary, in the filter option and on the badge. | P1 | FULL | `issues.spec.ts:157` Home, the summary line, the menu and the badge show one Needs attention number; Home’s links open the filters; `routes/(app)/findings/issues-list.test.ts:231` the summary and the Needs attention option read the entry of Home and the badge, not the list; `routes/(app)/needs-attention.test.ts:175` Open findings: summary rows in order, hidden at 0 where allowed, then the review line, See all and Review all N; `home.spec.ts:162` a Needs attention row selects its finding: the detail and the URL follow, and the badge counts them; `issues.rs:131` the_findings_list_groups_places_and_counts | e2e, fast, cluster |  |
| 7: J, K and a click select the next, previous or clicked finding, announce it and fill the detail with tabs and position; rows are links. That the list keeps its scroll place is not tested. | P1 | PARTIAL | `issues.spec.ts:179` J, K and a click select, announce and fill the detail; the keys cross the pages and stop at the ends; `issues.spec.ts:213` quick J presses each move one row, though the detail and the session answer late; `routes/(app)/findings/issues-list.test.ts:290` the tabs Review, open, and History, with the position and its keys at the end of the bar; `routes/(app)/findings/issues-list.test.ts:132` a row: name and version, severity, Actively exploited, where, the key ID, the source when only OSV found it, and the chip; `focus.spec.ts:218` Findings: the rows, the Type filter, the Review tab, the pager and the links | e2e, fast | G2 |
| 8: A finding row on Software opens that finding in Findings with the Actively exploited pill, the KEV tag and the technical details. | P2 | FULL | `issues.spec.ts:388` a Software finding row opens that finding with its pill, KEV tag and technical details; `routes/(app)/software/IssueRows.test.ts:32` each row is a link to its finding in Findings, over every status, and names the software (Story 5.8); `routes/(app)/findings/issues-list.test.ts:434` a finding that is not on the page shows by its ID: no row is current and there is no position | e2e, fast |  |

### Story 5.3: Record triage decisions as evidence

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: After a key ID change (GHSA to two CVE IDs), the decisions and history stay on the issue and it does not return to Not reviewed yet. | P0 | FULL | `decision_attachment.rs:55` a_decision_stays_on_its_issue_when_the_key_id_changes; `vex_export.rs:185` a_statement_has_the_decision_that_applies_now_under_the_key_id_of_now | cluster |  |
| 2: An analyst or admin POSTs a decision. It is stored with author, UTC time and UUIDv7, in one transaction with its ledger entry. A missing reason or a bad status gives 422. The UI shows the five plain labels and the API and VEX keep the technical terms. | P0 | FULL | `decisions.rs:14` a_decision_is_stored_with_its_ledger_entry; `decisions.rs:105` a_failed_write_leaves_no_ledger_entry; `decision_refusals.rs:30` a_bad_decision_stores_nothing; `decision_refusals.rs:363` only_an_analyst_or_admin_records_a_decision; `routes/(app)/reviewed-issues.test.ts:85` Findings and Software show the status of each decision on its row; `vex_export.rs:185` a_statement_has_the_decision_that_applies_now_under_the_key_id_of_now | cluster, fast |  |
| 3: A new decision supersedes the old one and both stay in history. There is no update or delete endpoint. An All places decision covers the same package version on all software, also software found later. The latest one gives the issue-wide status, or Not reviewed yet when there is none. | P0 | FULL | `decisions.rs:132` a_new_decision_supersedes_the_last; `decisions.rs:204` decisions_at_once_form_one_chain; `decision_refusals.rs:322` the_application_cannot_change_a_decision; `decision_attachment.rs:114` a_decision_covers_software_found_later; `issue_filters.rs:250` a_mixed_issue_filters_and_counts_under_each_status | cluster |  |
| 4: An auditor who tries to record a decision gets 403 and nothing is stored. | P0 | FULL | `decision_refusals.rs:363` only_an_analyst_or_admin_records_a_decision; `roles.rs:105` every_route_admits_its_role_and_above_and_refuses_every_other_caller | cluster |  |
| 5: Home, Findings and Software detail show the current status, Home and Findings count findings by it (not places), and the findings API returns the current decision on every finding. The posture API does not show or count the status. | P1 | PARTIAL | `issue_filters.rs:171` each_review_status_filters_and_counts; `issue_filters.rs:250` a_mixed_issue_filters_and_counts_under_each_status; `routes/(app)/reviewed-issues.test.ts:85` Findings and Software show the status of each decision on its row; `routes/(app)/reviewed-issues.test.ts:90` the selected finding shows its status on Findings and on Home; `routes/(app)/reviewed-issues.test.ts:100` Home and Findings give the same counts, of findings and not of places; `decisions.rs:14` a_decision_is_stored_with_its_ledger_entry | cluster, fast | G3 |
| 6: A finding that is resolved and later reappears still has its previous decisions, attached and visible. | P0 | FULL | `decision_attachment.rs:93` a_finding_that_comes_back_keeps_its_decisions | cluster |  |

### Story 5.4: Review panel in the Issues detail column

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Q5 is decided and recorded in EXPERIENCE.md: review=needs-attention, and Review all N clears the type filter and the search. The approval is the user's standing approval. | P2 | DOCUMENT | `EXPERIENCE.md:78` URL (Q5, decided 2026-12-24, Story 5.2); `lib/issues/filters.test.ts:54` each set of filters survives its own link, and the defaults need no query | document, fast |  |
| 2: The Review tab shows the title, severity, pill and KEV tag, the places with See the map, What to do, the review status, the panel and the technical details with the order explanation and check time. The decision history is on the History tab. | P1 | FULL | `routes/(app)/findings/issues-list.test.ts:338` the Review tab: the pill and the tag, the places with See the map, What to do, who decided and why, then the block with the check time (Story 5.4); `routes/(app)/findings/issues-list.test.ts:359` the panel stands between the facts and the details, the scope first (Story 5.8); Save and next waits for an answer (Story 5.4); `lib/design/TechnicalDetails.test.ts:36` every datum carries its source and retrieval day; the raw EPSS value names its CVE alias; `issues.spec.ts:388` a Software finding row opens that finding with its pill, KEV tag and technical details; `evidence.spec.ts:161` History shows the decisions of the finding, keeps the answers of Review and saves nothing; `issue_detail.rs:241` the_check_time_is_that_of_the_place_checked_longest_ago | fast, e2e, cluster |  |
| 3: The answers give the right status and chip, and a reason is required except for Fix planned. Save and next (also ⌘↵) records for All places, changes the chip in place and selects the next finding. Decide later records nothing, the hint shows, and a list has no inline status control. Story 5.8 replaced the no-scope and no-Mixed clause. | P1 | FULL | `review.spec.ts:65` Save and next from "Why?" records once, changes the chip in place and goes to the next finding, whose title has the focus; `review.spec.ts:137` after the last row the page is read again: the next finding not shown before, and at the end the panel stays; `lib/issues/review.test.ts:114` impact %s and plan %s give %s; a reason is needed: %s; `lib/issues/review.test.ts:119` a save sends the status, the reason as typed and the decision that the reader saw; the finding has its new status; `routes/(app)/findings/issues-list.test.ts:359` the panel stands between the facts and the details, the scope first (Story 5.8); Save and next waits for an answer (Story 5.4); `routes/(app)/surfaces.test.ts:368` an auditor gets the listed controls, an analyst and an admin also their own, none disabled | e2e, fast |  |
| 4: A failed save shows an inline role=alert line that names the problem, with Try again. The panel does not advance, the options and the reason stay, and there is no toast. | P0 | FULL | `review.spec.ts:239` a failed save names the problem, keeps every value and does not advance; Try again saves; `review.spec.ts:270` an outage while the first finding is answered keeps the page and the values, also when the session cannot be read; `lib/issues/review.test.ts:245` %s (nine failure cases, each with its words); `lib/theme/guards.test.ts:12` web/src has no banned pattern | e2e, fast |  |
| 5: The Review palette action and the Review buttons on Home and Software open the finding in Findings on its Review tab. Review all N opens the Needs attention filter and Save and next walks only those. The Exposure inspector button belongs to Story 6.3. | P1 | FULL | `review.spec.ts:391` Review on Home and in ⌘K opens the finding with the Needs attention filter; in Findings ⌘K focuses the first question; See the map asks Exposure; `review.spec.ts:222` Review all N walks what needs attention; the last one leaves the empty sentence above the reviewed rows; `routes/(app)/needs-attention.test.ts:389` Review opens the finding with the Needs attention filter, Review all 12 the filter alone; it is the one lime action (Story 5.4); `routes/(app)/software/software-detail.test.ts:415` the Findings cell has one Review, for its first finding that is not reviewed yet, else its first; none for an auditor (Story 5.4); `evidence.spec.ts:161` History shows the decisions of the finding, keeps the answers of Review and saves nothing | e2e, fast |  |
| 6: An auditor who opens a finding gets the summary, the technical details and the History tab, and no review panel. | P0 | FULL | `routes/(app)/findings/issues-list.test.ts:427` an auditor has no review panel (Story 5.4); `routes/(app)/findings/issues-list.test.ts:338` the Review tab: the pill and the tag, the places with See the map, What to do, who decided and why, then the block with the check time (Story 5.4); `routes/(app)/surfaces.test.ts:368` an auditor gets the listed controls, an analyst and an admin also their own, none disabled; `routes/(app)/needs-attention.test.ts:405` an auditor gets neither Review nor Review all (Story 5.4) | fast |  |

### Story 5.9: The interface says "Finding"

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Every visible word, accessible name and server sentence says Finding or Findings, lower case in sentences; GitHub issue, the verb 'issues their tokens' and OIDC issuer stay. | P1 | FULL | `lib/messages/catalogue.test.ts:143` no catalogue string holds a retired label or an American spelling; `lib/messages/copy-guard.test.ts:8` web/src has no hard-coded copy; `routes/(app)/surfaces.test.ts:356` the title equals the nav label, with one summary line and the tab title; `a11y.spec.ts:246` the polite live region announces each surface by title and summary; `ranking/mod.rs:174` ranking::tests::each_input_and_the_place_read_as_words; `decision_refusals.rs:130` decision_refusals::a_decision_on_a_changed_issue_stores_nothing | fast, e2e, cluster |  |
| 2: Home, Findings and Software keep the same rows, numbers, filters, order, groups and review flow. | P1 | FULL | `routes/(app)/needs-attention.test.ts:175` Open findings: summary rows in order, hidden at 0 where allowed, then the review line, See all and Review all N; `routes/(app)/findings/issues-list.test.ts:122` the groups are in order with their counts; at 0, Medium stays and Licences, Negligible and Not rated yet are hidden, as on Home; `routes/(app)/reviewed-issues.test.ts:100` Home and Findings give the same counts, of findings and not of places; `routes/(app)/software/software.test.ts:21` the summary, the standard rows with one right column, and no grade; `issues.spec.ts:157` Home, the summary line, the menu and the badge show one Needs attention number; Home’s links open the filters; `review.spec.ts:65` Save and next from "Why?" records once, changes the chip in place and goes to the next finding, whose title has the focus | fast, e2e |  |
| 3: An old /issues link goes to /findings with the same query, Back does not return to /issues, and the parameter names stay, also tab=issues in Software. | P2 | FULL | `issues.spec.ts:260` the old address /issues opens Findings with the same query and row, and Back skips it; `routes/layout.test.ts:54` the old address /issues%s goes to /findings with the same query; `software.spec.ts:205` Review decisions (VEX) gives the file of this software only; with none, neither the tab nor the palette has a download (Story 5.6); `lib/issues/filters.test.ts:54` each set of filters survives its own link, and the defaults need no query | e2e, fast |  |
| 4: g then f opens Findings, the nav letters and the keyboard map show f, and g then i does nothing. | P2 | FULL | `palette.spec.ts:304` g then f opens Findings with the letters shown after g; after 2 s nothing happens; `palette.spec.ts:329` g then i, the old letter of Findings, changes neither the page nor the focus; `lib/command/keymap.test.ts:161` g then i, the old letter of Findings, runs nothing and closes the window; `lib/command/keymap.test.ts:38` the map lists the seven g letters, the list keys and the actions, in three sections; `routes/(app)/settings/settings.test.ts:144` Personal lists the keyboard map under the shortcut switch; `lib/design/nav.test.ts:28` each nav item has its own g letter, as EXPERIENCE sets them | e2e, fast |  |
| 5: The app glossary, EXPERIENCE.md and the PRD all define Finding as one vulnerability or licence in one package version across its places, called a finding group in the API. | P2 | FULL | `lib/messages/catalogue.test.ts:210` the glossary says what a finding is, here and in the API; `EXPERIENCE.md:192` Glossary row 'Findings / finding'; `prd.md:176` Glossary entries 'Finding' and 'Finding group' (lines 176 and 177) | fast, document |  |
| 6: The copy test fails on Issue or Issues as a label and reads every catalogue file, including policy.ts and review.ts. | P2 | FULL | `lib/messages/catalogue.test.ts:152` the copy test fails %j; `lib/messages/catalogue.test.ts:130` the copy test reads every catalogue file; `lib/messages/catalogue.test.ts:143` no catalogue string holds a retired label or an American spelling; `lib/messages/catalogue.test.ts:178` the copy test passes %j | fast |  |
| 7: api/openapi.yaml, the generated code and the migrations did not change in this story. | P2 | FULL | `api/openapi.yaml` jj diff --from 582d644eedd2 --to 06c11e53a6b3 --stat api proto agent-proto control-plane/migrations control-plane/src/httpapi/server control-plane/src/auth/generated web/src/lib/api: 0 files changed; `check/api:23` check:api: generated code matches api/openapi.yaml | manual, fast |  |

### Story 5.10: Visible focus, active segments and links in text

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Rows, tabs, segments and nav items have a complete 2px ring inside at 3:1 or more in the right colour in both themes, and other controls keep it 2px outside. | P1 | FULL | `focus.spec.ts:185` Home: the rows, the Overview tab, the sidebar and the links; `focus.spec.ts:207` the icon rail: the active item and another; `focus.spec.ts:218` Findings: the rows, the Type filter, the Review tab, the pager and the links; `focus.spec.ts:271` Software: the rows, the detail tabs and the finding rows; `focus.spec.ts:310` Settings: the panel list and the theme segments; `lib/theme/contrast.test.ts:88` %s reaches 3:1 against its surfaces | e2e, fast |  |
| 2: An active segment or detail tab has a 1px inner forest-2 edge in Dark at 3:1 or more on canvas, and no edge in Light. | P2 | FULL | `focus.spec.ts:218` Findings: the rows, the Type filter, the Review tab, the pager and the links; `focus.spec.ts:271` Software: the rows, the detail tabs and the finding rows; `focus.spec.ts:256` Findings → History: the tabs and the link to Reports (Story 5.5); `focus.spec.ts:310` Settings: the panel list and the theme segments; `lib/theme/contrast.test.ts:88` %s reaches 3:1 against its surfaces | e2e, fast |  |
| 3: See all and See the map are always underlined; See them in Software, Show all groups and Sources are not underlined at rest, as before. | P2 | FULL | `focus.spec.ts:185` Home: the rows, the Overview tab, the sidebar and the links; `focus.spec.ts:218` Findings: the rows, the Type filter, the Review tab, the pager and the links; `focus.spec.ts:256` Findings → History: the tabs and the link to Reports (Story 5.5) | e2e |  |
| 4: The browser tests read ring colour, offset, the Dark edge and the underline in both themes, the contrast test has the two pairs, and the rest of the look did not change. | P2 | FULL | `focus.spec.ts:185` Home: the rows, the Overview tab, the sidebar and the links; `focus.spec.ts:218` Findings: the rows, the Type filter, the Review tab, the pager and the links; `lib/theme/contrast.test.ts:88` %s reaches 3:1 against its surfaces; `lib/theme/tokens.test.ts:16` has every non-print DESIGN.md colour role with its exact value, and nothing else; `lib/theme/tokens.test.ts:88` radii and layout tokens equal DESIGN.md, under the same names; `web/src` jj diff --from ed4c8e49339e --to 2921c9b5 --git web/src: the 10 components change only outline, inner edge and underline classes | e2e, fast, manual |  |

### Story 5.5: Audit trail in Reports and on every item

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: Reports opens Audit trail: fleet entries newest first with type, subject and ID, actor, time and versions; 25 per page, cursor, total; filters by type, subject and time; no other group; auditors see all. | P1 | FULL | `audit_trail.rs:61` pages_hold_every_entry_one_time_while_entries_arrive; `audit_trail.rs:122` the_filters_apply_together_and_an_odd_request_is_refused; `audit_trail_names.rs:28` an_entry_names_its_subject_its_actor_and_its_versions; `routes/(app)/reports/audit-trail/audit-trail.test.ts:38` a row says what happened and its subject, the technical ID, who, when, the versions and the type; `routes/(app)/surfaces.test.ts:368` an auditor gets the listed controls, an analyst and an admin also their own, none disabled; `evidence.spec.ts:112` the real ledger: the chain verifies, a filter narrows the list, and an entry opens with its content | cluster, fast, e2e |  |
| 2: A replaced entry and its replacement are both listed and link to each other, in Reports and in an item's trail; no control and no API method edits or deletes an entry. | P0 | FULL | `audit_trail.rs:218` one_entry_holds_its_content_as_text_and_links_to_what_replaced_it; `routes/(app)/reports/audit-trail/audit-trail.test.ts:106` an entry links to every entry that replaced it and to the one it replaced; `lib/trail/item-trail.test.ts:22` the decisions of a finding, newest first, both of a corrected pair; `check/api.test.mjs:111` the ledger entries, their verification and storage health are auditor reads, and the probes stay public; `evidence.spec.ts:202` a finding opens its entries in Reports, where an entry and its correction link to each other | cluster, fast, e2e |  |
| 3: Reports shows "Chain intact — N entries, verified … ago" or the first broken entry in words with a link; the latest signed checkpoint, its time and the uncovered entries; and a copyable offline command. | P0 | FULL | `routes/(app)/reports/audit-trail/verification.test.ts:57` an intact chain says how many entries and how old the verification is; `routes/(app)/reports/audit-trail/verification.test.ts:84` a broken chain names its first broken entry with a link, and has no action of its own; `routes/(app)/reports/audit-trail/verification.test.ts:110` the checkpoint has its time, what it covers and the offline command; before the first there is none; `ledger_checkpoints.rs:260` the_verification_names_the_latest_checkpoint_and_the_uncovered_entries; `evidence.spec.ts:112` the real ledger: the chain verifies, a filter narrows the list, and an entry opens with its content; `evidence.spec.ts:254` a broken chain names its first broken entry with a link; stacked, the list and the band both show | fast, cluster, e2e |  |
| 4: The Software Audit trail tab and the Findings History tab list the subject's entries newest first under "Entries are never edited or removed.", with a link to Reports filtered to that subject; audit reports come in 9.5. | P1 | FULL | `software.rs:120` the_detail_has_packages_built_trend_trail_and_provenance; `audit_trail.rs:278` the_history_of_a_finding_holds_the_decisions_of_an_earlier_id; `routes/(app)/software/software-detail.test.ts:255` Audit trail: "Entries are never edited or removed.", the link to Reports, then what happened, who and when; `lib/trail/item-trail.test.ts:22` the decisions of a finding, newest first, both of a corrected pair; `evidence.spec.ts:161` History shows the decisions of the finding, keeps the answers of Review and saves nothing; `evidence.spec.ts:202` a finding opens its entries in Reports, where an entry and its correction link to each other | cluster, fast, e2e |  |

### Story 5.6: Emit VEX from review decisions

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: N6 is decided in the plan and recorded in architecture.md: a statement names the key ID and every other alias of the finding over all its places; approved before the build. | P2 | DOCUMENT | `architecture.md:377` VEX export: IDs and aliases (N6); `vex_export.rs:92` the_fleet_and_one_piece_of_software_have_a_statement_for_each_finding_and_place; `vex_export.rs:185` a_statement_has_the_decision_that_applies_now_under_the_key_id_of_now | document, cluster |  |
| 2: OpenVEX 0.2.0 and CycloneDX 1.6 are both exported and the user picks the format for each export; CSAF is refused. | P1 | FULL | `vex_export.rs:92` the_fleet_and_one_piece_of_software_have_a_statement_for_each_finding_and_place; `lib/issues/vex.test.ts:39` the chosen format and the software are asked for, and the file is what the server wrote; `routes/(app)/findings/issues-list.test.ts:182` under the pager, the fleet’s count, both formats with OpenVEX first and Download, for every role and filter; `evidence.spec.ts:333` the file is the one that the server gives for the chosen format; the palette has both; `software.spec.ts:205` Review decisions (VEX) gives the file of this software only; with none, neither the tab nor the palette has a download (Story 5.6) | cluster, fast, e2e |  |
| 3: The mapping of the four statuses to each format, with accepted, fix_planned and a fix_planned decision with no reason (planned fix as its action), is recorded in architecture.md before the build. | P2 | DOCUMENT | `architecture.md:367` VEX export: Status mapping table and Planned fix; `triage/vex/tests.rs:152` each_status_maps_to_each_format_and_is_kept | document, fast |  |
| 4: Export for the fleet or one piece of software gives a schema-valid document in each format with mapped status, author and time; a Mixed finding states each product's own status; the UI says "Review decisions (VEX)". | P0 | PARTIAL | `vex_export.rs:92` the_fleet_and_one_piece_of_software_have_a_statement_for_each_finding_and_place; `vex_export.rs:238` each_place_states_its_own_status; `triage/vex/tests.rs:86` a_document_has_its_author_time_ids_and_products; `triage/vex/tests.rs:422` the_schemas_refuse_a_wrong_document; `routes/(app)/findings/issues-list.test.ts:182` under the pager, the fleet’s count, both formats with OpenVEX first and Download, for every role and filter; `routes/(app)/software/software-detail.test.ts:211` Findings: Review decisions (VEX) counts the decisions of this software, not of the fleet (Story 5.6) | cluster, fast | G1 |
| 5: accepted and fix_planned follow the approved mapping in both formats, and the locked status stays in each statement, so none is dropped. | P0 | FULL | `triage/vex/tests.rs:152` each_status_maps_to_each_format_and_is_kept; `vex_export.rs:185` a_statement_has_the_decision_that_applies_now_under_the_key_id_of_now; `vex_export.rs:275` odd_packages_and_feed_versions_give_valid_documents | fast, cluster |  |

### Story 5.7: Ingest vendor VEX

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: N6 is decided (a statement matches on any alias) and recorded in architecture.md before Build; the approval is Daniel's standing approval for the unattended loop. | P2 | DOCUMENT | `architecture.md:389` Vulnerability (N6); `architecture.md:382` Vendor VEX (FR15, ARCH29, ARCH38, N6; decided 2026-12-25); `vendor_vex_claims.rs:38` a_claim_shows_with_its_source_and_changes_nothing_else | document, cluster |  |
| 2: An analyst or admin imports OpenVEX or CycloneDX by API or UI; the original bytes, the vendor and one ledger entry are stored; an invalid document stores nothing and gets the reason. | P0 | FULL | `vendor_vex.rs:23` a_document_is_stored_as_it_was_sent_with_its_ledger_entry; `vendor_vex_refusals.rs:47` an_invalid_document_stores_nothing_and_says_why; `vendor_vex_refusals.rs:149` an_analyst_or_admin_imports_and_nobody_changes_a_document; `vendor_vex_claims.rs:152` a_cyclonedx_document_gives_its_claims; `routes/(app)/settings/sources/vendor-vex.test.ts:72` a refusal says why, and a lost answer sends the reader to the list; `evidence.spec.ts:449` a real import that matches nothing is stored, listed and in the audit trail, and changes no count | cluster, fast, e2e |  |
| 3: Products match by image digest, then purl with version, then purl without version, never by name, CPE or tag; each match gives its rule; a statement without a match is stored and shown as No fleet match. | P1 | FULL | `vendor_vex.rs:115` a_statement_matches_the_fleet_by_exact_identifiers_only; `triage/vendor/tests/matching.rs:75` a_product_covers_a_finding_by_the_first_rule_that_holds; `triage/vendor/tests/matching.rs:140` the_fleet_match_counts_each_software_under_its_most_specific_rule; `vendor_vex_claims.rs:93` each_rule_covers_its_places_and_a_component_only_its_product; `routes/(app)/settings/sources/vendor-vex.test.ts:183` a statement shows its vulnerability, status, products and what they match, or No fleet match; `evidence.spec.ts:449` a real import that matches nothing is stored, listed and in the audit trail, and changes no count | cluster, fast, e2e |  |
| 4: A not_affected claim shows as 'Not impacted — per <vendor> VEX, <date>', without a status chip; it changes no status, count, filter or Needs attention, and the VEX export never states it. | P0 | FULL | `vendor_vex_claims.rs:38` a_claim_shows_with_its_source_and_changes_nothing_else; `lib/issues/vendor-claims.test.ts:27` a claim names its vendor and date, its places, its reason, its document, its rule and the ID that the vendor uses; `routes/(app)/findings/issues-list.test.ts:376` what vendors say stands between the facts and the questions for every role, and only when a claim is current (Story 5.7); `review.spec.ts:419` what vendors say shows beside the questions; the status and the filter stay until a person decides (Story 5.7) | cluster, fast, e2e |  |
| 5: The Review tab shows the vendor, statement, justification, document and matching rule of each current claim; the layout was designed in EXPERIENCE.md in the plan. | P1 | FULL | `lib/issues/vendor-claims.test.ts:27` a claim names its vendor and date, its places, its reason, its document, its rule and the ID that the vendor uses; `lib/issues/vendor-claims.test.ts:67` the words of each status, rule and reason; `routes/(app)/findings/issues-list.test.ts:376` what vendors say stands between the facts and the questions for every role, and only when a claim is current (Story 5.7); `routes/(app)/reviewed-issues.test.ts:115` the claims of vendors show in the Review tab of Findings and not on Home (Story 5.7); `review.spec.ts:419` what vendors say shows beside the questions; the status and the filter stay until a person decides (Story 5.7); `EXPERIENCE.md:94` What vendors say (VEX) | fast, e2e, document |  |
| 6: A newer document changes or withdraws the claim; the finding gives only the current one; replaced documents and their ledger entries stay; no status changes. | P1 | FULL | `vendor_vex_claims.rs:236` a_later_document_changes_or_withdraws_a_claim_and_history_stays; `vendor_vex_claims.rs:152` a_cyclonedx_document_gives_its_claims; `triage/vendor/tests/matching.rs:181` the_latest_claim_of_each_vendor_is_current_before_the_more_specific_rule; `routes/(app)/settings/sources/vendor-vex.test.ts:97` any outcome reads the documents, the claims of each finding and the audit trail again, and not the lists; `routes/(app)/settings/sources/vendor-vex.test.ts:164` each document is a closed row with its vendor, format, dates, importer and whether it was replaced | cluster, fast |  |

### Story 5.8: Review scope — all places or only this software

| AC | Priority | Coverage | Main tests | Where | Gap |
| --- | --- | --- | --- | --- | --- |
| 1: All N places is the default and covers software found later; Only this software records scope `artifact` for one place, pre-filled from its link; the row and its ledger entry are stored as in Story 5.3. | P0 | FULL | `decision_scope.rs:74` a_decision_for_one_piece_of_software_is_stored_with_it; `decision_scope.rs:227` an_own_decision_stays_with_its_software; `decision_refusals.rs:176` software_without_the_finding_gets_no_decision; `lib/issues/review.test.ts:142` a save for one piece of software names it, and the finding keeps its finding-wide decision with the counts of the server (Story 5.8); `routes/(app)/software/software-detail.test.ts:415` the Findings cell has one Review, for its first finding that is not reviewed yet, else its first; none for an auditor (Story 5.4); `review-scope.spec.ts:36` Only this software from a link: the default stays All places, the software is chosen, and the chip reads Mixed | cluster, fast, e2e |  |
| 2: The software's own decision overrides the All places one there, survives a later All places decision, and the panel says how many places keep their own status. | P0 | FULL | `decision_scope.rs:134` an_own_decision_overrides_the_finding_wide_one_and_survives_a_later_one; `decision_refusals.rs:203` a_changed_decision_is_one_of_the_same_scope; `lib/issues/review-scope.test.ts:68` All places: of %i places with %i own decisions: "%s"; `lib/issues/review-scope.test.ts:79` All places is the default: no select, how many keep theirs, and the finding-wide decision; `review-scope.spec.ts:36` Only this software from a link: the default stays All places, the software is chosen, and the chip reads Mixed | cluster, fast, e2e |  |
| 3: The panel names the decision that applies, offers the scope with its select and the number of places changed, and keeps the scope after a failed save; the API, chip and VEX use each place's status; the finding waits while any place is Not reviewed yet. | P0 | FULL | `lib/issues/review-scope.test.ts:93` Only this software shows the places; its own decision says whether it differs; `review-scope.spec.ts:121` a failed save keeps the scope and the software; another decision on that software is told, and the next save supersedes it; `lib/design/status-chip.test.ts:15` %i of %i places differ: "%s", read out as "%s"; `vex_export.rs:238` each_place_states_its_own_status; `decision_scope.rs:208` a_finding_waits_until_each_place_has_a_status; `issue_filters.rs:250` a_mixed_issue_filters_and_counts_under_each_status | fast, e2e, cluster |  |

## Gaps

### Criteria below FULL

| Gap | AC | Priority | Coverage | What is not established | Portfolio |
| --- | --- | --- | --- | --- | --- |
| G1 | 5.6 AC 4 | **P0** | PARTIAL | "each product's statement carries its own effective status": two copies of one product give two statements with different statuses in OpenVEX. **Product defect**, and no test. | 163 (medium) |
| G2 | 5.2 AC 7 | P1 | PARTIAL | "the list keeps its place": no test can fail. The product is right on the dev deployment. | 164 (low) |
| G3 | 5.3 AC 5 | P1 | PARTIAL | "the posture API" has no review status. The findings API has it, and each screen reads it there. The words differ from the product. | 165 (low) |

**More about G1.** Nothing refuses a second connection to one registry. Package feeds collide more easily, because the
identifier of a feed package has no host: a public feed and its private mirror give one product. The software list in the
review panel gives both copies the same label. The order in which people decided, and not the per-software rule, then gives
the status that a consumer uses. With go-vex v0.2.9, the call that Grype uses returned the older statement; Grype itself was
not run. CycloneDX has no conflict in the file, because each copy has its own reference.

### Weak spots in criteria that are FULL

- **Browser tests use stubbed answers.** No CI test saves a decision in the browser and reads it from the real server. The
  two sides are tested apart (Stories 5.3, 5.4, 5.8).
- **Key change and return of a finding (5.3 AC 1, AC 6):** the tests change rows with SQL, not with a real feed update.
- **Licences (5.1, 5.2, 5.8):** only generated rows or a count of 0, until Epic 7 (item 105, Story 7.4).
- **5.5 AC 4:** the Audit trail tab of Software does not show the "Only this software" decisions about it. The words of
  the criterion are met; the goal of the story and `EXPERIENCE.md:438` are not (item 160).
- **5.9 AC 1:** no guard reads the server sentences. Two have no test of their words (`posture/caveats.rs:190`,
  `triage/vex/api.rs:46`). Both are right now.
- **5.9 AC 5:** no page shows the app glossary, because Help is deferred. The definition is right in the catalogue, in
  `EXPERIENCE.md` and in the PRD.
- **5.10 AC 1:** the ring of the active nav item follows the criterion but is hard to see (item 134).
- **5.7 AC 3:** the rule of each match is computed at each read. The ledger keeps only the counts of the import.
- The other weak spots and the 23 stale or incomplete rows of the `AC-to-test` tables are in the JSON file.

## Recommendations

1. Fix item 163, with the unit test and the rule in `architecture.md`.
2. Add the scroll check of item 164 to `web/e2e/issues.spec.ts` in the same change.
3. Fix the test race of item 166, also in that change.
4. Run this trace again on those criteria, then do the epic end steps again.

## For Daniel

### 1. `main` does not move

**The gate is FAIL, so this report has no commands for `main` and no tag** (`jj-vcs.md` "Epic end"). The reason is G1: the
VEX export can give two statuses for one product (Story 5.6 AC 4, item 163). Also, **`ci-gate` is red** on the epic end push,
because one test lost a race (item 166, "Epic End" below).

**Your decision (Portfolio request 23):** how to continue. Recommended: approve the fix of items 163, 164 and 166 as one small
change, push `develop`, then run `/bmad-testarch-trace` for Epic 5 again. The other choice is to accept the case as rare; then record that in Portfolio,
because the trace does not give waivers.

Know this before `main` moves later: `main` is at the Story 4.13 commit (`8ccd04ca0343`). The next move also carries
**Stories 4.14 and 4.15**, which no trace report covers. They are `done` with a green `ci-gate`.

### 2. Do these now

- **Item 109 (high): change the OIDC client secret of `tsidp-vcluster`.** It is in a local agent session file and went to
  the model provider. Only you can change it.
- **Request 19 is still open.** The loop reran the failed CI jobs of Story 5.7 on its recommended option, one time for each
  of two runs. Decide if the loop can always rerun one time when only VAL-7 times out (item 61, high). It made three
  CI runs red (one of Story 5.6, two of Story 5.7).

### 3. Unattended decisions that need your confirmation

The loop approved all ten plans; you did not read them. The full list has 89 decisions
(`epic-5-unattended-decisions.md`). These need you, the ones that are hard to change later first:

- **5.5: names in the ledger.** Entries for connections, clusters and bundle imports now record the user name. The ledger
  is append-only, so a name can never be removed. Check this against your privacy rules.
- **5.6: VEX status mapping (decision 97).** Only "Not impacted" is `not_affected`. Mitigated, Risk accepted and Fix
  planned are `affected` / `exploitable`, so a scanner still shows them. No coded justification is written.
- **5.6: the export is not stored, not signed and not in the ledger (decision 96).** Story 6.5 and Epic 9 own that.
- **5.6 and 5.7: N6, IDs and aliases (decisions 98 and 106).** The export names the key ID and all aliases. A vendor
  statement matches on any alias, and the latest claim of each vendor is the current one.
- **5.7: vendor documents (decisions 104 and 105).** A document without an author is refused. Armoury does not check its
  signature, and the screen says so. A claim about a component covers only that product.
- **5.8: "Only this software" is one digest or package version (decision 122).** A later version has the finding-wide
  status. An own decision never replaces the All places decision in the ledger.
- **5.8: status counts (decision 121).** In Software, the filters and counts use the status at that software.
- **5.1: the finding order.** No EPSS value comes last in its group; then the most places first; then a fixed key order.
- **5.2: N4, N9 and Q5.** The search matches any alias. Status counts follow the type and the search. Review all N clears
  both.
- **5.3: decision rules.** A reason has at most 4,000 characters. "The posture API" in AC 5 was read as the findings list:
  agree to correct the words in `epics.md` (item 165, recommended).
- **5.4: two people decide at once.** The second save stores nothing and says who changed the finding. "See the map" opens
  an empty Exposure page until Story 6.3.
- **5.5 to 5.8: layouts and words that nobody drew.** `EXPERIENCE.md` lines 86, 87, 94, 142 and 159 say "Daniel
  confirms": the VEX block, the review scope, the vendor claims, the audit trail with its broken-chain words, and the
  vendor statements in Settings → Sources (decisions 85 and 105).
- **5.9: the CI redeploy (decision 83).** `ci:e2e` replaces the control-plane Pod; the chart keeps its rolling update.
- **Risk `normal` for every story.** Stories 5.3, 5.5, 5.7 and 5.8 write to, or read, the ledger but do not change its rules.
  So no story had ATDD tests, a separate code review or a test review. The review layers of Story 5.4 and this trace also ran
  on the session model, because of the rate limit. If you want a second model on this epic, ask for `bmad-code-review`.

### 4. Open Portfolio items that need you

| Item | Severity | What you decide |
| --- | --- | --- |
| 163 | medium | G1: fix before `main` moves (recommended), or accept |
| 166 | medium | The test race that made the epic end run red: fix it in the same change |
| 109 | high | Change the leaked cluster sign-in secret |
| 61 | high | VAL-7 timeouts in CI (DW-124): a rerun rule, or a fix of the cause |
| 52 | high | Finding reads miss 500 ms at the scale anchor (DW-109). On dev the list takes about 1.2 s for 13,196 findings, and each saved decision reads it again |
| 53, 91 | high | From Epics 2 and 4: the initial evaluation bound (DW-111), and re-evaluation in one hour, which needs a run on 8 cores (DW-181) |
| 134 | medium | The focus ring of the active nav item: choose a visible one |
| 106 | medium | The lifecycle checks `/readyz`, which the web app always answers. Name `/api/v1/readyz` (DW-207). Each close stage lost time on this and on a stopped `mise run dev` |
| 130 | low | An upgrade needs room for two control-plane Pods: `Recreate`, or a note in the README |
| 160 | low | The Software audit trail does not show the "Only this software" decisions |
| 165 | low | The words of Story 5.3 AC 5 |
| 90, 137 | low | Agree to the `AGENTS.md` updates (layout and the wiring rule) |

With an owner story, so nothing for you now: 105 (7.4), 108 (9.7), 144 (9.5). Item 164 is for the next change to
`issues.spec.ts`.

### 5. Close the epic

All ten stories are `done` in Portfolio. Only you close the epic there. Epics 2, 3 and 4 are also not closed.

## Epic End

| Step | Result |
| --- | --- |
| Push of `develop` | `cdf56e835b24`, one time, after `mise run push` passed all fast checks. The push has documents only |
| CI run [51958965103](https://github.com/Infantry-Cloud/Armoury/actions/runs/51958965103), attempt 1 | **`ci-gate` red** |
| `fast`, `codeql`, `e2e` | success; `e2e`: 117, durability 1, air gap 3 |
| `cluster` | **failure**: 354 of 355 database tests; VAL-7 did not run |

**Reason for the red run.** `audit_trail_names.rs::an_entry_names_its_subject_its_actor_and_its_versions` writes a ledger
entry and expects it to be the newest one. A later entry arrived 16 ms after it. The likely cause is the server's first
signed checkpoint, as in Story 5.7; the log does not show the type of the entry, so this is not proven. It is a defect of
the test, not of the product, and it passed on the same code in run 51943315301 (item 166).

**State.** `epic_end` stays `pending`. No rerun and no second push was started, and no test was changed. The first local push
try stopped at a time limit that the agent had set; nothing was pushed then.
