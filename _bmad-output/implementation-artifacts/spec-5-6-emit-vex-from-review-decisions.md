---
title: 'Story 5.6: Emit VEX from review decisions'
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

- [ ] T1 `architecture.md` "VEX export", `EXPERIENCE.md` Findings -- N6, the mapping, the UI block (done in the plan).
- [ ] T2 `api/openapi.yaml`, `mise run gen:api` -- `GET /api/v1/vex`: `format`, `artifact_id`; 200, 400, 401, 404, 409.
- [ ] T3 `control-plane/src/triage/` -- the module above and the `decided()` change.
- [ ] T4 `control-plane/tests/fixtures/vex/` -- the published schemas (OpenVEX 0.2.0; CycloneDX 1.6 with its SPDX and JSF parts) with their source and licence; `jsonschema` as a pinned dev dependency without network features.
- [ ] T5 `triage/vex/tests.rs` -- each status in each format, products, odd packages; every document checked against its schema.
- [ ] T6 `control-plane/tests/vex_export.rs`, `roles.rs` -- the server rows of the matrix on the served binary, documents checked against the schemas.
- [ ] T7 `web/src/lib/issues/` (`vex.ts`, `VexExport.svelte`), `lib/messages/`, Findings and Software pages, ⌘K actions, unit tests.
- [ ] T8 `web/e2e/evidence.spec.ts` -- download each format on real data and read the file; the failed download (stub).
- [ ] T9 `AGENTS.md` layout; `charts/armoury/README.md` only if it lists the exports.

## AC-to-test

| AC | Planned test | Level | Result |
|---|---|---|---|
| 1 | `architecture.md` "VEX export", "IDs and aliases (N6)"; `vex_export.rs` (key ID, aliases, earlier key) | plan, DB | |
| 2 | `vex_export.rs` (both formats, default, `csaf` refused); `web/src/lib/issues/vex.test.ts` (the choice); `evidence.spec.ts` (both downloads) | DB, unit, e2e | |
| 3 | `architecture.md` "VEX export", the mapping table; `triage/vex/tests.rs` (each status, each format, planned fix) | plan, unit | |
| 4 | `triage/vex/tests.rs` and `vex_export.rs` (schemas, author, time, one statement for each product, fleet and software); `vex.test.ts` and `evidence.spec.ts` ("Review decisions (VEX)") | unit, DB, e2e | |
| 5 | `triage/vex/tests.rs` (`accepted`, `fix_planned`, `mitigated` keep the locked status); `vex_export.rs` (all four statuses in the file) | unit, DB | |

**Open Portfolio items:** the story owns none. Items on touched files that stay where they are: 23 (copied test helpers), 52 (finding reads, Daniel), 108 (Story 9.7), 105 and 127 (Story 5.8), 90 and 137 (`AGENTS.md`, Daniel).

## Implementation Notes

## Spec Change Log

- 2026-12-25 -- Unattended: N6 is decided in the plan: the key ID, with every other alias of the finding over all its places.
- 2026-12-25 -- Unattended: the status mapping is decided in the plan. `mitigated` is `affected` / `exploitable`, not `not_affected`, because a scanner hides a `not_affected` match. No coded justification is written, because none is recorded.
- 2026-12-25 -- Unattended: the export is a plain read, not stored and without a ledger entry (Story 6.5 owns stored exports). The place of the block is decided in `EXPERIENCE.md`, because it was not drawn.
- 2026-12-25 -- Unattended: risk `normal`. The story adds one read for a signed-in person; it changes no role rule, key, signature or ledger entry.
- 2026-12-25 -- Unattended: `epic-5-context.md` is used as it is; the newer changes in the planning files are those of Stories 5.9, 5.5 and this plan.
- 2026-12-25 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"), Portfolio request 13, answered by the loop. The spec is about 3,500 tokens, inside the target.

## Review Triage Log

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
