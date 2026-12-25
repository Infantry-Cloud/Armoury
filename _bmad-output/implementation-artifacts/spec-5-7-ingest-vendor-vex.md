---
title: 'Story 5.7: Ingest vendor VEX'
type: 'feature'
created: '2026-12-25'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** A vendor often knows that a vulnerability does not affect its product and says so in a VEX document. Armoury cannot read these documents, so an analyst reviews the finding without that knowledge.

**Approach:** An analyst or admin imports a VEX document (OpenVEX or CycloneDX) in Settings → Sources or through the API. Armoury stores it with its vendor and a ledger entry, matches its statements on exact identifiers, and shows the current claims in the Review tab beside the questions. A claim never sets a status. The rules, N6 included, are in `architecture.md` "Vendor VEX"; the screens are in `EXPERIENCE.md` "What vendors say (VEX)" and "Sources → Vendor statements (VEX)". Both were decided in this plan.

## Acceptance Criteria (from epics.md, Story 5.7)

1. **Given** the open question N6 (whether vendor VEX statements match a finding on any alias; sprint-change-proposal-2026-11-07-aliases.md) **When** this story is planned **Then** the decision is recorded in `architecture.md` (ARCH29) and approved by the user before implementation.
2. **Given** an admin or analyst **When** they upload a VEX document in an agreed format (Story 5.6) through the UI or the API (this also serves air-gapped instances) **Then** it is validated, stored with its source/author, and appended to the evidence ledger; invalid documents are rejected with the reason (FR15).
3. **Given** a vendor statement **When** Armoury matches its product to the fleet **Then** it uses exact identifiers only, in this order: image digest; purl with version; purl without version — no fuzzy name or CPE matching (architecture.md, Vendor VEX matching) **And** a statement with no fleet match is stored and shown as "no fleet match", never dropped, and each applied match records the rule that matched.
4. **Given** a vendor `not_affected` statement matching a fleet finding (product and vulnerability) **When** it is applied **Then** the review panel shows the vendor claim with its source ("Not impacted — per <vendor> VEX, <date>"), distinct from the team's own decisions; the claim is display-only — it never sets the finding's status, its counts, a Review status filter match or Needs attention, and the place stays Not reviewed yet until a person records a decision (ARCH38) **And** VEX export (Story 5.6) states only people's decisions; a vendor claim is never emitted as Armoury's statement.
5. **Given** the Findings Review tab **When** a finding has vendor VEX **Then** it shows the vendor, statement, justification, document and the matching rule (UX-DR16); the presentation is not drawn (EXPERIENCE Open item 17) and is designed before this story starts Build.
6. **Given** a later vendor document that withdraws or changes a claim **When** it is ingested **Then** the change supersedes the earlier claim, the review panel shows the current claim, and history is kept; no status changes, because a claim never set one.

## Boundaries & Constraints

**Always:** `architecture.md` "Vendor VEX" is the contract for the formats, the vendor, the match rules, the current claim and the errors. The original bytes are stored unchanged. One rule engine gives both the claims of a finding and the fleet match of a statement. The words on the screen say that the vendor speaks, and they never use a status chip.

**Never:** A claim never reaches the decisions, the counts, the filters, Needs attention, the ranking, `GET /api/v1/vex` or the list `GET /api/v1/findings`. No match on a name, a CPE, a tag or a version range. No partial import. No edit or delete of a document. No CSAF, no XML, no download from a vendor's address, no signature check, no vendor name typed by the user. No finding is hidden.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Image digest | `not_affected` for `pkg:oci/app@sha256:…` with a subcomponent | A claim on that package in that image only, rule `image_digest` | N/A |
| Package | purl with version / without; 3 places | A claim for all 3 places, rule `purl_with_version` / `purl_without_version` | N/A |
| Component of a product | CycloneDX package inside `metadata.component` | Only findings in that product; no match when the product is not in the fleet | N/A |
| Alias | The document names the GHSA ID, the finding is keyed by its CVE | The claim shows, with the ID that the vendor named | N/A |
| Not exact | CPE only, tag, range, `pkg:oci/app` without `repository_url`, another qualifier, BOM-Link | Stored, "No fleet match" | N/A |
| Found later | The software comes after the import | The stored statement matches | N/A |
| Changed claim | Version 2 says `affected`, or another document with a later time does | The new claim shows; the first document stays and reads as replaced (same ID) | N/A |
| Withdrawn | Version 2 leaves the statement out | No claim from that vendor | N/A |
| Two vendors | They disagree | Both claims show | N/A |
| Older or same | A lower version, the same version and time, or the same bytes | Nothing stored | 409 `vex_not_newer` |
| Invalid | Not JSON, another format or version, no author, no statement, `not_affected` without a reason, unknown status, NUL, too long an ID | Nothing stored | 422 `invalid_vex` with the reason |
| Too large, wrong type, auditor | above 10 MiB; `text/plain`; role | Nothing stored | 413; 415; 403 |

</frozen-after-approval>

## Code Map

Server (`control-plane/src/`):

- New `triage/vendor/`: `mod.rs` (`Document`, `Statement`, `Product`, `Status`, `Rule`; import and read coordinators), `openvex.rs` and `cyclonedx.rs` (typed `Deserialize` readers into `Document`; the reason names the place), `purl.rs` (parse, canonical form, comparison; Maven `type=jar` is the default and is dropped), `matching.rs` (the rules on a place and the current claim, pure functions), `store.rs`, `api.rs`, tests beside them. Files stay under 300 lines.
- `triage/api.rs` `take_over` is the pattern of a hand-written route after RBAC; the import needs the raw bytes (digest) and 10 MiB, above axum's 2 MiB default. `auth/middleware.rs` `refuse` drains an early refusal. `httpapi/mod.rs` `router`, `Api.triage`.
- `triage/mod.rs` `Triage { pool }` also gets `blob::Store` (`main.rs`, `httpapi/tests.rs`); `blob::Store::put_content` gives `sha256/<hex>`. The object goes first, then one transaction: `evidence::hold_chain`, the newer check, `evidence::append_superseding`, the rows.
- `triage/vex/product.rs` `Software::try_from(Artifact)` already gives the purl and digest of an artifact (OCI with `repository_url`, Docker Hub as `docker.io`, feed ecosystems). Match an artifact by that purl; share it, do not copy it. `inventory::{purl, encoded_path, pypi_name, DOCKER_HUB_HOSTS}`.
- `triage/store.rs` (`IN_SCOPE`, the aliases of an issue), `posture/issues/{mod,store}.rs` `read_one`: read the claims in the same snapshot; the list does not change.
- `evidence/trail/{names,store,mod}.rs`: subject prefix `vex_document`, kind `vendor_vex`, name = the vendor in the payload.
- `migrations/0036_vendor_vex.sql`: `triage.vex_documents` (`enable_history`; `id` is the ledger entry's), `vex_statements` (`ids text[]` with GIN), `vex_products`; both of the latter are rebuildable, so `COMMENT ... not evidence`. An expression index on `inventory.sbom_packages` for the purl without version, qualifiers and subpath (names in the index differ by ecosystem, so `name` cannot find them). Grants in `postgres/migrate.rs`: `SELECT, INSERT`.
- `api/openapi.yaml`: tag `vex`, `importVexDocument`, `listVexDocuments`, `listVexStatements`; `FindingDetail.vendor_claims`; `AuditSubjectKind`; then `mise run gen:api`. List cursors: `httpapi/cursor.rs`.
- Syft writes purls with `%40`, `%2B` and `%3A`; checked on the dev data (2,578 purls: only `:`, `@` and `#` stand unencoded as separators).

Tests: `tests/blackbox/{decisions,findings,posture}.rs` helpers (`one_issue`, `aliased`, `checked`, `place`); `S3Stub` keeps the objects; `tests/audit_trail_names.rs`; `tests/fixtures/vex/` schemas and `triage/vex/schema.rs`, to prove that accepted fixtures are valid documents; declare new files in `tests/database.rs`.

Web (`web/src/`):

- `lib/issues/IssueOverview.svelte`: the block goes before `children` when `tab === 'review'`, from `finding.data.vendor_claims`. New `lib/issues/VendorClaims.svelte`; words in `lib/messages/review.ts`.
- `routes/(app)/settings/sources/`: `sources.ts` `importBundle` is the pattern of an upload; `+page.svelte` gets the section; new `vendor-vex.ts`, `VendorVex.svelte`, `VendorStatements.svelte`; `lib/messages/sources.ts`; `lib/design/{Pager,InlineError,Loaded}.svelte`. `permits(role, 'analyst')`.
- `lib/messages/trail.ts` `ENTRY_WORDS`, `KIND_WORDS`. After an import, invalidate the documents, `['findings','detail']` and `['evidence','entries']`.
- `web/e2e/review-server.ts` (the stubbed finding detail), `review.spec.ts`, `evidence.spec.ts` (signed in on real data; add no sign-in), `focus.spec.ts` for a new kind of row.

## Tasks & Acceptance

**Execution:**

- [x] T1 `architecture.md` "Vendor VEX", `EXPERIENCE.md` Findings, Settings and Open item 17 -- N6, the rules and the screens (done in the plan).
- [ ] T2 `api/openapi.yaml`, `mise run gen:api` -- the three operations and the claims.
- [ ] T3 `control-plane/migrations/0036_vendor_vex.sql`, `postgres/migrate.rs` -- tables, index, grants.
- [ ] T4 `control-plane/src/triage/vendor/` -- readers, purl, matching, store, API, with unit tests for every "Not exact" and "Invalid" row and each status and justification.
- [ ] T5 `posture/issues/`, `evidence/trail/`, `main.rs` -- claims in the detail, the subject kind, wiring.
- [ ] T6 `control-plane/tests/vendor_vex.rs`, `vendor_vex_refusals.rs` -- the matrix on the served binary, the ledger entry, and that no status, count, filter, Needs attention or export changes.
- [ ] T7 `web/src/` -- the block, the Sources section, words, unit tests.
- [ ] T8 `web/e2e/` -- the block and the import with stubs, and one import on real data that matches nothing.
- [ ] T9 `AGENTS.md` layout.

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `architecture.md` "Vendor VEX", "Vulnerability (N6)"; `vendor_vex.rs` (alias) | plan, DB | |
| 2 | `triage/vendor/tests` (both readers, each refusal); `vendor_vex.rs` (stored bytes, vendor, ledger entry); `vendor_vex_refusals.rs`; `roles.rs`; `vendor-vex.test.ts` | unit, DB, web | |
| 3 | `triage/vendor/tests` (rule order, exactness); `vendor_vex.rs` (each rule recorded, no fleet match, software found later) | unit, DB | |
| 4 | `vendor_vex.rs` (status, counts, filters, Needs attention and `GET /api/v1/vex` before and after); `vendor-claims.test.ts` (words, no chip) | DB, web | |
| 5 | `vendor-claims.test.ts` (vendor, statement, justification, document, rule); `review.spec.ts` | web, e2e | |
| 6 | `vendor_vex.rs` (changed, withdrawn, later document, older refused, history) | DB | |

**Open Portfolio items:** the story owns none. Items on touched files that stay where they are: 52 (finding reads, Daniel), 90 and 137 (`AGENTS.md`, Daniel), 105, 127 and 143 (Story 5.8), 144 (Story 9.5).

## Implementation Notes

## Spec Change Log

- 2026-12-25 -- Unattended: N6 is decided in the plan: a vendor statement matches on any alias, as a review decision does.
- 2026-12-25 -- Unattended: the current claim is the latest one of each vendor for each place, before the more specific rule, so an older exact "not affected" never hides a later withdrawal.
- 2026-12-25 -- Unattended: a claim about a component of a product never covers that component in other software; a BOM-Link is not resolved. This can leave out a true claim, and it never shows a false one.
- 2026-12-25 -- Unattended: a document that names no author is refused; Armoury does not ask for a vendor name and does not check a signature.
- 2026-12-25 -- Unattended: the match is computed at each read and not stored, so software found later matches. The ledger entry keeps the rule counts of the import.
- 2026-12-25 -- Unattended: the layout of Open item 17 is decided in `EXPERIENCE.md`; the import is in Settings → Sources.
- 2026-12-25 -- Unattended: risk `normal`. The story adds one write for an analyst with the existing role check and the existing ledger append; it changes no key, signature, role rule or status.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer changes in the planning files are those of Stories 5.5, 5.6 and this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 16, answered by the loop. The spec is about 3,700 tokens, inside the target.

## Review Triage Log

## Design Notes

Which part of a document gives the product and the package:

```text
OpenVEX    products[pkg:oci/app@sha256:9f…] + subcomponents[pkg:npm/lib@1.0.0]  -> lib in app@9f… only
OpenVEX    products[pkg:npm/lib@1.0.0]                                          -> lib 1.0.0 everywhere
CycloneDX  metadata.component = app (sha256:9f…), affects lib                   -> lib in app@9f… only
CycloneDX  no metadata.component, affects lib (pkg:npm/lib@1.0.0)               -> lib 1.0.0 everywhere
```

- `ponytail:` the fleet match of one document reads every SBOM package with the same purl base in one query. Its size grows with the document (10 MiB at most) and the fleet; the upgrade is a match table that the SBOM job keeps.

## Verification

**Commands:**

- `mise run gen:api`, `mise run check:rust`, `mise run check:web`, `mise run check:lob` -- expected: pass.
- `mise run check:test-db` with `vendor_vex`, the decision, finding, trail, role, grant and migration tests -- expected: pass.
- `mise run dev:migrate`, `mise run check`, then `mise run e2e` -- expected: pass.

**Manual checks:**

- On `localhost:8080`, Light and Dark, 1440px and 900px: import a document about real software of the dev fleet, its rows in Sources, the claim in the Review tab, a refusal, and a second version that changes the claim.

**Who runs what:** the implementer does T2 to T9 and proves them with the first two command lines. `mise run dev` runs for the Build session: use it to look, never stop it or start a second one. The Build session owns `dev:migrate`, the full `e2e` run, `mise run check` and the manual checks. Use jj read-only, never git.
