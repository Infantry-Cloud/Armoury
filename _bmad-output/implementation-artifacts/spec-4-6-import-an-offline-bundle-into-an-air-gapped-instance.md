---
title: 'Story 4.6: Import an offline bundle into an air-gapped instance'
type: 'feature'
created: '2026-12-17'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '4-6-import-an-offline-bundle-into-an-air-gapped-instance'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** An air-gapped Armoury can build a signed offline bundle (Story 4.5) but cannot load one, so it has no vulnerability DB and no enrichment, and its posture cannot be current.

**Approach:** Add an admin-only streaming import (`POST /api/v1/feed-bundles`, and Settings → Sources) that verifies the bundle against the chart's trusted public keys, refuses a bundle that is not newer, and activates all five components in one database transaction with the online activation code, so re-evaluation and re-join follow as online. Posture shows the bundle age in air-gapped mode, with "Import bundle" for admins.

## Acceptance Criteria (from epics.md, Story 4.6)

**Given** Settings → Sources (bundle import, admin only) or the import API
**When** an admin uploads a bundle
**Then** the signature is verified against the trusted public keys listed in chart values (operator keys; an operator can remove any key) — every component checksum and schema is validated, and only then are all components activated together in one step (FR10, ARCH20 R8)
**And** a partial, corrupt, unsigned or untrusted bundle is rejected as a whole, the previous feeds stay active and are reported stale, and the reason is shown.

**Given** a successfully activated bundle
**When** activation completes
**Then** feed-delta re-evaluation (Story 4.2) and enrichment re-join (Story 4.3) run exactly as for online updates, and the import is appended to the evidence ledger with the bundle's manifest digest (FR7, FR8).

**Given** a bundle older than or equal to the active feed versions
**When** it is imported
**Then** it is refused with "This bundle is not newer than the active feeds", so intel never goes backwards silently.

**Given** air-gapped mode
**When** the freshness strip renders
**Then** it shows the bundle age alongside feed ages, and offers an "Import bundle" action to admins (UX-DR30).

## Boundaries & Constraints

**Always:**
- Trust: chart value `control-plane.feeds.bundle.trustedPublicKeys` (list of PEM public keys, default `[]`) → env `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`; a bad PEM stops startup with the reason. The key is the one whose fingerprint equals the signature's public-key hint (base64 SHA-256 of the DER); no match → rejected "signed by a key that this instance does not trust"; an empty list → every import rejected with the chart value named. Separate from `signing.previousPublicKeys` (checkpoints).
- Verification is Story 4.5's `verify` (architecture item 7), in one pass that writes each component file into the import's run folder while it hashes (DW-162), so the bytes activated are the bytes verified. Its errors tell "rejected" (the bundle) from "could not check" (cosign missing, timeout, I/O).
- API: `POST /api/v1/feed-bundles`, `x-armoury-role: admin`, body `application/octet-stream` (the tar), streamed to a run folder in the scratch dir, cap 8 GiB (413 `payload_too_large`). 201 `FeedBundleImport {manifest_digest, created_at, components[{name, version, outcome: activated|unchanged}]}`; 400 `bundle_rejected` (the reason); 409 `bundle_not_newer` ("This bundle is not newer than the active feeds", the older component in `details`); 409 `import_running` (one import at a time). A hand-written axum route takes over the generated one after RBAC and caller resolution; the generated stub never buffers the body.
- Not newer: compare each versioned component with the active one: `grype_db` by `built` against `Feeds::current()` (the folder on disk), `kev`/`epss` by `published` (same checksum = equal), `cve_list` by its final version. Refuse with 409 when any is older, or none is newer. An equal component is `unchanged` and not written. OSV is per record by `modified`, as online (a record never goes back). A `cve_list` delta whose `base` is not the active version is rejected (400, both versions named).
- Activation: stage the Grype DB (`grype db import` of the extracted archive into a staging cache, `grype db status` check), then one transaction: the Grype row, KEV, EPSS, CVE List (deltas in order, each its own version as online), OSV, a `feeds.bundle_imports` row and the ledger entry `feed.bundle.imported` (subject `feed_bundle:sha256:<manifest digest>`, payload: `created_at`, `created_by`, scope, each component's name, version and outcome; actor `user:<id>`). Each component also writes its online ledger entry. After commit, rename the Grype folder into place and prune (as `Feeds::update`). A known Grype version with the same checksum gets no new row.
- Online code is reused, not copied: split `feeds/update.rs` `import`/`record`, and make `enrichment/store.rs::activate` and `enrichment/records.rs::activate` take the caller's connection; extract one validated CVE baseline/delta reader and one validated OSV zip reader used by online updates, `bundle create` and the import (DW-161). Online behaviour does not change.
- Failure (rejected, or activation failed): nothing is written, the staging is removed, and each of the five feeds plus the bundle entry reports stale with the reason through the existing failure state (`Feeds::set_failure`, `Enrichment::set_check`). A success clears them. A not-newer refusal sets no failure.
- Posture: in air-gapped mode only, `provenance.freshness[]` has `feed: bundle`: `as_of` = the newest import's `created_at`, stale after the 7-day air-gapped limit or after a failed import (with `reason`). Re-evaluation needs no trigger: `Reeval::follow` picks up the new DB; enrichment joins at read time.
- Web: `bundle` words in `lib/posture/posture.ts`; `FreshnessStrip.svelte` gets an optional action link, shown on Home as "Import bundle" (to `/settings/sources`) only for an admin when the `bundle` item exists. `settings/sources/` (new route): admins get a file input and "Import"; while it runs the button is busy; the result lists each component and version, or the API reason. Other roles see no import control. Upload with `fetch` and the `File` as body. Copy in `lib/messages/sources.ts` (copy-guard list).
- Decided (unattended, recommended): `risk: 'high'` (signature trust and admin authorisation); the import also works in connected mode (API and Settings → Sources), only the strip item and action are air-gapped only; DW-157: the import records no OSV misses (architecture item 4 line); DW-160: the refusal stays and the chart README names the way out (a bundle without `--scope`); DW-86: after a Pod restart the Grype folder is gone, so the same bundle imports again (its Grype DB counts as newer); the README says so, and the volume claim stays open.

**Never:**
- No outbound request; no new River job (ponytail: the import runs inside the request; a job with status polling is the upgrade path); no upload progress bar.
- No partial activation; no change to the bundle format, `bundle create` or `bundle scope` behaviour.
- No key material, password or bundle content in logs; no Grype SQLite read.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| First import | air-gapped, no feeds, trusted key | 201, five components `activated`, posture `bundle` fresh | N/A |
| Newer bundle | B after A, newer Grype DB | 201; a re-evaluation run for B's DB with A's as previous | N/A |
| Same or older | A again, or older bundle after A | 409 `bundle_not_newer`, nothing written | no failure set |
| Tampered / partial / unsigned / untrusted | one changed byte, cut tar, no signature entry, other key | 400 `bundle_rejected` with reason; same DB, rows and folders | five feeds + bundle stale with reason |
| No trusted key | `trustedPublicKeys: []` | 400 naming the chart value | stale with reason |
| CVE base mismatch | delta base ≠ active version | 400 naming both | stale with reason |
| Analyst / auditor | any body | 403 | N/A |
| Too large | > 8 GiB | 413 | staging removed |
| Concurrent | second upload during an import | 409 `import_running` | N/A |

</frozen-after-approval>

## Code Map

- `control-plane/src/feeds/bundle/verify.rs:42 verify`, `:77 read_entries` -- add the one-pass extract variant and the error split; CLI `verify` output unchanged. `manifest.rs:14 NAMES,:22 Manifest,:42 Component`; `sources/mod.rs:40` file names.
- `control-plane/src/signing/key.rs:43 from_pem,:56 fingerprint (sha256:<hex>),:234 previous_from_env` -- reuse for the trust list; `signing/mod.rs:88 verify_blob`.
- `control-plane/src/feeds/update.rs:55 update,:97 import,:178 check_status,:196 record,:256 prune`; `feeds/mod.rs:103 set_failure,:121 current,:127 latest_two,:169 built`; `listing.rs:61 Candidate`.
- `control-plane/src/enrichment/{update.rs:55,store.rs:48 current,:60 activate,records.rs:73 cve_version,:89 osv_modified,:145 activate,mod.rs:171 set_check}`, `cve/run.rs:83 baseline,:150 delta`, `osv/run.rs:179 full,:233 write`; copies in `feeds/bundle/sources/records.rs:83 cve_baseline,:242 osv_full` (DW-161).
- `control-plane/src/reeval/mod.rs:61 follow` -- no change expected.
- `control-plane/src/posture/{mod.rs:105-175,freshness.rs:13,:22,:51}`; `api/openapi.yaml` `FreshnessFeed` enum (~:1949), error envelope (:1633), admin POST example (:939).
- `control-plane/src/httpapi/mod.rs:40 Api,:93 router,:108 guarded,:139 error_envelopes`; `auth/rbac.rs:238 authorize` needs the operation in `operations.json` (gen:api). `main.rs` is 489 lines: construct the importer in `feeds::bundle`, wire one line.
- New: `control-plane/src/feeds/bundle/import/` (`mod.rs` coordinator, `trust.rs`, `activate.rs`, `api.rs`), `control-plane/migrations/0028_feed_bundles.sql`.
- Chart: `charts/armoury/charts/control-plane/{values.yaml:59-63 feeds,templates/deployment.yaml:63}`, `charts/armoury/README.md` (air-gapped section); chart render tests in `charts/armoury/ci/`.
- Web: `web/src/lib/design/FreshnessStrip.svelte`, `web/src/lib/posture/posture.ts:196 freshnessItems`, `web/src/routes/(app)/+page.svelte:148`, `web/src/routes/(app)/settings/panels.ts`, `connections/clusters.ts` (call pattern), `connections/connections.ts:250 canManage`, `lib/messages/{catalogue.ts,copy-guard.ts:10}`.
- Tests: `control-plane/tests/blackbox/bundle/{sources.rs,archive.rs}` (bundles from stubs and a key pair), `blackbox/grype_listing.rs:81 publish`, `blackbox/mod.rs:87 air_gapped`; declare new files in `tests/database.rs`; e2e `web/e2e/airgap.spec.ts`.
- Docs: `_bmad-output/planning-artifacts/architecture.md` Offline feed bundles items 4 and 7; `AGENTS.md` layout.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `feeds/bundle/import/trust.rs`, chart values, deployment env, README -- trusted keys from the chart, key by hint, startup refusal.
- [ ] T2 `feeds/bundle/verify.rs` -- one-pass verify into a folder, digest of the manifest, rejected vs unchecked errors (DW-162).
- [ ] T3 `feeds/update.rs`, `enrichment/{store.rs,records.rs,cve/run.rs,osv/run.rs}`, `feeds/bundle/sources/records.rs` -- connection-taking activation, shared validated CVE and OSV readers (DW-161); existing tests stay green.
- [ ] T4 `migrations/0028_feed_bundles.sql`, `feeds/bundle/import/{mod.rs,activate.rs}` -- lock, not-newer rule, Grype staging, one transaction, ledger, rename, failure state.
- [ ] T5 `api/openapi.yaml`, `mise run gen:api`, `feeds/bundle/import/api.rs`, `httpapi/mod.rs`, `main.rs` -- streaming admin route, 8 GiB cap, error codes.
- [ ] T6 `posture/{mod.rs,freshness.rs}` -- `bundle` freshness entry in air-gapped mode.
- [ ] T7 web: `posture.ts`, `FreshnessStrip.svelte`, Home, `settings/sources/{+page.svelte,sources.ts}`, `messages/sources.ts` -- strip item and action, import page, unit tests.
- [ ] T8 tests: `tests/bundle_import.rs`, `tests/bundle_import_refusals.rs`, `tests/posture_bundle.rs`, unit tests, `web/e2e/airgap.spec.ts` -- the AC-to-test rows and the matrix.
- [ ] T9 `architecture.md` items 4 and 7, `charts/armoury/README.md`, `AGENTS.md` -- trust list, import, re-import after restart, DW-157 and DW-160 decisions.

**Acceptance tests (ATDD, change `rtrlrlwu`; red until Build; checklist `_bmad-output/test-artifacts/atdd-checklist-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md`):**
- `control-plane/tests/bundle_import.rs` `an_admin_import_activates_every_component_together` -- AC 1: 201 with each manifest component `activated`, the DB row and folder, the four snapshots, the records, one transaction (`xmin`) for the five online entries, `feed.bundle.imported` and the rows; the entry's subject, actor and payload; posture fresh.
- `bundle_import.rs` `a_newer_bundle_re_evaluates_and_is_in_the_ledger` -- AC 2: a `reeval.runs` row of the newer DB with the first as previous and the delta's selection; the newer KEV joins an open issue at read time; both imports in the ledger by manifest digest.
- `control-plane/tests/bundle_import_refusals.rs` `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing` -- AC 1: a changed byte, a cut tar, no signature entry and another key give 400 `bundle_rejected`, the same rows, entries and folders, no staging, the six freshness entries stale with the reason; the intact bundle then clears them.
- `bundle_import_refusals.rs` `a_bundle_not_newer_than_the_active_feeds_is_refused` -- AC 3: the same bundle and an older one give 409 `bundle_not_newer` with the exact message, `details` naming `grype_db`, nothing written, no failure set.
- `bundle_import_refusals.rs` `a_cve_list_delta_on_another_base_is_refused` -- AC 1 (matrix "CVE base mismatch"): 400 naming both versions, nothing written, stale with the reason.
- `bundle_import_refusals.rs` `only_an_admin_imports_one_bundle_at_a_time_within_the_cap` -- AC 1 (admin only, matrix): analyst and auditor 403, no session 401, 413 `payload_too_large` from the declared length with nothing staged, 409 `import_running` while an upload streams.
- `bundle_import_refusals.rs` `the_trusted_keys_come_from_the_chart_value` -- AC 1 (trust): no key rejects naming `control-plane.feeds.bundle.trustedPublicKeys`; a bad PEM stops the start naming `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`; the operator key then imports.
- `control-plane/tests/posture_bundle.rs` `air_gapped_posture_names_the_bundle_age` and the changed `posture.rs` empty-instance list -- AC 4: `bundle` stale without an age, then `as_of` = the bundle's `created_at`, stale after 8 days; none when connected.
- `mise-tasks/check/chart-bundle.test.mjs` -- AC 1 (trust): default no key, each key whole and in order in the env and apart from the checkpoint keys, the README row and the DW-160 and DW-86 paragraphs.
- `web/src/lib/posture/posture.test.ts` (bundle words), `web/src/routes/(app)/import-bundle.test.ts` ("Import bundle" for an admin only), `web/src/routes/(app)/settings/sources/sources.test.ts` (the `File` as body, the API reason, the admin-only control) -- AC 4 and AC 1 (UI); `web/e2e/airgap.spec.ts` (the air-gapped posture has `bundle`, Sources offers the import to an admin) -- AC 4.

**Open deferred work this story owns or touches:** DW-86 (re-import after restart covered; volume claim stays open), DW-141 (not touched), DW-156 (`create` proxy, not touched), DW-157 (settled by T9), DW-158 (the dev check imports a bundle made with the image's cosign), DW-160 (settled by T9), DW-161 (T3), DW-162 (T2), DW-166 (not touched). The close stage moves the untouched ones with a reason.

## AC-to-test

| AC | Planned test | Level | Result |
|----|--------------|-------|--------|
| 1 verify, all-together activation, admin only | `tests/bundle_import.rs::an_admin_import_activates_every_component_together`; `tests/bundle_import_refusals.rs::{only_an_admin_imports_one_bundle_at_a_time_within_the_cap, the_trusted_keys_come_from_the_chart_value}`; `mise-tasks/check/chart-bundle.test.mjs`; `settings/sources/sources.test.ts`; Build adds `httpapi/route_test.rs` (every operation by role) and `feeds/bundle/import/tests.rs::the_key_is_chosen_by_the_signature_hint` | database, chart, unit | red (ATDD): 404 for each import; chart 2 of 3 fail; web suite does not load |
| 1 rejected whole, stale with reason | `tests/bundle_import_refusals.rs::{a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing, a_cve_list_delta_on_another_base_is_refused}` | database | red (ATDD): 404 |
| 2 re-evaluation, re-join, ledger digest | `tests/bundle_import.rs::a_newer_bundle_re_evaluates_and_is_in_the_ledger` | database | red (ATDD): 404 |
| 3 not newer | `tests/bundle_import_refusals.rs::a_bundle_not_newer_than_the_active_feeds_is_refused` | database | red (ATDD): 404 |
| 4 bundle age and Import bundle | `tests/posture_bundle.rs::air_gapped_posture_names_the_bundle_age`; `tests/posture.rs::the_posture_counts_states_gaps_and_sources`; `web/src/lib/posture/posture.test.ts`; `web/src/routes/(app)/import-bundle.test.ts`; `web/e2e/airgap.spec.ts` | database, unit, e2e | red (ATDD): no `bundle` entry; e2e not run (air-gapped CI tier only) |

## Implementation Notes

## Spec Change Log

- 2026-12-17 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"; spec about 3,700 tokens, inside the 4,000 target). Risk `high`: the import makes a signature trust decision over the chart's public keys and adds an admin-only endpoint (story-lifecycle.md "High-risk stories"; flow.json does not list 4.6, and Story 4.5 took `high` on the same rule). So Build stops after the plan; the next step is `bmad-testarch-atdd` with this spec path.
- 2026-12-17 -- Unattended: decisions recorded under Always "Decided" (import in both modes, strip item air-gapped only; DW-157, DW-160 and DW-86 handling); each was the recommended or first-listed option.
- 2026-12-17 -- ATDD (`bmad-testarch-atdd`, change `rtrlrlwu` `test(story-4.6): add acceptance tests`): failing tests listed under the tasks; the checklist names the interfaces they fix. Unattended: Create mode, AI generation from the ACs and the matrix, sequential (one writer), real failing tests without `#[ignore]` (the team override). Unattended: where the spec gives no name, the tests fix one, and Build may correct a test with a reason here: `manifest_digest` = `sha256:<hex>` of `manifest.json` (subject `feed_bundle:` + it); the lock is taken before the body streams, into a run folder in `TMPDIR`; a declared length over 8 GiB gets 413 without the body; `feeds.bundle_imports.created_at` is the bundle's `created_at`; the `bundle` freshness entry comes last; the words "Offline update", "feed bundle" and "not imported yet"; `importBundle(file, fetch)` in `settings/sources/sources.ts`; the Home test is the new `import-bundle.test.ts`, not `home.test.ts` (that file is above 300 lines).
- 2026-12-17 -- ATDD support changes (no behaviour change): `tests/blackbox/http.rs` (the HTTP client moved out of `blackbox/mod.rs`, which reached 488 lines; a binary body, a head-only request and `Expect: 100-continue`), `reeval::fleet` split into `fleet_syft` and `enumerated`, `blackbox/bundle/{import,effects}.rs`. Without `Expect: 100-continue` a large upload met the 404 with a reset connection, so each import test sends its body only on `100 Continue`. `check:rust` and `check:test-rust` (419) pass; a database sample over the changed helpers (`reeval_runs`, `roles`, `connections`, `posture`): 9 of 10 pass, the one failure is the intended `bundle` entry in `posture.rs`.
- 2026-12-17 -- ATDD red evidence: `check:test-db` steps with a filter on the new tests: 8 of 8 fail on their criterion (`404` where 201, 400 or 403 is expected; `posture_bundle` on "no freshness entry bundle"); `posture::the_posture_counts_states_gaps_and_sources` fails on the added `bundle` entry. `chart-bundle.test.mjs`: 2 of 3 fail (no `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`, no README row). vitest: the posture and Home bundle tests fail, `sources.test.ts` does not load (`./+page.svelte` and `./sources` missing); TypeScript reports `'bundle'` outside `FreshnessFeed.feed` until `gen:api`. Dev deployment (`mise run dev` started for this stage, `/readyz` 200): `POST /api/v1/feed-bundles` answers 404 `not_found` as admin; the deployment is connected (`air_gapped: false`), so its posture correctly has no `bundle` entry; `/settings/sources` serves the SPA shell of the empty panel.
- 2026-12-17 -- ATDD Linear: story INF-55 is already In Progress (Build plan); the manifest has no separate ATDD item, so this stage made no Linear write. The drift gate (`linear_reconcile.py plan --check`) reports only `no-baseline` for stories 4.12 and 4.13, not this story.

## Review Triage Log

## Design Notes

- One transaction plus one rename after commit is the "one step": the online `update` uses the same order, so a crash between them leaves a recorded version without its folder, which the next import of the same bundle repairs.
- Key by hint, not "try each key": a wrong-key bundle then reads "not trusted", and a corrupt one keeps its own reason.

## Verification

**Commands:**
- `mise run check` -- expected: all steps pass.
- `mise run check:test-db` -- expected: the import, refusal and posture tests pass.
- `mise run e2e` -- expected: green, the air-gapped strip shows the bundle item.

**Manual checks:**
- On `mise run dev`: `armoury bundle create` in the control-plane Pod with the image's cosign, the public key trusted through the chart value, then import through Settings → Sources as admin and by `curl`; check posture, the ledger entry and a re-evaluation run; record them in the Change Log.
