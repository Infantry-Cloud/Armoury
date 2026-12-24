# Epic 5 Context: Prioritise and triage findings

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Give the analyst one place to work the fleet's issues, grouped by severity with Actively exploited first and the order stated in words. Each decision is recorded with its reason, author and time, shows everywhere the issue appears, and is append-only evidence: a correction supersedes, never overwrites. The fleet-wide audit trail becomes readable in Reports, and Armoury emits its decisions as VEX and shows vendors' VEX claims with attribution.

## Stories

- Story 5.1: Deterministic, explainable issue order
- Story 5.2: Issues list: severity groups, filters and the Home summary
- Story 5.3: Record triage decisions as evidence
- Story 5.4: Review panel in the Issues detail column
- Story 5.5: Audit trail in Reports and on every item
- Story 5.6: Emit VEX from review decisions
- Story 5.7: Ingest vendor VEX
- Story 5.8: Review scope: all places or only this software

## Requirements & Constraints

- **Deterministic order:** the same inputs always give the same order. Missing enrichment or severity has an explicit place. New enrichment changes the order without re-matching SBOMs.
- **EPSS is never a rating, tag or column.** The raw value and the order explanation appear only in the technical-details block.
- **Decisions:** `not_affected`, `mitigated` and `accepted` need a justification; for `fix_planned` it is optional. No update or delete endpoint exists.
- **Roles:** analysts and admins decide. For auditors the API returns 403 and the review controls are absent, not disabled; every read surface stays open to them.
- **One number everywhere:** Home, the Issues summary, the filter option and the sidebar badge show the same Needs-attention count. Counts count issues, not places.
- **Honest scope:** every zero names what was checked; coverage-gap rows stay in place.
- **Read speed:** the findings read misses its p95 bound of 500 ms on a fully evaluated scale-anchor fleet (5 to 7 s measured). This blocking finding is open, with no chosen fix (DW-109).
- **Decisions to record and get approved before implementation:**
  - 5.1, decided 2026-12-23 (`architecture.md`, "Issue order"): exploited, then EPSS, then issues without EPSS, then places, then the key byte by byte.
  - 5.2, decided 2026-12-24: the search matches any alias, Story 6.3 builds the ⌘K Issues results; status counts follow type and search, type counts the search, group counts every filter; `/issues?review=needs-attention`, and Review all N clears the other filters (also for 5.4). `J`/`K` cross pages; `group=` opens one group alone.
  - 5.6 (`architecture.md`): the status mapping to each VEX format, and which ID and aliases emitted VEX states.
  - 5.7 (`architecture.md`): whether vendor statements match on any alias.

## Technical Decisions

- **Issue = finding group:** a read model over findings, keyed by vulnerability ID and package purl@version, or by licence, finding kind and package purl@version. A finding stays one match on one artifact (a "place").
- **Groups:** `licence`, `critical`, `high`, `medium`, `low`, `negligible`, `unrated`. No severity means `unrated`, never `low`. OSV-only findings rank like any other.
- **Server-side only:** order, groups, counts, `needs_attention` and the pager total; the SPA never sums rows. Lists use cursor pagination. `needs_attention=true` keeps the Issues order.
- **Needs attention:** any place `untriaged` and (KEV-listed or critical), or any place of a `license_violation` `untriaged`; `license_warning` never. The count is always fleet-wide.
- **Status:** a locked enum in Rust, OpenAPI and TS (`not_affected`, `mitigated`, `accepted`, `fix_planned`, derived `untriaged`). UI labels map from it in one place; API, exports and VEX keep the terms.
- **Scope:** `all_places` (default, covers artifacts found later) or `artifact`. The issue-wide status is the latest `all_places` decision. A place's own `artifact` decision overrides it and survives later `all_places` decisions. Status filters, Needs attention and VEX use each place's effective status. `mixed` is derived, never stored.
- **Key ID changes:** a decision stores the vulnerability ID it was made on with the purl@version, and attaches to every group whose findings have that ID among their aliases. It also stays attached when a resolved finding reappears.
- **Evidence:** each decision goes to the ledger, with its full content, in the same transaction.
- **Decision store and API (5.3, `architecture.md` "Triage decisions"):** `triage.decisions` is insert-only, each row has the ID, time and order of its ledger entry; the status is computed at read time. `POST /api/v1/findings/{id}/decisions` (analyst; 422 `invalid_decision`); every issue carries `decision`, the detail also `decisions`.
- **Someone decided first (5.4):** the panel sends `supersedes` (the decision it saw, or `null`); 409 `decision_changed` stores nothing. `supersedes` in the stored row is for each issue.
- **VEX formats:** OpenVEX and CycloneDX VEX, chosen per export; CSAF is deferred. Output validates against the published schemas. A `fix_planned` decision without a justification takes its action statement from the planned fix. No status is silently dropped.
- **Vendor VEX is display-only:** it never sets a status, count, filter match, Needs attention or CI result, and is never emitted as Armoury's statement. Products match on exact identifiers only, in this order: image digest, purl with version, purl without version. The rule that matched is recorded; an unmatched statement is kept as "no fleet match".
- **Modules:** `ranking` owns the order; `triage` owns decisions and VEX.

## UX & Interaction Patterns

- **List:** Licences first, then Critical to Low, Negligible and Not rated yet; Licences, Negligible and Not rated yet hide at 0. The Review status filter defaults to Not reviewed yet; "Licences 0" stays visible in the type filter. 25 rows per page. The key ID is on a third line of a row. An OSV-only issue shows its source.
- **Detail column:** tabs Review, Exposure and History; the list stays visible. `J`/`K` move, `/` searches, `⌘↵` saves and moves on.
- **Review panel:** two questions, each option showing the status chip it produces. Save and next walks the current filter; Decide later records nothing. Status never changes inline.
- **Failed save:** an inline error with Try again, no advance, every entered value kept, no toast.
- **The walk (5.4, EXPERIENCE Issues):** a saved row stays with its new chip until the page is done; then the page is read again. A move during a save waits for it.
- **Mixed chip:** "Mixed · N of M"; when N equals M, "Mixed" with no count. A Mixed issue matches every status that any of its places has.
- **Entry points:** Review buttons elsewhere open the issue on its Review tab; Home's Review all N opens Issues on Needs attention.
- **Audit trail:** newest first, with filters by type, subject and time; superseded and superseding entries are both visible and linked. It shows chain verification and the latest signed checkpoint.
- **Not drawn, agree with UX first:** the Issues Exposure and History tabs, the Reports audit trail and its broken-chain state (before 5.5 Build), vendor claims (before 5.7 Build), the line naming the decision that applies now (5.8), and licence-review copy.

## Cross-Story Dependencies

- 5.1 sets the order that 5.2 lists. 5.3 provides the decision API for 5.4, 5.6 and 5.8; 5.4 provides the panel that 5.7 and 5.8 extend.
- Until 5.8, every decision covers all places, the panel has no scope control and no chip shows Mixed. 5.8 must carry per-place status into the findings API and VEX export.
- 5.7 accepts the formats that 5.6 settles.
- **Builds on:** Epic 2 (ledger, findings API, Home counts, Software detail) and Epic 4 (KEV, EPSS, CNA and OSV joins, the technical-details block, signed checkpoints). 5.2 links Software detail's issue rows to the Issues detail.
- **Owed tests:** decisions survive a key ID change, and the reviewed branch of the Needs-attention rule (both 5.3).
- **Later epics:** licence findings arrive in Epic 7 and use the same decision model. Reports gains Exports in Epic 6, and Audit reports and checkpoint anchoring in Epic 9.
