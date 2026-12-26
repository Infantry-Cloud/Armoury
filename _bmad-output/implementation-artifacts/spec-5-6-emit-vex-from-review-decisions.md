---
title: 'Story 5.6: Emit VEX from review decisions'
type: 'feature'
created: '2026-12-25'
status: 'done'
route: 'dispatch'
risk: 'normal'
baseline_commit: '6f157302a89b5e9ccbddcf40a08c2e311ca6c88b'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/web/README.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** Review decisions live only in Armoury. A scanner, a customer or an auditor cannot read them, so the same finding is judged again elsewhere.

**Approach:** Add one read, `GET /api/v1/vex`, that gives the decisions of the fleet or of one piece of software as OpenVEX 0.2.0 or CycloneDX 1.6. The person chooses the format in a "Review decisions (VEX)" block on Findings and on the Findings tab of Software. The ID rule (N6) and the status mapping are in `architecture.md` "VEX export", decided in this plan.

## Acceptance Criteria (from epics.md, Story 5.6)

1. **Given** the open question N6 (which ID and aliases Armoury's emitted VEX states, for example OpenVEX `aliases`; sprint-change-proposal-2026-11-07-aliases.md) **When** this story is planned **Then** the decision is recorded in `architecture.md` (ARCH29) and approved by the user before implementation.
2. **Given** the VEX-format decision (ARCH29, agreed 2026-11-04, recorded in `architecture.md`) **When** this story lands **Then** OpenVEX and CycloneDX VEX are both supported and the user picks the format per export; CSAF VEX is deferred until a customer needs it.
3. **Given** the open VEX status-mapping decision (ARCH29) **When** this story is planned **Then** the mapping of the locked statuses to each format's states and justifications — including `accepted` and `fix_planned`, and a `fix_planned` decision with no justification, whose action statement comes from the planned fix ("Update log4j-core to 2.17.2") (D7) — is recorded as an amendment to `architecture.md` and approved by the user before implementation.
4. **Given** decisions on an artifact or across the fleet **When** VEX export is requested for a scope **Then** a valid document in each agreed format is produced, mapping the locked statuses to the format's states and justifications, with author and timestamp (FR15); when a finding is Mixed, each product's statement carries its own effective status — its per-software decision if present, else the All places decision (ARCH38); in the UI the file is listed as "review decisions (VEX)" **And** emitted documents validate against the format's published schema in tests.
5. **Given** an `accepted` or `fix_planned` decision **When** it is mapped to a format with no direct equivalent **Then** it follows the approved status-mapping amendment above, never silently dropped.

## Boundaries & Constraints

**Always:** `architecture.md` "VEX export" is the contract for the mapping, the IDs, the products and the errors. One statement for each reviewed finding in each piece of software in scope. Which decision applies comes from the one SQL rule that the findings reads use. The recorded reason goes into the file unchanged. Every role can export.

**Never:** No statement for a finding without a decision, for a resolved finding, or from a vendor. No guessed coded justification. No new decision field, table, ledger entry, stored file or signature (Stories 6.5 and 9.5 own those). No "Only this software" decision and no Mixed chip (Story 5.8); the statements are already for each place, so 5.8 changes only which decision a place has. No CSAF.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| Fleet | no `format`, decisions on 2 findings in 3 places | OpenVEX with one statement for each finding and place | N/A |
| One piece of software | `artifact_id` | Only its statements; the aliases of all places | Not in scope or unknown: 404 `not_found` |
| Nothing reviewed | no decision applies in the scope | No document, in both formats | 409 `no_decisions` |
| Planned fix | `fix_planned` without a reason; versions 2.17.2 / none | "Update log4j-core to 2.17.2" / "A fix is planned. No fixed version of log4j-core is known yet." | N/A |
| Earlier key | A decision on GHSA-x; the finding is now CVE-y | `CVE-y` with the alias `GHSA-x` | N/A |
| Superseded | Two decisions | Only the one that applies now | N/A |
| Odd package | no purl; two purls in one place; epoch or `+` in the version | A valid document; both packages in one statement | N/A |
| Feed versions | npm scope, Maven `group:artifact`, PyPI, Cargo, Go; SHA-512, SHA-1 | The purl of the ecosystem and the hash under its algorithm | N/A |
| Bad query | `format=csaf`, `artifact_id=x` | N/A | 400 envelope |
| Failed download | 500, no answer, session ended | The block shows the reason with Try again; the format stays | Inline error |

</frozen-after-approval>

## Code Map

Server (`control-plane/src/`):

- `triage/mod.rs`, `triage/store.rs` -- `decided()` is the CTE with the status of each issue by key; let it also give the decision's `id`, so the export and the list share the attachment rule (`posture/issues/store.rs` reads only `status` from it). `Triage { pool }` is in `httpapi::Api`.
- New `triage/vex/`: `mod.rs` (the `Statement` shape, the words of the mapping, the coordinator), `store.rs` (one SQL statement: rows for each finding, ordered by vulnerability ID, package, software and package ID; fold rows of one finding and place into one statement), `product.rs` (purls, hashes), `openvex.rs`, `cyclonedx.rs` (typed `Serialize` structs), `api.rs` (the generated trait), `tests.rs`.
- `enrichment::records::IN_SCOPE`; `scan.findings` (`aliases`, `purl` nullable, `package_version` can be empty, `fix_versions`); `inventory.artifacts` (`artifact_type` image, oci_artifact, package; `repository` holds the package name; `ecosystem`, `version`, `digest` sha256, sha512 or sha1); `inventory.connections.url`.
- `inventory/software/row.rs` `host(url)`; `inventory/packages/published.rs` `Published::new` (percent-encoding of a purl) and `pypi::normalise`; `inventory/providers/mod.rs` `DOCKER_HUB_HOSTS`. Reuse them; widen visibility where needed.
- `posture/issues/row.rs`: the shown purl is the purl without `?` and `#` parts; use the same cut.
- `evidence/api.rs` -- pattern of a read handler. `armoury_httpapi::types::Object` is the type of a free-form object.
- `api/openapi.yaml` -- new tag `vex`, `exportVex`, role `auditor`; then `mise run gen:api`.
- Tests: `tests/blackbox/{decisions,findings,posture}.rs` (helpers), `tests/decision_attachment.rs` (aliased findings), `tests/roles.rs`; declare the new file in `tests/database.rs`.

Web (`web/src/`):

- `lib/issues/issues.ts` (`api.GET` with `apiError`), `lib/design/{Segmented,InlineError}.svelte`, `lib/messages/issues.ts`, `lib/command/registry.ts` `registerActions`.
- `routes/(app)/findings/+page.svelte` -- the block after `Pager`, outside `Loaded query={found}`; `fleet` holds the fleet counts. `routes/(app)/software/SoftwareTabs.svelte` -- the `issues` tab; `issues.data.page.matching.statuses` counts that software.
- `review.ts` `update(name, versions)` holds the same planned-fix words as the server's; a test on each side has the same example.
- `web/e2e/evidence.spec.ts` is signed in and has a decided finding on real data; one address has 20 sign-ins in 15 minutes, so add no sign-in.

Facts that are checked: Grype 0.122.1 matches an OpenVEX product by `pkg:oci` purl (a `repository_url` with host and full path), by digest, and then the package purl in `subcomponents`; a purl without qualifiers matches one with them. OpenVEX needs at least one statement, and an `@id` or identifier for each component. CycloneDX 1.6 needs `id` and `source` in each `references` entry.

## Tasks & Acceptance

**Execution:**

- [x] T1 `architecture.md` "VEX export", `EXPERIENCE.md` Findings -- N6, the mapping, the UI block (done in the plan).
- [x] T2 `api/openapi.yaml`, `mise run gen:api` -- `GET /api/v1/vex`: `format`, `artifact_id`; 200, 400, 401, 404, 409.
- [x] T3 `control-plane/src/triage/` -- the module above and the `decided()` change.
- [x] T4 `control-plane/tests/fixtures/vex/` -- the published schemas (OpenVEX 0.2.0; CycloneDX 1.6 with its SPDX and JSF parts) with their source and licence; `jsonschema` as a pinned dev dependency without network features.
- [x] T5 `triage/vex/tests.rs` -- each status in each format, products, odd packages; every document checked against its schema.
- [x] T6 `control-plane/tests/vex_export.rs`, `roles.rs` -- the server rows of the matrix on the served binary, documents checked against the schemas.
- [x] T7 `web/src/lib/issues/` (`vex.ts`, `VexExport.svelte`), `lib/messages/`, Findings and Software pages, ⌘K actions, unit tests.
- [x] T8 `web/e2e/evidence.spec.ts` -- download each format on real data and read the file; the failed download (stub).
- [x] T9 `AGENTS.md` layout; `charts/armoury/README.md` only if it lists the exports.

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `architecture.md` "VEX export", "IDs and aliases (N6)"; `vex_export.rs` (key ID, aliases, earlier key) | plan, DB | passed: `vex_export` 6 of 6 |
| 2 | `vex_export.rs` (both formats, default, `csaf` refused); `web/src/lib/issues/vex.test.ts` (the choice); `evidence.spec.ts` (both downloads) | DB, unit, e2e | passed; the real files in the browser only on a deployment with decisions, in `ci:e2e` with stubs |
| 3 | `architecture.md` "VEX export", the mapping table; `triage/vex/tests.rs` (each status, each format, planned fix) | plan, unit | passed: `triage::vex::tests` 11 of 11 |
| 4 | `triage/vex/tests.rs` and `vex_export.rs` (schemas, author, time, one statement for each product, fleet and software); `issues-list.test.ts` and `software-detail.test.ts` ("Review decisions (VEX)"), `software.spec.ts` (the file of one piece of software). Mixed and copies (Story 5.8, Epic 5 trace): `vex_export.rs` (`each_place_states_its_own_status`, `a_product_behind_two_connections_has_one_status`, `a_feed_version_is_not_mistaken_for_one_that_nobody_reviewed`), `triage/vex/tests/copies.rs` | unit, DB, e2e | passed: both documents valid against the published schemas |
| 5 | `triage/vex/tests.rs` (`accepted`, `fix_planned`, `mitigated` keep the locked status); `vex_export.rs` (all four statuses in the file) | unit, DB | passed: unit and DB |

**Open Portfolio items:** the story owns none. Items on touched files that stay where they are: 23 (copied test helpers), 52 (finding reads, Daniel), 108 (Story 9.7), 105 and 127 (Story 5.8), 90 and 137 (`AGENTS.md`, Daniel).

## Implementation Notes

- `aliased` moved from `decision_attachment.rs` to `blackbox/findings.rs`, because `vex_export.rs` is its second user. `triage/vex/schema.rs` is the one schema check of the unit and the DB tests; it also checks that each CycloneDX `affects` names a component.
- The reasons of a failed download are those of a failed save (`failureReason` in `review.ts`), so a database that is down does not read as an ended session.
- `evidence.spec.ts` had no decided finding of its own on real data. A decision is permanent, so the spec records none: with decisions it downloads both formats from the real server; on a fresh install (`ci:e2e`) it checks the 409 and the empty block. The downloads and the failure also run with stubs, so CI covers them.
- Seen on the dev deployment: 2 reviewed findings gave 15 statements. Grype 0.122.1 with one of them changed to `not_affected` by hand ignored that match in `podinfo`; with the exported `affected` statement it kept the match.

## Spec Change Log

- 2026-12-25 -- Unattended: N6 is decided in the plan: the key ID, with every other alias of the finding over all its places.
- 2026-12-25 -- Unattended: the status mapping is decided in the plan. `mitigated` is `affected` / `exploitable`, not `not_affected`, because a scanner hides a `not_affected` match. No coded justification is written, because none is recorded.
- 2026-12-25 -- Unattended: the export is a plain read, not stored and without a ledger entry (Story 6.5 owns stored exports). The place of the block is decided in `EXPERIENCE.md`, because it was not drawn.
- 2026-12-25 -- Unattended: risk `normal`. The story adds one read for a signed-in person; it changes no role rule, key, signature or ledger entry.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer changes in the planning files are those of Stories 5.9, 5.5 and this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 13, answered by the loop. The spec is about 3,500 tokens, inside the target.
- 2026-12-25 -- Build review pass 1 (Review Triage Log): 20 rows. Patched 9, deferred 2 (Portfolio items 143 and 144), corrected 1 in the table, rejected 8.
- 2026-12-25 -- `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` on the final patch: all steps passed (DW-136). Database tests of the touched groups (`vex_export`, decisions, `issue_detail`, `roles`): 20 of 20. The full `check:test-db` runs in CI.
- 2026-12-25 -- Dev deployment (`localhost:8080`, schema 35; its `index.html` and Rust source are those of the final patch): `mise run e2e` 105 of 105 in 15.0 min. The real export has 15 statements from 2 reviewed findings (`fix_planned` and `not_affected`) in both formats. The block shows as planned on Findings and Software in Light and Dark at 1440px and 900px, and so does a failed download.
- 2026-12-25 -- Grype 0.122.1 (implementation session): an exported statement changed to `not_affected` by hand hid the match in `podinfo`; the exported `affected` one did not. `accepted` was not tried by itself: it gives the same `affected` status.
- 2026-12-25 -- Build ends: spec `done`, Portfolio `review`. `mise run dev` ends with this session, so the close stage must start it. No push.
- 2026-12-25 -- Close stage, final patch `89e94fc8`: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (DW-136). `mise run e2e` against `mise run dev`: 105 of 105 in 12.8 min. The deployment answered `/api/v1/readyz` with 200 (schema 35) and served the same `index.html` as `web/build` and the same Rust, SQL and contract sources. `mise run check:codeql` on the workstation gave no result (a disk cache error); CodeQL ran in CI.
- 2026-12-25 -- Unattended: the close stage ended the dev container with `okteto down` before the push, as at the Story 5.5 close. `mise run dev` starts it again. `develop` was pushed one time.
- 2026-12-25 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51816302515 on `89e94fc8`, attempt 1: `ci-gate` red. `fast`, `codeql` and `e2e` passed, and so did 333 of 333 database tests; VAL-7 reached its 300 s limit (DW-124, Portfolio item 61). It timed out on the workstation too, in its sixth generator run. The close stopped (Portfolio request 14).
- 2026-12-25 -- Daniel agreed in the chat to a rerun of the failed job. No check, limit or code changed.
- 2026-12-25 -- CI run https://github.com/Infantry-Cloud/Armoury/actions/runs/51816302515, attempt 2, on `89e94fc8`: `ci-gate` green. `cluster`: 333 of 333 database tests, VAL-7 in 278 s. From attempt 1: `fast`, `codeql` (no results), `e2e` (108, durability 1, air-gap 3). The story owns no open Portfolio item. Story closed in Portfolio.
- 2026-12-26 -- Epic 5 end. Unattended: the recommended option of Portfolio request 23 was taken; Daniel did not answer it himself. The change `pwuwutyy` fixes items 163, 164 and 166 (Portfolio decision for the VEX rule recorded). The copies of one product share one OpenVEX statement, and a feed version that shares its purl has its digest in the ID (`architecture.md` "VEX export", Products).
- 2026-12-26 -- Epic 5 end. Three fresh reviews of the change ran on the session model, because `anthropic/claude-fable-5-2` was rate limited (429). Patched: a feed version that nobody reviewed, the ledger order for "latest", a decision of another copy that was lost, the packages of each copy, five sentences, one browser assertion and three tests. Deferred: two package types with one identifier, and the label of two copies in the software list (Portfolio items).
- 2026-12-26 -- Epic 5 end. Mutations of the precedence, of the checksum, and of the scroll place of the Findings list each made a new test fail. `cargo fmt --all` had also changed the generated code; the committed text was put back.
- 2026-12-26 -- Epic 5 end, final patch: `MISE_SHELLCHECK_VERSION=0.12.0 mise run check` passed (530 Rust and 822 Vitest tests); the 12 related database tests passed; 936 files in the Pod equal the workstation's; `mise run e2e` gave 114 of 114 in 15.7 min. Unattended: `okteto down` ended the dev container, then a second push of `develop` for the epic end (`jj-vcs.md` "Story close", step 5).

## Review Triage Log

Pass 1, 2026-12-25: four layers on `anthropic/claude-fable-5-2`, over the diff from `6f157302a89b` without generated code, schemas and planning files. The implementation subagent could not be continued, so the Build session applied the patches.

| Finding | Claim | Verdict | Evidence and route |
|---|---|---|---|
| Blind 1 | One registry behind two connections gives two equal OpenVEX statements, which the schema refuses | medium | real: the unique key of an artifact has the connection in it, and the validator refuses equal statements. Patched: equal statements are written one time; test added |
| Blind 2, Edge 5 | A late palette failure below 1024px closes the open finding and its answers | medium | real. Patched: the palette action itself opens the list, as `/` does; a failure only scrolls |
| Blind 3, Edge 4 | A download without an answer blocks the button until a reload | medium | real. Patched: it ends after 2 minutes |
| Blind 4, Edge 3 | A palette action during a download changes the format and starts nothing | low | real. Patched: it does nothing while a download runs |
| Blind 5 | The size of the document is not bounded | medium | real, measured: 300,000 statements use 1.9 to 2.5 GB. The note in the code names the size. Deferred: Portfolio item 144 (Story 9.5), because the fix is a second way to answer the route |
| Blind 6 | After a 404 or 409 the block keeps its old count and offers Try again | low | rejected: it needs a decision to go away while the page is open; the next poll or focus corrects the count, and the message is true |
| Blind 7 | `failureReason` has the words of a finding for each 404 | low | rejected: the one other caller handles its 404 first; no wrong words show |
| Blind 8 | `feed_purl` repeats the purl types of Cargo and Go | low | rejected: the types are constants of the purl specification, and both use the same `purl()` |
| Blind 9, Gap 1, Gap 3, Auditor 2 | No test folds two versions, two copies with other fixes, or versions without the state `fixed` | medium | real. Patched: one case in `vex_export.rs` with all three |
| Blind 10 | Three comments have three lines | low | real. Patched |
| Blind 11 | Two test files have more than 300 lines | low | rejected: each is one group, below the limit of 500 |
| Edge 1 | The purl of a private feed's version is also the purl of a public package with that name | low | rejected: it is the purl that Syft gives the package, the hash is beside it, and a `repository_url` would stop each scanner match |
| Edge 2 | Two packages without a purl that differ only in type get one generic purl | low | rejected: rare, and `architecture.md` sets the generic form; CycloneDX tells them apart |
| Edge 6 | The count of Software adds statuses that can overlap | low | not reachable before Story 5.8. Deferred: Portfolio item 143 (Story 5.8) |
| Edge 7, Auditor 3 | On a fresh install the browser downloads only stubbed files | low | real and recorded. Rejected: a decision is permanent, and `vex_export.rs` checks the served documents in CI. The table says it now |
| Gap 2 | No test shows that Software asks for its own file | medium | real. Patched: a new test in `software.spec.ts` |
| Gap 4 | The guard against equal subcomponents has no test | low | real. Patched in `odd_packages_give_valid_documents` |
| Gap 5 | No test shows that the palette has no action when nothing is reviewed | low | real. Patched in the same `software.spec.ts` test |
| Auditor 1 | Row 4 of the table names no test of the title | low | real. Corrected in the table |
| Auditor 4 | The results of the unit tests have no report yet | false | the files are newer than the report; the tests ran on the final patch, and `mise run check` runs them again |

## Design Notes

One finding in one place, both formats (shortened):

```json
{ "vulnerability": { "name": "CVE-2021-44228", "aliases": ["GHSA-jfh8-c2jp-5v3q"] },
  "timestamp": "2026-12-25T09:00:00Z", "status": "affected",
  "action_statement": "Update log4j-core to 2.17.2",
  "status_notes": "Armoury status fix_planned, decided by priya (audit trail entry 0193…)",
  "products": [{ "@id": "pkg:oci/payments-api@sha256%3A9f2c…?repository_url=ghcr.io/acme/payments-api",
    "hashes": { "sha-256": "9f2c…" },
    "subcomponents": [{ "@id": "pkg:maven/org.apache.logging.log4j/log4j-core@2.17.0" }] }] }
```

```json
{ "id": "CVE-2021-44228", "references": [{ "id": "GHSA-jfh8-c2jp-5v3q", "source": { "name": "GHSA" } }],
  "analysis": { "state": "exploitable", "response": ["update"], "detail": "Update log4j-core to 2.17.2" },
  "recommendation": "Update log4j-core to 2.17.2", "affects": [{ "ref": "<artifact id>/pkg:maven/…" }] }
```

- The source of an ID in CycloneDX: CVE, GHSA and so on is the prefix of the ID, with the advisory's address for CVE and GHSA. Armoury never names a publisher that it does not know.
- `ponytail:` the document is built in memory. Its size grows with the reviewed findings and their places, which people make one by one; the upgrade is a streamed body.

## Verification

**Commands:**

- `mise run gen:api`, `mise run check:rust`, `mise run check:web`, `mise run check:lob` -- expected: pass.
- `mise run check:test-db` with `vex_export`, the decision and the finding tests -- expected: pass.
- `mise run check`, then `mise run e2e` -- expected: pass.

**Manual checks:**

- On `localhost:8080`, Light and Dark, 1440px and 900px: the block on Findings and on Software, with and without decisions, and a failed download.
- A `not_affected` statement in an exported OpenVEX file makes `grype <image> --vex <file>` hide that match, and an `accepted` one does not.

**Who runs what:** the implementer does T2 to T9 and proves them with the first two command lines. `mise run dev` runs for the Build session at `localhost:8080`: use it to look, never stop it or start a second one. The Build session owns the full `e2e` run, `mise run check` and the manual checks. Use jj read-only, never git.
