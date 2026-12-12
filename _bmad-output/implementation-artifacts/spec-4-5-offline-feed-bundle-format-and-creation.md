---
title: 'Story 4.5: Offline feed bundle format and creation'
type: 'feature'
created: '2026-12-12'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '4-5-offline-feed-bundle-format-and-creation'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** An air-gapped Armoury has no vulnerability DB and no enrichment: nothing carries current intel across the air gap, and the bundle format (ARCH20) was an open gap.

**Approach:** Record the format in `architecture.md` ("Offline feed bundles", 2026-12-12). Add three `armoury bundle` commands: `scope` (in the air-gapped instance, from the database), `create` (on a connected machine, no database: download and validate every source, write the manifest, sign it with cosign, write one tar) and `verify` (offline, for the operator and for Story 4.6). Add the `signing` module and the pinned cosign to the image.

## Acceptance Criteria (from epics.md, Story 4.5)

**Given** the open enrichment-bundle format gap (ARCH20)
**When** this story is planned
**Then** the bundle format (manifest, contents, versioning, signature scheme) is recorded as an amendment to `architecture.md` and approved by the user before implementation.

**Given** a connected machine
**When** the operator runs the documented bundle command (`armoury bundle create`, shipped as part of the control-plane binary or image)
**Then** it produces one archive containing the Grype DB and the KEV, EPSS, OSV and CNA snapshots, with a manifest listing each component's source, version, retrieved_at and checksum (FR10, ARCH20)
**And** CVE List v5 is carried as daily deltas against the base version the manifest names (a full snapshot only when the target instance has no base), and OSV is carried in the instance's configured mode (fleet-scoped by default; full mirror if chosen), so a routine fleet-scoped bundle stays in the low hundreds of MB rather than ~3.5 GB (measured 2026-11-04: Grype DB 190 MB, CVE v5 full 621 MB / delta ~3 MB, OSV full 2.7 GB).

**Given** OSV must be fleet-scoped but the bundle is built on a separate connected machine
**When** the operator creates a bundle
**Then** in fleet-scoped mode they supply a scope manifest exported from the air-gapped instance (`armoury bundle scope`, listing CVE IDs and package coordinates only — no credentials or internal hostnames), and the bundle command uses it.

**Given** an operator signing key
**When** the bundle is created
**Then** the manifest is signed with cosign, and a matching offline verification command is printed (ARCH18)
**And** this story creates the `signing` module (key signing and verification, used for bundles here; Story 4.11 uses it for ledger checkpoints and Story 9.4 extends it to packs), and adds the pinned cosign binary to the control-plane image, verified against its published checksum.

**Given** a bundle
**When** it is tampered with (any byte of any component or the manifest)
**Then** verification fails — proven by a test.

## Boundaries & Constraints

**Always:**
- The format is `architecture.md` → Infrastructure & Deployment → "Offline feed bundles" (items 1-8): tar layout and entry order, `manifest.json` fields and `format_version` 1, component contents, the scope manifest, the cosign flags and the verification steps. Code follows it; a deviation is a Change Log line and an architecture edit.
- Commands (hand-parsed, as `main.rs` does today; no new CLI crate): `armoury bundle scope [--out <file>]` (stdout by default); `armoury bundle create --key <key> [--scope <file>] [--out <file>]`; `armoury bundle verify --key <public key> <bundle>`. Exit 0 on success; on failure a one-line reason on stderr and a non-zero exit.
- `create` refuses to run when `ARMOURY_AIR_GAPPED=true`, and needs `COSIGN_PASSWORD` set (empty for a key without a password); the password goes to cosign through its environment only.
- `create` stages files in a run folder next to the output file and writes `<out>.partial`, then renames it. Any source, validation or signing failure leaves no bundle and removes the staging folder.
- Sources and their test URLs are the ones the online updates use (`ARMOURY_TEST_GRYPE_DB_LISTING`, `ARMOURY_TEST_{KEV,EPSS,CVE_LIST,OSV_API,OSV_ALL}_URL`). Each document passes the online parser before it enters the bundle. The CVE List plan is `cve::next(scope.cve_list_base, today)`: deltas from the base until today, where a 404 on yesterday's delta ends the list and a 404 on an older one fails `create`; a baseline without a scope, with no base or with a base more than 30 days old.
- OSV fleet: querybatch for the scope's `packages` (follow `next_page_token`), then `GET /v1/vulns/{id}` (8 at a time) for each returned ID and each scope `vulnerability_ids` entry; a 404 is a miss, not a failure. The raw JSON of each record goes into a zip of `<id>.json` members in ID order; the version is the newest `modified`, or `created_at` when no record matched. OSV full: `all.zip`, validated record by record.
- `scope` reads with the application login: packages from `records::fleet_purls` turned into `osv::Query` JSON (`Query::json(None)`), aliases of in-scope findings (`IN_SCOPE`), `records::cve_version` and `ARMOURY_OSV_MODE`. In `full` mode the two lists are empty. A purl that `osv::query` cannot read is left out.
- `verify` streams the tar once: it keeps `manifest.json` and its signature, hashes each component entry, runs `cosign verify-blob` (architecture item 7), then checks the manifest rules, each file's size and checksum, and the exact entry set.
- cosign `3.1.6`: Dockerfile stage `cosign` downloads `cosign-linux-${TARGETARCH}` from `https://github.com/sigstore/cosign/releases/download/v3.1.6/`, checks SHA-256 (`amd64` `318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6`, `arm64` `bbb2ebc765f483cf9fac42da8763dddc2b55b350ee12ea0c44a520a6d6d52334`) and runs `cosign version`; copy it into the `dev` and final images. Pin `"github:sigstore/cosign" = "3.1.6"` in `mise.toml` (aqua fails on this workstation) for local runs and tests. Path: `tools::program_from_env("cosign", "ARMOURY_TEST_COSIGN")`.
- Decided (unattended, recommended): `risk: 'high'` (signing and tamper evidence); a bundle without a scope is complete (CVE baseline and full OSV); `create` prints the bundle path, its size, each component's name and version, and then `armoury bundle verify --key <key path with .key replaced by .pub> <bundle path>`; DW-150 is settled by architecture item 8 (no raw documents kept by the instance).

**Never:**
- No import, activation, ledger entry or database write (Story 4.6); `create` and `verify` never open the database.
- No transparency log, TUF, Fulcio or Rekor request; no password, key material or scope content in argv or logs.
- No credentials, connection names, registry hosts or purl qualifiers in a scope manifest.
- Armoury never reads the Grype SQLite schema; `create` does not run `grype db import`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| Fleet bundle | scope: base B (2 days old), fleet, packages and IDs | tar with 5 components; `cve_list` delta, base B, 2 files; `osv` fleet zip | N/A |
| Complete bundle | no `--scope` | `cve_list` baseline, `osv` full `all.zip` | N/A |
| Base current | scope base = today | `cve_list` delta, no file, version B | N/A |
| Source fails | KEV 500, bad EPSS, checksum mismatch, old delta 404 | no bundle, no `.partial`, no staging folder | exit non-zero with the source and reason |
| Bad scope | unknown field, purl with `?`, bad ID | refused before any download | exit non-zero |
| Air-gapped | `ARMOURY_AIR_GAPPED=true` | `create` refused, no request | exit non-zero |
| Tampered | one byte changed in any entry; an entry added, removed or repeated | `verify` fails | exit non-zero, names the entry |
| Wrong key | another public key | `verify` fails | exit non-zero |

</frozen-after-approval>

## Code Map

- `control-plane/src/main.rs:61-69` -- hand-written dispatch: add `Some("bundle")` and the usage text; keep logic in `feeds::bundle` (main.rs is 445 lines, 500 is the limit). Reuse the source builders near `main.rs:361-410` (`ARMOURY_TEST_*`) for `create`.
- `control-plane/src/feeds/{listing.rs:45 read_listing,:65 candidate,update.rs:129 download}` -- Grype DB listing, archive URL, streamed download with SHA-256 and 2 GiB cap; widen to `pub(crate)` as needed. Version `"{schema}_{built}"` (`listing.rs:83`).
- `control-plane/src/enrichment/update.rs:128 download,:151 download_file` -- the HTTP helpers (`pub(super)` today); `kev::parse` (`kev.rs:48`), `epss::{gunzip,parse}` (`epss.rs:42,58`), `cve::{next,baseline_url,delta_url,parse,unpack_baseline,records}` (`cve.rs:95-270`), `osv::{query,Query::json,parse,records}` (`osv.rs:77-295`), `osv/fleet.rs:23 listed,:64 fetch` (returns parsed records: keep the raw bytes too), `records.rs:73 cve_version,:99 fleet_purls, IN_SCOPE :23`.
- `control-plane/src/tools/mod.rs` -- `Invocation`/`run` (cleared env, timeout, stderr tail), `program_from_env`, `RunFolder`.
- `control-plane/src/instance/mod.rs:21` -- `air_gapped_from_env()`.
- New `control-plane/src/feeds/bundle/` -- `mod.rs` (commands, `Error`), `manifest.rs` (manifest and scope types, serde, validation), `create.rs` (+ per-source helpers as the file grows), `scope.rs`, `verify.rs`, `tests.rs`. New `control-plane/src/signing/{mod.rs,tests.rs}` -- `sign_blob`, `verify_blob` through `tools::run` (`HOME` set to the run folder), one `thiserror` enum.
- `control-plane/Dockerfile` (stages at :39 and :59 show the pattern; copies at :81-82, :90-91); `mise.toml:26-29`; the pin tests `src/inventory/sbom/tests.rs:231` and `src/scan/tests.rs:56` show the cosign pin test.
- Tests: `control-plane/tests/blackbox/{mod.rs:111-150 Settings,grype_listing.rs,enrichment_stub.rs,records_stub.rs,records_zip.rs,feed_archives.rs}`; declare new files in `tests/standalone.rs` or `tests/database.rs`.
- Docs: `charts/armoury/README.md:339` (air-gapped mode) and `AGENTS.md` layout (`src/signing/`, `feeds/bundle/`).

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/src/signing/{mod.rs,tests.rs}`, `control-plane/Dockerfile`, `mise.toml`, `mise.lock` -- cosign stage and pin, `sign_blob`/`verify_blob`, pin test.
- [ ] T2 `control-plane/src/feeds/bundle/manifest.rs` -- manifest and scope types, strict parse (unknown field, version, name), caps, checksum format.
- [ ] T3 `control-plane/src/feeds/bundle/create.rs` (+ helpers), visibility in `feeds/` and `enrichment/` -- download and validate the five sources, CVE plan, OSV fleet zip and full mirror, staging, manifest, signing, tar, printed command.
- [ ] T4 `control-plane/src/feeds/bundle/scope.rs` -- scope from the database.
- [ ] T5 `control-plane/src/feeds/bundle/verify.rs` -- streamed verification.
- [ ] T6 `control-plane/src/main.rs` -- `bundle` dispatch and usage.
- [ ] T7 tests in the AC-to-test table; stub modes as needed. The ATDD tests below exist and fail; Build adds the unit tests (`feeds/bundle/tests.rs`: CVE plan, manifest rules and caps).
- [ ] T8 `charts/armoury/README.md` ("Offline feed bundles": key pair, scope, create with the binary or the image, verify), `AGENTS.md` layout.

**Acceptance Criteria:** as above (epics.md); the I/O matrix lists the edge cases.

**ATDD tests (2026-12-12, failing before the code; `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`):** black-box runs of the `armoury` binary with stubs of the five sources and the pinned cosign. Helpers: `control-plane/tests/blackbox/bundle/{mod.rs,sources.rs,archive.rs}`.
- `control-plane/tests/bundle_create.rs` (AC 2, AC 3): `a_fleet_bundle_holds_every_feed_with_its_manifest`, `without_a_scope_the_bundle_is_complete`, `a_current_base_carries_no_cve_list_file`, `fleet_osv_asks_only_for_the_scope`.
- `control-plane/tests/bundle_create_refusals.rs` (AC 2, AC 3, AC 4): `a_failed_source_leaves_no_bundle`, `air_gapped_refuses_to_create`, `a_bad_scope_is_refused_before_any_download`, `create_needs_the_key_password_in_the_environment`.
- `control-plane/tests/bundle_signing.rs` (AC 4): `the_manifest_is_signed_and_the_printed_command_verifies`, `the_key_password_reaches_cosign_only_through_its_environment`, `the_image_and_the_gate_pin_the_same_cosign`.
- `control-plane/tests/bundle_verify.rs` (AC 5): `any_changed_byte_fails_verification`, `an_added_removed_or_repeated_entry_fails`, `another_key_fails`.
- `control-plane/tests/bundle_scope.rs` (AC 3, `test-db` step): `the_scope_lists_only_vulnerability_ids_and_package_coordinates`.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| 1 Format recorded and approved | Manual: `architecture.md` "Offline feed bundles"; Change Log `Unattended: plan approved` | manual | |
| 2 One archive, manifest, CVE deltas, OSV mode, size | `control-plane/tests/bundle_create.rs::a_fleet_bundle_holds_every_feed_with_its_manifest`, `::without_a_scope_the_bundle_is_complete`, `::a_current_base_carries_no_cve_list_file`; `control-plane/tests/bundle_create_refusals.rs::a_failed_source_leaves_no_bundle`, `::air_gapped_refuses_to_create`; Build: `control-plane/src/feeds/bundle/tests.rs` (CVE plan, manifest rules) | blackbox (stubs, real cosign), unit | ATDD: red (unknown command `bundle`) |
| 3 Scope manifest: IDs and coordinates only, used by create | `control-plane/tests/bundle_scope.rs::the_scope_lists_only_vulnerability_ids_and_package_coordinates` (also feeds the exported file to `create`); `bundle_create.rs::fleet_osv_asks_only_for_the_scope`; `bundle_create_refusals.rs::a_bad_scope_is_refused_before_any_download` | DB, blackbox | ATDD: red (unknown command `bundle`) |
| 4 Signed with cosign, command printed; `signing` module; pinned cosign | `control-plane/tests/bundle_signing.rs::the_manifest_is_signed_and_the_printed_command_verifies`, `::the_key_password_reaches_cosign_only_through_its_environment`, `::the_image_and_the_gate_pin_the_same_cosign`; `bundle_create_refusals.rs::create_needs_the_key_password_in_the_environment` | blackbox (real cosign), file check | ATDD: red (unknown command `bundle`; the image has no cosign) |
| 5 Any tampered byte fails verification | `control-plane/tests/bundle_verify.rs::any_changed_byte_fails_verification` (each entry, the signature included), `::an_added_removed_or_repeated_entry_fails`, `::another_key_fails` | blackbox (real cosign) | ATDD: red (unknown command `bundle`) |

## Deferred work in scope

- DW-150 (owner Story 4.5): settled by architecture item 8; resolve at close.
- DW-152 (owner Story 4.5): run `bundle create` without a scope once on `mise run dev`, record the `all.zip` record count, time and memory; widen validation if a real record is refused.
- DW-141 (owner Story 4.6), DW-93 (`main.rs`): files touched; owners unchanged.

## Implementation Notes

- Linear (CHECKPOINT 1): story INF-54 moved to In Progress. Tasks T1-T8 are `pending` in the manifest (`task:story:4:4.5:t1`..`t8`): `save_issue` failed with the workspace free issue limit (HTTP 400, request a68e9a48efa00035); Reconcile retries.

## Spec Change Log

- 2026-12-12 -- Epic 4 context recompiled (`architecture.md` was newer). Spec about 3,600 tokens, inside the 4,000 target.
- 2026-12-12 -- AC 1: the bundle format is recorded in `architecture.md` → Infrastructure & Deployment → "Offline feed bundles (ARCH20, decided 2026-12-12, Story 4.5)", items 1-8, and the minor-gap entry is closed. The cosign 3.1.6 sign and verify flags were tried on the workstation: both work with no network (proxy to a dead port) and a changed blob fails.
- 2026-12-12 -- Unattended: the intent gaps (complete bundle without a scope, the printed verify command, staging next to the output, DW-150) took the recommended option; recorded under Boundaries "Decided".
- 2026-12-12 -- Unattended: `risk: 'high'` (the recommended answer to the CHECKPOINT 1 risk question): the story adds cosign signing and the tamper check of bundles (story-lifecycle.md "High-risk stories": signing, tamper evidence). So Build stops after the plan; the next step is `bmad-testarch-atdd` with this spec.
- 2026-12-12 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk), including the `architecture.md` amendment of AC 1 (Daniel's standing approval, story-lifecycle.md "Unattended loop"). Status `ready-for-dev`.

- 2026-12-12 -- ATDD (`bmad-testarch-atdd`, change `qrozsntq`): 15 failing acceptance tests in five files (list under Tasks; checklist in `_bmad-output/test-artifacts/`). Red result: `test-rust` 368 run, 354 pass, 14 fail (the new tests, each on `unknown command "bundle"` or the missing cosign stage); the scope test fails the same way against an AGE Pod. The test files differ from the plan: `bundle_signing.rs` and `bundle_create_refusals.rs` are new, and the planned unit tests for the password, the image pin and a bad scope are black-box tests, because a unit test of a module that does not exist stops the build.
- 2026-12-12 -- ATDD: the `"github:sigstore/cosign" = "3.1.6"` pin of T1 is in `mise.toml` and `mise.lock` already (this change): the tests run the real cosign from `PATH`. The lock's `linux-x64` and `linux-arm64` sums equal the two sums of the Boundaries, so the image test compares the Dockerfile with the lock. The Dockerfile stage and the copies stay with T1.
- 2026-12-12 -- ATDD finding for T1 and T5: `cosign verify-blob` alone does not meet "a changed byte in any entry fails" for `manifest.json.sigstore.json`. Cosign 3.1.6 still verifies when the `publicKey.hint` changes, when `v0.3` in `mediaType` becomes `v0.2`, and when the unused bits of the last base64 character of the signature change (probe: each byte of a signature file changed in turn). `verify` needs its own strict check of that file: the exact `mediaType`, a hint equal to base64(SHA-256(DER of the public key)), and canonical base64. An ECDSA signature also has a second valid form (`s` and `n - s`) that no such check finds; the manifest and each component stay bound by the signature and the checksums.
- 2026-12-12 -- Unattended: Create mode (the first option). The tamper test includes the signature entry, with one changed byte in the hint and in the `mediaType` version (the frozen matrix says "any entry"; a test that avoids the known gap is a weaker test). If Build decides that the signature file is out of the rule, it changes architecture item 7 and the test with a Change Log line.
- 2026-12-12 -- Unattended: interfaces that the tests fix where the spec is silent. The scope manifest has a `format` field (`armoury-bundle-scope`), as the bundle manifest has. A `create` failure names the component by its manifest name (`grype_db`, `kev`, `epss`, `cve_list`, `osv`) and the reason on one stderr line; a `verify` failure names the entry path, and a signature failure names `manifest.json`. `bundle scope` writes only the manifest to stdout (no log line). The output folder holds only the bundle after a successful `create`. The Dockerfile uses `ARG COSIGN_VERSION`, `ARG COSIGN_SHA256_AMD64` and `ARG COSIGN_SHA256_ARM64`.
- 2026-12-12 -- ATDD dev environment: `/readyz` 200. In the control-plane Pod of `mise run dev`, `armoury bundle scope` answers `unknown command "bundle"` and no `cosign` is on `PATH`. The red state matches the tests.

## Review Triage Log

## Design Notes

- One signature over the manifest, with every file bound by its SHA-256, keeps cosign's input small and lets `verify` stream multi-GB components. The verify command is Armoury's, because `cosign verify-blob` alone proves only the manifest.
- ponytail: fleet OSV fetches each record again for every bundle (no knowledge of the instance's copies); a `modified` list in the scope is the upgrade path if bundles get slow.

## Verification

**Commands:**
- `mise run check:test-rust` -- expected: bundle and signing tests pass with the pinned cosign.
- `mise run check:test-db` -- expected: the scope test passes.
- `mise run check` -- expected: green.

**Manual checks:**
- On `mise run dev` (after the image rebuild with cosign): `kubectl exec` into the control plane, run `armoury bundle scope`, generate a key pair, `armoury bundle create --scope` against the real sources, and the printed `verify` command; record sizes and versions in the Change Log. Then DW-152 (no scope).
