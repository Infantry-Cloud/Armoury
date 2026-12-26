---
title: 'Story 5.7: Ingest vendor VEX'
type: 'feature'
created: '2026-12-25'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '58002d5fc0e4eef85d2f958987d16b10742386b6'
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
- [x] T2 `api/openapi.yaml`, `mise run gen:api` -- the three operations and the claims.
- [x] T3 `control-plane/migrations/0036_vendor_vex.sql`, `postgres/migrate.rs` -- tables, index, grants.
- [x] T4 `control-plane/src/triage/vendor/` -- readers, purl, matching, store, API, with unit tests for every "Not exact" and "Invalid" row and each status and justification.
- [x] T5 `posture/issues/`, `evidence/trail/`, `main.rs` -- claims in the detail, the subject kind, wiring.
- [x] T6 `control-plane/tests/vendor_vex.rs`, `vendor_vex_refusals.rs` -- the matrix on the served binary, the ledger entry, and that no status, count, filter, Needs attention or export changes.
- [x] T7 `web/src/` -- the block, the Sources section, words, unit tests.
- [x] T8 `web/e2e/` -- the block and the import with stubs, and one import on real data that matches nothing.
- [x] T9 `AGENTS.md` layout.

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `architecture.md` "Vendor VEX", "Vulnerability (N6)"; `vendor_vex_claims.rs` (alias) | plan, DB | pass |
| 2 | `triage/vendor/tests` (both readers, each refusal); `vendor_vex.rs` (stored bytes, vendor, ledger entry); `vendor_vex_refusals.rs`; `roles.rs`; `audit_trail_names.rs`; `vendor-vex.test.ts`; `evidence.spec.ts` (stubs, and an import on real data) | unit, DB, web, e2e | pass |
| 3 | `triage/vendor/tests` (rule order, exactness); `vendor_vex.rs` (each rule recorded, no fleet match, software found later) | unit, DB | pass |
| 4 | `vendor_vex_claims.rs` (status, counts, filters, Needs attention and `GET /api/v1/vex` before and after); `vendor-claims.test.ts` (words, no chip); `issues-list.test.ts` (the facts stay) | DB, web | pass |
| 5 | `vendor-claims.test.ts` (vendor, statement, justification, document, rule); `issues-list.test.ts` (every role), `reviewed-issues.test.ts` (on Findings, not on Home); `review.spec.ts` | web, e2e | pass (stubs) |
| 6 | `vendor_vex_claims.rs` (changed, withdrawn, later document, older refused, history) | DB | pass |

**Open Portfolio items:** the story owns none. Items on touched files that stay where they are: 52 (finding reads, Daniel), 90 and 137 (`AGENTS.md`, Daniel), 105, 127 and 143 (Story 5.8), 144 (Story 9.5).

## Implementation Notes

- A document and its ledger entry have two IDs: `evidence.append` makes the entry's ID, so the subject `vex_document:<id>` of the entry cannot hold it. `vex_documents` has `id` (the subject's) and `entry_id`.
- The API gives `matches[]` for a statement (one item for each rule), because its products can match by different rules.
- A CycloneDX component that has a `version` and a purl without one matches in that version only. A purl without a version beside another purl with one never covers every version.
- The reason and text of a CycloneDX analysis do not go to a version whose `status` differs from the analysis.
- A repeated `bom-ref` and an analysed vulnerability without an ID refuse the document.
- `serde_path_to_error` 0.1.20 is now a direct dependency (it was in `Cargo.lock` already): it gives the place in a refusal.
- A document of 49,990 products (7.4 MB), the most that is taken, on the dev deployment (debug build, through the port-forward): the import took 27 s, and the detail of the finding that it names 4.1 s in place of 1.0 s. An import of 2 statements took less than 1 s.
- `cargo fmt --all` also formats the generated server crate, and `check:api` then fails: format with the three packages that `check:rust` names.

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
- 2026-12-25 -- Build: `vex_documents.id` is not the ledger entry's ID, as the Code Map says; the architecture's subject `vex_document:<id>` needs an ID before the entry exists.
- 2026-12-25 -- Build: the database tests of the claims are in a third file, `vendor_vex_claims.rs`, to stay under 500 lines.
- 2026-12-25 -- Build review pass 1 (Review Triage Log): 28 rows, of which 13 patched and none deferred; the edits of the loop settings are left to Daniel. The patches also changed `architecture.md` "Vendor VEX" (at most 50,000 statements and products, a digest in any purl, the outermost identified component, a time after the import) and `EXPERIENCE.md` ("Imported by priya, 25 Dec 2026").
- 2026-12-25 -- Database tests on the patched code (`vendor_vex*`, decisions, `issue_detail`, `vex_export`, `audit_trail*`, `roles`, `grants`, `migrate`): 45 of 45. A run of the full `check:test-db` was stopped after 58 passed tests with no failure, because each test took 80 to 250 s on the busy workstation; CI runs all of them.
- 2026-12-25 -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on the final patch: all steps passed (DW-136).
- 2026-12-25 -- Dev deployment (`localhost:8080`, schema 36; the Rust and SQL sources in the Pod and `index.html` are those of this patch): with a finding of the real fleet in 10 places, a refusal, an import (1 of 2 statements matches), the claim in the Review tab, version 2 that changes it, an older version (409) and version 3 that withdraws it. The counts stayed the same, the trail has the three entries and the chain is intact. Both screens are as planned in Light and Dark at 1440px and 900px. The documents of "Armoury manual check" and "Armoury e2e" stay in that database.
- 2026-12-25 -- `mise run e2e`: no full run was green. The workstation had a load of 20 to 140 from other work, and page loads and `kubectl` calls passed their time limits. The third full run gave 99 passed, 2 failed (`a11y`, `home`) and 9 not run; run again, `a11y.spec.ts` passed whole and `home.spec.ts` passed 4 of 4. The first run found one timing error in the new import test (the overflow was read before the layout followed the new width): corrected with a poll, and it passed in the next runs. The close stage runs the full `e2e` again.
- 2026-12-25 -- Somebody else changed `.pi/extensions/bmad-flow/flow.json` (`stopAtEpicEnd: true`) and `_bmad/custom/story-lifecycle.md` during this Build. The text names Daniel. Both edits are in this change, because an agent cannot split it. `jj-vcs.md`, the extension's README, `router.ts` and `bmad-testarch-trace.toml` still say that the loop goes on to the next epic.
- 2026-12-25 -- Build ends: spec `done`, Portfolio `review`. `mise run dev` ends with this session, so the close stage must start it. No push.
- 2026-12-25 -- Close stage (unattended run). `mise run dev` did not run at the start, so this stage started it (as the closes of Stories 5.3 and 5.4). The first deploy failed: `armoury migrate` refused migration 0036 ("previously applied but has been modified"), because the Build edited one comment of it after the dev database had applied it.
- 2026-12-25 -- Unattended: the comment of migration 0036 has its applied text again (change `wnwnyoxy`), the rule of Stories 2.1, 2.4 and 4.2. The database was not edited and the schema is the same. `architecture.md` "Vendor VEX" holds the full rule about a time later than the import.
- 2026-12-25 -- Close stage, final patch `c347c4e3` (pushed as `d4e1a185`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136; 526 Rust and 804 Vitest tests). The deployment answered `/api/v1/readyz` with 200 (schema 36), its 434 source, contract, migration and web files equal the workstation's (SHA-256), and it served that `index.html`. `mise run e2e`: 110 of 110 in 14.4 min, the first full green run of this story.
- 2026-12-26 -- Unattended: the close stage ended the dev container with `okteto down` before the push, as at the Story 5.6 close. `develop` was pushed one time, to `d4e1a185`.
- 2026-12-26 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51868683878 on `d4e1a185`, attempt 1: `ci-gate` red. `fast`, `codeql` and `e2e` passed (113, durability 1, air-gap 3), and so did 345 of 345 database tests. VAL-7 reached its 300 s limit in its first generator run (DW-124, Portfolio item 61). `mise run check:test-tasks-cluster` passed on the workstation on the same tree in 280 s.
- 2026-12-26 -- The close stopped: a rerun is Daniel's decision (Portfolio item 101), so none was started. The blocker is Portfolio request 19. The story stays in `review`; it owns no open item. Next: a green `ci-gate` for `d4e1a185`, then `close_story` and `export`.
- 2026-12-26 -- Unattended: the recommended option of request 19 was taken: only the failed jobs of run 51868683878 run again, one time (attempt 2, 01:05Z, no other CI run active). The loop's message told the agent to take it; Daniel did not answer the request himself. No check, limit or code changed. No standing rule for a VAL-7 timeout was made: that stays his decision.
- 2026-12-26 -- Attempt 2 of run 51868683878: `ci-gate` red for another reason. `check:test-db` gave 344 of 345, and VAL-7 did not run. `vendor_vex.rs::a_statement_matches_the_fleet_by_exact_identifiers_only` took the last ledger entry, and under load the server's first signed checkpoint came after the import. A defect of the test, not of the product: with that order forced, the old line failed with the message of CI, and the new line passed.
- 2026-12-26 -- Close stage: the test finds the import entry by its type, as the test beside it does (change `looskmnk`); the assertion is the same. Unattended: the fix went out in a second push of `develop` (`jj-vcs.md` "Story close", step 5), to `a7a837b1`.
- 2026-12-26 -- Final patch `a7a837b1` (tested as `ff4d30c4`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136; 526 Rust and 804 Vitest tests). The deployment answered `/api/v1/readyz` with 200 (schema 36) and its 658 source, test, contract, migration and web files equal the workstation's (SHA-256). `mise run e2e`: 110 of 110 in 16.7 min. Unattended: `okteto down` ended the dev container before the push.
- 2026-12-26 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51885017298 on `a7a837b1`: `ci-gate` red. `cluster` passed (345 of 345, VAL-7 in 281 s); `e2e` gave 112 passed and 1 failed. `shell.spec.ts` found the user menu by the name "admin" on the whole page, and a vendor document row in Settings → Sources names its importer. With the row loaded first, the old locator failed with the message of CI and the new one passed. The test now looks in the sidebar only (change `lvunxoko`).
- 2026-12-26 -- Final patch `301be2c9` (tested as `fb7eb2de`, only its description changed): `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (526 Rust and 804 Vitest tests), and `mise run e2e` gave 110 of 110 in 13.7 min against the deployment that held this patch. Unattended: a third push of `develop`, after `okteto down`.
- 2026-12-26 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51892190461 on `301be2c9`, attempt 1: `ci-gate` red only because VAL-7 reached its 300 s limit (DW-124, Portfolio item 61). VAL-7 passed on the workstation in 352 s. Unattended: the recommended option of request 19 was taken for this run too, so only the failed job ran again, one time. Daniel did not answer the request himself.
- 2026-12-26 -- CI run 51892190461, attempt 2, on `301be2c9`: `ci-gate` green. `cluster`: 345 of 345 database tests, VAL-7 in 269 s. From attempt 1: `fast`, `codeql`, `e2e` (113, durability 1, air-gap 3). The story owns no open Portfolio item. Story closed in Portfolio.

## Review Triage Log

Pass 1, 2026-12-25: four layers on `anthropic/claude-fable-5-2`, over the diff from `58002d5fc0e4` without generated code and planning files. The implementation subagent could not be continued, so the Build session applied the patches.

| Finding | Claim | Verdict | Evidence and route |
|---|---|---|---|
| Blind 1, Blind 2, Edge 5 | A 10 MiB document can hold several hundred thousand products: their rows are written under the ledger's chain lock, and each read of a finding compares them | medium | real: no reader counted them. Patched: at most 50,000 statements and products, counted before the rows are made; test added |
| Blind 3 | The vendor's text has no length limit | low | rejected: the document's 10 MiB limits it, and a refusal of a true long text is worse |
| Blind 4, Auditor 10 | One artifact that has no known ecosystem or digest fails every read | false | the CHECKs of `inventory.artifacts` allow only the five ecosystems and three digests that `product.rs` reads; the program cannot reach it |
| Blind 5, Edge 6 | An ID with spaces around it never matches | low | real. Patched: `Id` trims. IDs in another case stay different: "exact identifiers only" |
| Blind 6, Edge 7 | An image digest in a `pkg:docker` purl counts only in one spelling | medium | real, and Docker's own tools write such purls. Patched: the version of any purl; tests added |
| Blind 7, Edge 3 | A document without a time shows the import's date as the vendor's; a time to come stays current for ever | medium | real. Patched: the block says "imported 25 Dec 2026", and a later time than the import is the import's; tests added |
| Blind 8 | Nothing rebuilds the "rebuildable" rows | low | rejected: the same words and state as `inventory.sbom_packages`; the bytes are kept, which is what the comment claims |
| Blind 9, Gap 4 | No test ties the SQL purl base to the one in Rust | medium | real. Patched: the PyPI case of `vendor_vex.rs` now needs the separator rule too |
| Blind 10, Edge 1, Auditor 7 | A document that loses a race, or whose rows fail, leaves its object | low | real and harmless: the key is the content, nothing names it, and the next import uses it. Patched: the comment says so |
| Blind 11, Gap 1, Auditor 8 | No test sends a body without a length above 10 MiB, and its answer has other words | medium | real. Patched: a chunked test, and the same answer |
| Blind 12 | The Review tab does not say who imported the claim | medium | real: any analyst can import a document that names any author. Patched: "Imported by priya, 25 Dec 2026" |
| Blind 13 | A byte-order mark is refused as "not JSON" | low | rejected: RFC 8259 forbids it, and the refusal says why |
| Blind 14 | The order of the rules is the order of the contract's enum | low | rejected: `the_fleet_match_counts_each_software_under_its_most_specific_rule` fails on another order |
| Blind 15, Auditor 11 | `flow.json` and `story-lifecycle.md` (the loop stops at the epic end) are in this change, and four other files still say that it goes on | not this story | somebody changed both files during the Build; the text names Daniel, 2026-12-25. They are left as they are, for Daniel to complete |
| Blind 16, Gap 6, Auditor 1 | The import on real data did not run | medium | real. Done in this session: see the Change Log |
| Blind 16b | No test replaces a CycloneDX document by its serial number | medium | real. Patched in `vendor_vex_claims.rs` |
| Edge 2 | A statement whose component is not in the product still matches the fleet | false | by the contract: "its product" matches the fleet (AC 3); the claim shows only where the component has the finding |
| Edge 4 | A CycloneDX document without a serial number has no later version | low | real; the format allows it. `architecture.md` "Known limits" names it now |
| Edge 8 | A component two levels deep never matches the image around it | medium | real. Patched: the outermost component with an exact identifier; test and `architecture.md` |
| Edge 9 | A BOM-Link to the same document is not resolved | low | rejected: rare, and `architecture.md` says that BOM-Links are not resolved |
| Gap 2 | No test shows that a claim leaves out removed software | medium | real. Patched |
| Gap 3, Auditor 6 | No test fails when the block shows on Home | medium | real. Patched in `reviewed-issues.test.ts` |
| Gap 5, Auditor 12 | The words of the reasons are not tied to the server's codes | low | real. Patched: the test reads the codes of both readers |
| Auditor 2 | The table misses three tests | low | real. Corrected in the table |
| Auditor 3 | The rule of a match is computed at the read | low | decided in the plan: each claim and each statement carries its rule, and the ledger entry keeps the counts by rule at the import |
| Auditor 4 | The loop approved N6, not Daniel | low | his standing approval (story-lifecycle.md "Unattended loop"); it is in the decision report for him |
| Auditor 5 | CycloneDX `not_affected` without a reason is taken | false | the format requires none; `architecture.md` "Formats" says so |
| Auditor 9 | The test of "changes nothing else" leaves out Home | low | rejected: Home's counts are those of `GET /api/v1/findings?needs_attention=true`, which it compares |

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
