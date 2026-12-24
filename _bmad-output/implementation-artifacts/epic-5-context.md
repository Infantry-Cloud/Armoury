# Epic 5 Context: Prioritise and triage findings

<!-- Compiled from planning artifacts. Edit freely. Regenerate with compile-epic-context if planning docs change. -->

## Goal

Give the analyst one place to work the fleet's findings, grouped by severity with Actively exploited first and the order stated in words. Each decision is recorded with its reason, author and time, shows everywhere the finding appears, and is append-only evidence: a correction supersedes, never overwrites. The fleet-wide audit trail becomes readable in Reports, and Armoury emits its decisions as VEX and shows vendors' VEX claims with attribution.

## Stories

In build order (5.9 and 5.10 were added on 2026-12-24 and come before 5.5):

- Story 5.1: Deterministic, explainable issue order
- Story 5.2: Issues list: severity groups, filters and the Home summary
- Story 5.3: Record triage decisions as evidence
- Story 5.4: Review panel in the Issues detail column
- Story 5.9: The interface says "Finding"
- Story 5.10: Visible focus, active segments and links in text
- Story 5.5: Audit trail in Reports and on every item
- Story 5.6: Emit VEX from review decisions
- Story 5.7: Ingest vendor VEX
- Story 5.8: Review scope: all places or only this software

## Requirements & Constraints

- **The word is "Finding":** no UI text, accessible name or server sentence for the screen says "Issue" for this thing. Lower case in sentences ("3 findings"). "GitHub issue", the verb "issues" and "issuer" stay.
- **Deterministic order:** the same inputs always give the same order. Missing enrichment or severity has an explicit place. New enrichment changes the order without re-matching SBOMs.
- **EPSS is never a rating, tag or column.** The raw value and the order explanation appear only in the technical-details block.
- **Decisions:** `not_affected`, `mitigated` and `accepted` need a justification; for `fix_planned` it is optional. No update or delete endpoint exists.
- **Roles:** analysts and admins decide. For auditors the API returns 403 and the review controls are absent, not disabled; every read surface stays open to them.
- **One number everywhere:** Home, the Findings summary, the filter option and the sidebar badge show the same fleet-wide Needs-attention count. UI counts are finding groups; a count for each place says "places", never "findings".
- **Honest scope:** every zero names what was checked; coverage-gap rows stay in place.
- **Accessibility (WCAG 2.2 AA):** focus rings and active edges have 3:1 or more in both themes.
- **Read speed:** the findings read misses its p95 bound of 500 ms on a fully evaluated scale-anchor fleet (5 to 7 s measured). This finding is open, with no chosen fix (DW-109).
- **Decisions still to record in `architecture.md` and get approved before implementation:**
  - 5.6: the status mapping to each VEX format, and which ID and aliases emitted VEX states.
  - 5.7: whether vendor statements match on any alias.

## Technical Decisions

- **UI finding = finding group in the API:** a read model over findings, keyed by vulnerability ID and package purl@version, or by licence, finding kind and package purl@version. In the API, metrics and exports a finding stays one match on one artifact (a "place").
- **Code names keep "issue":** do not rename components, message keys, modules or API fields. Story 5.9 changes no contract, generated code or migration.
- **Order:** Actively exploited, then raw EPSS, then findings without EPSS, then most places, then the stable key byte by byte. Computed at read time; no rank is stored.
- **Groups:** `licence`, `critical`, `high`, `medium`, `low`, `negligible`, `unrated`. No severity means `unrated`, never `low`. OSV-only findings rank like any other.
- **Server-side only:** order, groups, counts, `needs_attention` and the pager total; the SPA never sums rows. Lists use cursor pagination.
- **Filters and counts:** search matches package name, version and any alias. Status counts follow type and search, type counts follow search, group counts follow every filter.
- **Needs attention:** any place `untriaged` and (KEV-listed or critical), or any place of a `license_violation` `untriaged`; `license_warning` never.
- **Status:** a locked enum in Rust, OpenAPI and TS (`not_affected`, `mitigated`, `accepted`, `fix_planned`, derived `untriaged`). UI labels map from it in one place; API, exports and VEX keep the terms.
- **Decision store and API:** `triage.decisions` is insert-only. Each row commits with its full-content ledger entry and shares its ID, time and order. Status is computed at read time. `POST /api/v1/findings/{id}/decisions` gives 422 `invalid_decision` for a bad body. List rows carry `decision`; the detail also has `decisions`.
- **Someone decided first:** the panel sends `supersedes` (the decision it saw, or `null`); 409 `decision_changed` stores nothing.
- **Attachment:** a decision applies to every group of the same package version that has its vulnerability ID among the aliases, so it survives key ID changes, rescans and reappearance. A reviewed finding stays an open finding in trends and totals.
- **Scope:** `all_places` (default, covers artifacts found later) or `artifact` (5.8). The finding-wide status is the latest `all_places` decision. A place's own `artifact` decision overrides it and survives later `all_places` decisions. Filters, Needs attention and VEX use each place's effective status. `mixed` is derived, never stored.
- **VEX formats:** OpenVEX and CycloneDX VEX, chosen per export; CSAF is deferred. Output validates against the published schemas, with one statement per product. A `fix_planned` decision without a justification takes its action statement from the planned fix. No status is silently dropped.
- **Vendor VEX is display-only:** it never sets a status, count, filter match, Needs attention or CI result, and is never emitted as Armoury's statement. Products match on exact identifiers only, in this order: image digest, purl with version, purl without version. The rule that matched is recorded; an unmatched statement is kept as "no fleet match".
- **Modules:** `ranking` owns the order; `triage` owns decisions and VEX.

## UX & Interaction Patterns

- **Address and keys:** `/findings`; `/issues` redirects with its query, and Back does not return to it. Parameter names stay (`review`, `type`, `q`, `group`, `issue`; `tab=issues` in Software). `g f` opens Findings; `g i` does nothing.
- **List:** Licences first, then Critical to Low, Negligible and Not rated yet; Licences, Negligible and Not rated yet hide at 0. The Review status filter defaults to Not reviewed yet; "Licences 0" stays visible in the type filter. 25 rows per page. The key ID is on a third line. An OSV-only finding shows its source.
- **Detail column:** tabs Review, Exposure and History; a tab shows only when it has content (History with 5.5, Exposure with 6.3). `J`/`K` move across pages, `/` searches, `⌘↵` saves and moves on.
- **Review panel:** two questions, each option showing the status chip it produces. Save and next walks the current filter; Decide later records nothing. Status never changes inline. On a failed save: inline error with Try again, no advance, every value kept, no toast.
- **The walk:** a saved row stays with its new chip until the page is done; then the page is read again. A move during a save waits for it.
- **Entry points:** Review buttons elsewhere open the finding on its Review tab; Home's Review all N opens `/findings?review=needs-attention` with no other filter.
- **Focus (5.10):** rows, tabs, segments and nav items have the 2px ring inside (offset -2px): lime on forest and ink, ink on the lime nav item, the focus colour elsewhere. Other controls keep it 2px outside. In Dark, the active segment and tab have a 1px `forest-2` inner edge.
- **Links (5.10):** a link that shares a sentence or line with text is always underlined; a link that stands alone only on hover. New rows, tabs and links in 5.5 to 5.8 follow both rules.
- **Mixed chip (5.8):** "Mixed · N of M"; when N equals M, "Mixed" with no count. A Mixed finding matches every status that any of its places has.
- **Audit trail:** newest first, with filters by type, subject and time; superseded and superseding entries are both visible and linked. It shows chain verification and the latest signed checkpoint with an offline verification command. Item tabs link to it filtered to their subject.
- **Not drawn, agree with UX first:** the History tab, the Reports audit trail and its broken-chain state (before 5.5 Build), vendor claims (before 5.7 Build), and the line naming the decision that applies now (5.8).

## Cross-Story Dependencies

- 5.1 sets the order that 5.2 lists. 5.3 provides the decision API for 5.4, 5.6 and 5.8; 5.4 provides the panel that 5.7 and 5.8 extend.
- 5.9 starts from the unreviewed draft in jj change `mxwymtvv`: keep it, close the gaps listed in `sprint-change-proposal-2026-12-24.md`, and review from its parent `okzryvvv`. 5.10 follows it, and both land before 5.5 so that later screens use the word and the focus rules.
- Until 5.8, every decision covers all places, the panel has no scope control and no chip shows Mixed. 5.8 must carry per-place status into the findings API and VEX export.
- 5.7 accepts the formats that 5.6 settles.
- **Builds on:** Epic 2 (ledger, findings API, Home counts, Software detail) and Epic 4 (KEV, EPSS, CNA and OSV joins, the technical-details block, signed checkpoints).
- **Later epics:** Epic 6 adds Exports to Reports, the Exposure tab and vulnerability-ID results in ⌘K. Epic 7's licence findings use the same decision model. Epic 9 adds Audit reports and checkpoint anchoring.
