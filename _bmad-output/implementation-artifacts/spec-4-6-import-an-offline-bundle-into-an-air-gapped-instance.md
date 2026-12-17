---
title: 'Story 4.6: Import an offline bundle into an air-gapped instance'
type: 'feature'
created: '2026-12-17'
status: 'in-progress'
baseline_commit: '31e9eb448c358ccfe1c3a52844bf3b47ada05643'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
code_review: 'passed'
test_review: 'changes-requested'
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
- [x] T1 `feeds/bundle/import/trust.rs`, chart values, deployment env, README -- trusted keys from the chart, key by hint, startup refusal.
- [x] T2 `feeds/bundle/verify.rs` -- one-pass verify into a folder, digest of the manifest, rejected vs unchecked errors (DW-162).
- [x] T3 `feeds/update.rs`, `enrichment/{store.rs,records.rs,cve/run.rs,osv/run.rs}`, `feeds/bundle/sources/records.rs` -- connection-taking activation, shared validated CVE and OSV readers (DW-161); existing tests stay green.
- [x] T4 `migrations/0028_feed_bundles.sql`, `feeds/bundle/import/{mod.rs,activate.rs}` -- lock, not-newer rule, Grype staging, one transaction, ledger, rename, failure state.
- [x] T5 `api/openapi.yaml`, `mise run gen:api`, `feeds/bundle/import/api.rs`, `httpapi/mod.rs`, `main.rs` -- streaming admin route, 8 GiB cap, error codes.
- [x] T6 `posture/{mod.rs,freshness.rs}` -- `bundle` freshness entry in air-gapped mode.
- [x] T7 web: `posture.ts`, `FreshnessStrip.svelte`, Home, `settings/sources/{+page.svelte,sources.ts}`, `messages/sources.ts` -- strip item and action, import page, unit tests.
- [x] T8 tests: `tests/bundle_import.rs`, `tests/bundle_import_refusals.rs`, `tests/posture_bundle.rs`, unit tests, `web/e2e/airgap.spec.ts` -- the AC-to-test rows and the matrix.
- [x] T9 `architecture.md` items 4 and 7, `charts/armoury/README.md`, `AGENTS.md` -- trust list, import, re-import after restart, DW-157 and DW-160 decisions.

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
| 1 verify, all-together activation, admin only | `tests/bundle_import.rs::an_admin_import_activates_every_component_together`; `tests/bundle_import_refusals.rs::only_an_admin_imports_one_bundle_at_a_time_within_the_cap` (with the 415 of another body type); `tests/bundle_import_trust.rs::the_trusted_keys_come_from_the_chart_value`; `mise-tasks/check/chart-bundle.test.mjs`; `settings/sources/sources.test.ts`; `httpapi/route_test.rs::every_route_admits_its_role_and_above_and_refuses_every_other_caller`; `feeds/bundle/import/tests.rs::the_key_is_chosen_by_the_signature_hint`; DW-86 and AC 3 after a restart: `tests/bundle_import.rs::after_the_grype_folder_is_gone_the_same_bundle_imports_again_but_an_older_one_does_not` | database, chart, unit | green: database 9/9 (8 in one filtered run; `posture_bundle` alone after a read timeout under load, DW-174), chart 3/3, web and Rust unit in `mise run check` |
| 1 rejected whole, stale with reason | `tests/bundle_import_refusals.rs::{a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing (with a Grype refusal after verification and a changed manifest that only cosign refuses), a_cve_list_delta_on_another_base_is_refused}` | database | green |
| 2 re-evaluation, re-join, ledger digest | `tests/bundle_import.rs::a_newer_bundle_re_evaluates_and_is_in_the_ledger` | database | green |
| 3 not newer | `tests/bundle_import_refusals.rs::a_bundle_not_newer_than_the_active_feeds_is_refused` (`details.older` names `grype_db`); `feeds/bundle/import/tests.rs::{a_kev_or_epss_document_is_older_only_when_published_before_the_active_one, an_osv_record_never_goes_back, without_a_db_folder_only_the_newest_recorded_db_comes_back}` | database | green |
| 4 bundle age and Import bundle | `tests/posture_bundle.rs::air_gapped_posture_names_the_bundle_age`; `tests/posture.rs::the_posture_counts_states_gaps_and_sources`; `web/src/lib/posture/posture.test.ts`; `web/src/routes/(app)/import-bundle.test.ts`; `web/e2e/airgap.spec.ts` | database, unit, e2e | green: database and unit; `airgap.spec.ts` runs only in the CI air-gapped tier (not run locally) |

TEA test review (2026-12-17): every named test exists and runs, but rows 1, 3 and 4 claim more than their tests hold: the import's checksum check and the key choice among several keys (row 1, TR1, TR4, TR6), the "any older" refusal (row 3, TR2), the newest import's age and the action on a stale bundle (row 4, TR3, TR5). Build updates the rows with the fixes.

## Implementation Notes

## Spec Change Log

- 2026-12-17 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue"; spec about 3,700 tokens, inside the 4,000 target). Risk `high`: the import makes a signature trust decision over the chart's public keys and adds an admin-only endpoint (story-lifecycle.md "High-risk stories"; flow.json does not list 4.6, and Story 4.5 took `high` on the same rule). So Build stops after the plan; the next step is `bmad-testarch-atdd` with this spec path.
- 2026-12-17 -- Unattended: decisions recorded under Always "Decided" (import in both modes, strip item air-gapped only; DW-157, DW-160 and DW-86 handling); each was the recommended or first-listed option.
- 2026-12-17 -- ATDD (`bmad-testarch-atdd`, change `rtrlrlwu` `test(story-4.6): add acceptance tests`): failing tests listed under the tasks; the checklist names the interfaces they fix. Unattended: Create mode, AI generation from the ACs and the matrix, sequential (one writer), real failing tests without `#[ignore]` (the team override). Unattended: where the spec gives no name, the tests fix one, and Build may correct a test with a reason here: `manifest_digest` = `sha256:<hex>` of `manifest.json` (subject `feed_bundle:` + it); the lock is taken before the body streams, into a run folder in `TMPDIR`; a declared length over 8 GiB gets 413 without the body; `feeds.bundle_imports.created_at` is the bundle's `created_at`; the `bundle` freshness entry comes last; the words "Offline update", "feed bundle" and "not imported yet"; `importBundle(file, fetch)` in `settings/sources/sources.ts`; the Home test is the new `import-bundle.test.ts`, not `home.test.ts` (that file is above 300 lines).
- 2026-12-17 -- ATDD support changes (no behaviour change): `tests/blackbox/http.rs` (the HTTP client moved out of `blackbox/mod.rs`, which reached 488 lines; a binary body, a head-only request and `Expect: 100-continue`), `reeval::fleet` split into `fleet_syft` and `enumerated`, `blackbox/bundle/{import,effects}.rs`. Without `Expect: 100-continue` a large upload met the 404 with a reset connection, so each import test sends its body only on `100 Continue`. `check:rust` and `check:test-rust` (419) pass; a database sample over the changed helpers (`reeval_runs`, `roles`, `connections`, `posture`): 9 of 10 pass, the one failure is the intended `bundle` entry in `posture.rs`.
- 2026-12-17 -- ATDD red evidence: `check:test-db` steps with a filter on the new tests: 8 of 8 fail on their criterion (`404` where 201, 400 or 403 is expected; `posture_bundle` on "no freshness entry bundle"); `posture::the_posture_counts_states_gaps_and_sources` fails on the added `bundle` entry. `chart-bundle.test.mjs`: 2 of 3 fail (no `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`, no README row). vitest: the posture and Home bundle tests fail, `sources.test.ts` does not load (`./+page.svelte` and `./sources` missing); TypeScript reports `'bundle'` outside `FreshnessFeed.feed` until `gen:api`. Dev deployment (`mise run dev` started for this stage, `/readyz` 200): `POST /api/v1/feed-bundles` answers 404 `not_found` as admin; the deployment is connected (`air_gapped: false`), so its posture correctly has no `bundle` entry; `/settings/sources` serves the SPA shell of the empty panel.
- 2026-12-17 -- ATDD Linear: story INF-55 is already In Progress (Build plan); the manifest has no separate ATDD item, so this stage made no Linear write. The drift gate (`linear_reconcile.py plan --check`) reports only `no-baseline` for stories 4.12 and 4.13, not this story.

- 2026-12-17 -- Build: two implementation subagents stopped on a network error (`getaddrinfo ENOTFOUND api.anthropic.com`) after T1-T6 and the OpenAPI change; Build finished T1 (chart), T7 and T9 directly in the same change. Unattended: continue in this session rather than wait for the network.
- 2026-12-17 -- Build test corrections: `settings/sources/sources.test.ts` resolves the request path against `http://localhost` in its fake fetch, because Node's `Request` refuses the relative path that every web call uses; `surfaces.test.ts` counts the new Sources page (13 pages) with the admin's file input and Import. `bundle_import_refusals.rs` waits for the start's checkpoint (`checkpoints::started`), whose signing folder is in the same scratch dir; the import helpers wait up to 600 s for an answer (a 100,000-record CVE baseline through the port-forward).
- 2026-12-17 -- Build environment: `check:workflows` needs `MISE_SHELLCHECK_VERSION=0.12.0` on this host (the global `shellcheck` shim has no version; the repository does not pin shellcheck). No repository change.
- 2026-12-17 -- Build review patches (Review Triage Log rows 1-12): `evidence::Deferred` holds the import's ledger entries until its bulk writes are done (online activation passes `None`, no behaviour change); the Grype DB is compared with the current folder only; the import runs in its own task; the declared-length 413 drains through `refuse`; README and `values.yaml` name the scratch space and the proxy limits; Sources refreshes the posture after any outcome; two database tests added (DW-86 re-import, Grype refusal after verification); `e2e/routes.ts` drops `sources` from the `[panel]` samples (it has its own page now).
- 2026-12-17 -- Build verification: `mise run check` passed every step (424 Rust tests, 575 web tests, chart, api; `MISE_SHELLCHECK_VERSION=0.12.0` on this host). Filtered `check:test-db` on the final code: 8 of the 9 bundle and posture tests passed in one run; `posture_bundle` failed with a 30 s read timeout while the eight other import tests ran, then passed alone (DW-174). `posture::the_posture_counts_states_gaps_and_sources` passed alone (it failed once by 36 s against its 30 s window while `check:fast` ran beside it).
- 2026-12-17 -- Dev deployment (`mise run dev`, then `mise run dev:migrate` for migration 0028; `/readyz` 200): as admin, `POST /api/v1/feed-bundles` answered 400 `bundle_rejected` "this instance trusts no bundle key: add the operator's public key to control-plane.feeds.bundle.trustedPublicKeys" (dev trusts no key); without a session 401; the connected posture had no `bundle` entry and marked the five feeds stale with that reason; `/settings/sources` answered 200. Not run on dev: an import with a trusted key (it needs a chart value change on the dev deployment); the database tests run that path with the real binary and cosign.
- 2026-12-17 -- Dev e2e: `mise run e2e` failed 9, 8 and 8 of 55 specs in three runs, each at a 5 s render bound or a 30 s sign-in hook, while every request through the Okteto port-forward took 0.3 to 0.8 s and the sign-in page rendered after 16 s with no page error (DW-102, progress added). 28 specs passed each time. Not a pass: the close stage runs `mise run e2e` again, and `airgap.spec.ts` (AC 4) runs only in the CI air-gapped tier.
- 2026-12-17 -- Linear: INF-55 moved to In Review (confirmed) with its activity note (`BMAD-NOTE ...:in-review:build-szrmvkzy`). Tasks T1-T9 stay `pending` in the manifest: the plan stage's create failed on the workspace's free issue limit, and Reconcile publishes them. Next: `bmad-code-review` in a fresh session (high risk).
- 2026-12-17 -- Code Review (fresh session, change `snwzymxq`). Unattended: the review diff (`a7b127ee` to `szrmvkzy`, 5,272 lines without the generated files, `operations.json`, `schema.d.ts` and the Linear manifest) ran whole, not in chunks, because the loop schedules one review stage; "Apply every patch" (option 1) for the 9 patches; the 4 deferrals go to DW-158, DW-173, DW-175 and DW-176. The review model answered 429, so the stage ran on `anthropic/claude-opus-5-5` (loop fallback). Findings under "Review Findings".
- 2026-12-17 -- Code Review test changes: `the_same_bundle_imports_again_after_its_grype_folder_is_gone` is now `after_the_grype_folder_is_gone_the_same_bundle_imports_again_but_an_older_one_does_not` (it adds the AC 3 restart case); `the_trusted_keys_come_from_the_chart_value` moved to `tests/bundle_import_trust.rs` (no change), so that `bundle_import_refusals.rs` stays under 300 lines; the rights test also checks the 415. The Grype rule now also reads the newest recorded version when no folder exists; the spec rule (the folder on disk) still decides when a folder exists.
- 2026-12-17 -- Code Review verification: filtered `check:test-db` (`bundle_import`, `bundle_import_refusals`, `bundle_import_trust`, `posture_bundle`) 9 of 9 passed in one run (475 s); `cargo test feeds::bundle::import` 8 of 8; `cargo clippy --all-targets` clean. Dev deployment (`mise run dev` restarted for this stage, the Pod rebuilt from this change, `/readyz` 200): as admin, `POST /api/v1/feed-bundles` with `text/plain` and with no type answered 415 `unsupported_media_type`; with `application/octet-stream` 400 `bundle_rejected` "this instance trusts no bundle key ..."; no session 401; the connected posture marked the feeds stale with that reason; `/settings/sources` 200. Not run on dev: a trusted-key import (DW-158).
- 2026-12-17 -- Code Review gate and verdict: `mise run check` passed every step after the last patch (`check: all steps passed`, `MISE_SHELLCHECK_VERSION=0.12.0` on this host). Linear drift gate (`linear_reconcile.py plan --check`): only `no-baseline` for stories 4.12 and 4.13, nothing for this story; no Linear write (a passed review keeps INF-55 In Review). Verdict `code_review: 'passed'`: no required finding is open; sprint status stays `review`. Next: the TEA test review.
- 2026-12-17 -- TEA test review (unattended run, BMAD loop stage `test-review`, fresh session) in the new change `wwmuoxnr` (`docs(story-4.6): record the TEA test review`). Reviewed tip `snwzymxq` (`42bbee951d93`), story range from `a7b127ee`. Four read-only reviewers (determinism and isolation, maintainability and performance, AC 1 and 3, AC 2 and 4); the review model `anthropic/claude-fable-5-2` answered 429 on all four, so they ran on the session model. Result: 79/100 (C, Request Changes), registry 0 CRITICAL, 1 HIGH, 5 MEDIUM, 3 LOW. Mutation runs in a copy (`/tmp/armoury-mut46`, own target folder, removed): 15 Rust mutations and 6 web mutations stay green, two controls (K1, W6) fail a test. Verdict `test_review: 'changes-requested'`, status `in-progress`: TR1 (high) and TR2 to TR6 (medium) are open, with nine low items. No product defect was found. Report: `_bmad-output/test-artifacts/test-reviews/test-review-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md`.
- 2026-12-17 -- TEA test review, runs: with the session's database Pod `armoury-test-db-tea46` (deleted by name), the 9 bundle and posture database tests and `posture::the_posture_counts_states_gaps_and_sources` 10 of 10 (433 s) on the unchanged copy; the 13-mutation batch 10 of 10 and 51 of 51 unit tests green; R1, R2 and R3 alone green; K1 fails the tampered test. Web: `vitest run src/routes/(app) src/lib/posture src/lib/design` 233 tests, W1 to W5 and W7 green, W6 fails 2. Not run: the full `mise run check` and `check:test-db` (the Code Review's runs of record on this tree), `check:codeql` and `mise run e2e` (close stage).
- 2026-12-17 -- TEA test review, dev (`mise run dev` started for this stage, `/readyz` 200): the Pod's `import/api.rs`, `import/plan.rs`, `verify.rs` and `posture/store.rs` equal the workstation's by SHA-256; `armoury` started at 20:50:04 UTC. As admin, `POST /api/v1/feed-bundles`: random bytes as `application/octet-stream` 400 `bundle_rejected` "this instance trusts no bundle key ..."; no Content-Type 415; `text/plain` 415; no session 401; a declared 9 GiB 413 `payload_too_large`. The connected posture then marked the five feeds stale with that reason and had no `bundle` entry; `/settings/sources` 200. Not run on dev: a trusted-key import (DW-158).
- 2026-12-17 -- Unattended: mode Create (the first option of the workflow menu); review scope: the story's test files at `snwzymxq`. The registry HIGH row (H2, the UTC date in `newer_db_only`) is triaged low for the team verdict (TR14): it can only fail by reading, as Story 4.5's H2. No finding needs a product decision, so no deferred entry was added. Build fixes TR1 to TR6, and the low items where the change is small, as ordinary test changes; a product change only where a new test shows a defect. Then the test review runs again.
- 2026-12-17 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13, nothing for this story; INF-55 moved from In Review to In Progress (confirmed) with its activity note (comment `57350525`, marker `in-progress:test-review-wwmuoxnr`), saved in the manifest. The T1-T9 task issues stay `pending` for Reconcile. Sprint status stays `review`. No push.

## Review Triage Log

Layers: Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor. Unattended: the review model `anthropic/claude-fable-5-2` answered 429 (rate limit) on two launches, so the layers ran on the session model (team policy fallback).

| # | Layer | Finding | Verdict | Route | Evidence / action |
|---|-------|---------|---------|-------|-------------------|
| 1 | blind, edge | The ledger chain lock (`pg_advisory_xact_lock` in `evidence.append`) holds from KEV's entry through the EPSS, CVE and OSV bulk loads | medium | patch | Real: KEV appended first in one transaction. Fixed: `evidence::Deferred`; `store::activate`, `records::activate`, `osv::activate` take `Option<&mut Deferred>` (online passes `None`), the import appends every held entry after the bulk writes |
| 2 | auditor | An older Grype DB whose folder is still kept as the previous one counts as `unchanged`, so a bundle with it can be accepted | medium | patch | Real: `plan.rs` `present` shortcut. Fixed: always `order(built, current)`; the not-newer test now asserts `details.older` holds `grype_db` |
| 3 | auditor | The not-newer test passes whether `grype_db` is older or unchanged | medium | patch | Same root as 2; assertion tightened |
| 4 | blind, edge | A client or proxy that stops waiting cancels the in-request import halfway (no failure recorded) | medium | patch | Real: hyper drops the handler future. Fixed: the import runs in a `tokio::spawn` task that owns the lock and run folder |
| 5 | blind, edge, gap, auditor | The 413 for a declared length over the cap skips `refuse`, so a browser may get a reset (DW-52) | low | patch | Real for the declared path; now `refuse(request, too_large())`. The over-cap stream path has consumed the body and stays as is |
| 6 | blind, edge | `/tmp` sizing for an import is not documented | medium | patch | README step 5 and the `scratchSizeLimit` comment name about twice the bundle size |
| 7 | blind | The README omits proxy body-size and read-timeout settings | low | patch | One README sentence (ingress-nginx annotations); the import finishes when the proxy stops waiting |
| 8 | gap, auditor | DW-86 re-import after the Grype folder is gone, and a mixed `activated`/`unchanged` answer, are untested | medium | patch | Added `bundle_import.rs::the_same_bundle_imports_again_after_its_grype_folder_is_gone` |
| 9 | gap, auditor | No test of a refusal after verification (Grype refuses the DB): 400 vs 500, staging removed | medium | patch | Added the `grype.fail_import` case to `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing` (400 `bundle_rejected`, same state, stale with `grype_db`) |
| 10 | blind, edge | Sources page refreshes the posture only on success | low | patch | `onSettled` invalidates `postureKey` |
| 11 | blind | `sources.chooseFile` is unused copy | low | patch | Removed |
| 12 | auditor | The result list of the Sources page has no test | low | patch | `componentLine` unit test in `sources.test.ts`; a pending-state render needs a browser test environment (rejected part) |
| 13 | edge, auditor | A rename failure after the commit answers 500 and marks every feed stale though the import committed | low | reject | Same-filesystem rename into a missing version folder; only a connected-mode race with the same version could fail it. The Design Note: the next import of the same bundle repairs it |
| 14 | blind, edge | `mark()` overwrites online failure states in connected mode | low | reject | The spec rule ("each of the five feeds ... a success clears them"); connected-mode import is the secondary path |
| 15 | edge | Connected mode: an online update between plan and commit can be overwritten by older bundle data | low | reject | Needs an online update to commit inside an import's minutes in connected mode (6 h interval) |
| 16 | edge | Every planned `Newer` component could return None and commit an empty import | low | reject | Planned newer means a newer `published` than the active snapshot; a conflict needs the same version and checksum stored, which the plan already calls equal |
| 17 | edge | An unsigned tar with `a` then `a/b` gives 500 not 400 | low | reject | Hostile malformed input still writes nothing and is refused; only the status differs |
| 18 | blind | Sync file writes per upload chunk on the async worker | low | reject | Intentional `ponytail:` shortcut in `api.rs`; chunks are small, local emptyDir |
| 19 | blind | KEV/EPSS manifest `published` is not compared with the document | low | reject | `bundle create` writes the document's own time; only a hand-made signed manifest could differ |
| 20 | blind | Component ledger entries do not name the bundle | low | reject | Spec design: each writes its online entry; `feed.bundle.imported` names every component and version in the same transaction |
| 21 | blind | 409 `details` not shown on the Sources page | low | reject | The spec asks for the API reason, which is shown |
| 22 | blind | Fragile error classification (`ErrorKind::Other`, any Grype exit = 400, `created_at` parsed after commit) | false / low | reject | `created_at` is validated by the manifest rules before activation; the other two are unlikely and need new error types |
| 23 | auditor | AC-to-test results and the manual dev check are not recorded | low | patch | Recorded below after the final runs |

### Review Findings

Code Review (`bmad-code-review`, fresh session, 2026-12-17; change `snwzymxq` `fix(story-4.6): address review findings`). Range: `a7b127ee` (parent of the plan change) to the implementation change `szrmvkzy` (plan, ATDD, implementation), generated files left out of the reviewed diff. Layers: Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor; no layer failed. 9 `patch` (all applied), 4 `defer`, 12 rejected.

- [x] [Review][Patch] The import's cosign check had no test: dropping `verify_blob` in `verify_into` failed no test (every broken case fails before cosign) [control-plane/src/feeds/bundle/verify.rs:104] — high. Fixed: case "a changed manifest" (the trusted key's hint over changed manifest bytes) in `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing`: 400 `bundle_rejected` "does not verify", nothing written, stale with the reason.
- [x] [Review][Patch] After a Pod restart (no DB folder) any Grype DB counted as newer, so a bundle whose only change is an older DB activated it (AC 3) [control-plane/src/feeds/bundle/import/plan.rs:38] — medium. Fixed: without a folder, the DB is compared with the newest recorded version; the same version still comes back (DW-86). Unit test `without_a_db_folder_only_the_newest_recorded_db_comes_back`; the DW-86 database test, renamed `after_the_grype_folder_is_gone_the_same_bundle_imports_again_but_an_older_one_does_not`, imports a DB-only newer bundle, empties the folder and gets 409 with `details.older == ["grype_db"]`.
- [x] [Review][Patch] The KEV and EPSS not-newer rule had no test (every refusal test is decided by the Grype DB) [control-plane/src/feeds/bundle/import/plan.rs:92] — medium. Fixed: the rule is `plan::document_change`, with the unit test `a_kev_or_epss_document_is_older_only_when_published_before_the_active_one`.
- [x] [Review][Patch] The streaming route took any `Content-Type`, so a form from another page of the same site could start an import with an admin's cookie (the JSON routes rely on 415 for this) [control-plane/src/feeds/bundle/import/api.rs:48] — medium. Fixed: 415 `unsupported_media_type` unless `application/octet-stream`, before the lock; `openapi.yaml` lists 415; tested in `only_an_admin_imports_one_bundle_at_a_time_within_the_cap`.
- [x] [Review][Patch] An upload that stops sending without closing held the one import slot until a restart [control-plane/src/feeds/bundle/import/api.rs:183] — medium. Fixed: each chunk must arrive within 5 minutes, else `Received::Cut`; unit test `an_upload_that_stops_sending_is_cut`.
- [x] [Review][Patch] "An OSV record never goes back" had no test (`>` to `!=` failed nothing) [control-plane/src/feeds/bundle/import/plan.rs:62] — low. Fixed: `plan::goes_forward` and the unit test `an_osv_record_never_goes_back`.
- [x] [Review][Patch] A panic in the import task answered 500 without a stale reason [control-plane/src/feeds/bundle/import/api.rs:107] — low. Fixed: it marks every feed stale ("the import stopped unexpectedly").
- [x] [Review][Patch] `feeds::update::record` returned a `bool` that no caller used [control-plane/src/feeds/update.rs:210] — low. Fixed: back to `()`.
- [x] [Review][Patch] The OpenAPI 400 text said that every 400 marks the feeds stale; a cut upload does not [api/openapi.yaml:1033] — low. Fixed: only a rejected bundle does.
- [x] [Review][Defer] A browser loses the 409 or 413 answer to a large upload (`refuse` drains 64 KiB, no `Expect: 100-continue`), and the page does not say that an import can still finish after a lost answer [control-plane/src/feeds/bundle/import/api.rs:66] — deferred: DW-175 (low).
- [x] [Review][Defer] No test of an over-cap body without `Content-Length`, a cut upload, or a client that disconnects during the import [control-plane/tests/bundle_import_refusals.rs] — deferred: DW-176 (low).
- [x] [Review][Defer] No trusted-key import, `bundle create` or `verify` ran in the built image (spec manual check, DW-158) [_bmad-output/implementation-artifacts/deferred-work.md DW-158] — deferred: DW-158 progress note; the close stage settles it or moves it with a reason.
- [x] [Review][Defer] The Build changed the `AGENTS.md` layout without a separate agreement [AGENTS.md] — deferred: DW-173 (agent-context file, Daniel's call).

Rejected:
- `false`: `Deferred` needs `#[must_use]` — callers pass it by `&mut`, so the attribute would not warn on a forgotten `append_all`.
- `false`: `PublicKey::hint` falls back to an empty hint — `from_pem` always builds the fingerprint from the DER, so the fallback cannot run.
- `false`: `model()` can fail after the commit — `Manifest` rules parse `created_at` (`manifest.rs:87`) before activation.
- `low`: the spec says `status: 'done'` and the owned DW entries are still open — the fix edits the spec; the close stage resolves the owned entries.
- `low`: a rename failure after the commit answers 500 (Build row 13) — same-filesystem rename into a new folder; the next import of the same bundle repairs it.
- `low`: an unsigned tar with an entry `trusted.pub/x` or `manifest.json/x` answers 500, not 400 (Build row 17 class) — hostile input still writes nothing.
- `low`: a local read error in a CVE or OSV producer answers 400 `bundle_rejected` — needs a disk fault; the fix adds a new error mapping.
- `low`: a 2xx answer without JSON leaves the page blank — no proxy answers 2xx for a POST that it did not forward.
- `low`: `bundle create` (full OSV mode) keeps a digest per record — the same reader as online `full`, about 32 bytes per record.
- `low`: `read_delta` keeps the delta records for `bundle create` — a daily delta is small.
- `low`: a Grype DB with the active version but another archive checksum is `unchanged` — only a bundle signed by a trusted key can carry it; the fix adds a query.
- `low`: `activate.rs` (403) and `verify.rs` (405) are over 300 lines — `check/lob` warns only; both are under 500.

### Test Review Findings

TEA test review (fresh session, unattended, 2026-12-17, change `wwmuoxnr`) of the story's tests in the range `a7b127ee` to `snwzymxq` (`42bbee951d93`); report `_bmad-output/test-artifacts/test-reviews/test-review-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md` (79/100, C, Request Changes). Every test that the `## AC-to-test` table names exists under its exact name and a runner reaches it. "Proven" means a mutation run in a copy of the repository: with the product change, every test of the story stays green (the report lists each run by its ID). No product defect was found. One high and five medium findings are open, so Build fixes them as ordinary test changes.

- [ ] [TestReview][Fix] TR1 (high; AC 1 "every component checksum ... is validated") The import's own file check has no test. Proven: `verify.rs:158` `Manifest::parse(&read.manifest)` in place of `checked_manifest(&read)` (no size, SHA-256 or tar-time check) keeps every test green (R1). The changed byte is in the Grype archive, which the fake Grype refuses on its own, and the broken cases accept any non-empty reason. Fix: change a byte of the KEV entry instead, and assert the reason `<entry path>: its size or SHA-256 is not the manifest's`; give the cut tar and the unsigned case their own reason fragments [control-plane/tests/blackbox/bundle/import.rs:240; control-plane/tests/bundle_import_refusals.rs:59]
- [ ] [TestReview][Fix] TR2 (medium; AC 3, Always "Refuse with 409 when any is older") Proven: deleting `plan.rs:59-61` keeps every test green (R2); the older bundle reaches 409 through "none newer". Fix: a bundle with a newer DB and an older KEV gives 409 `bundle_not_newer`, `details.older == ["kev"]` and writes nothing (or a pure decision function with a unit test of both paths) [control-plane/src/feeds/bundle/import/plan.rs:59; control-plane/tests/bundle_import_refusals.rs:138]
- [ ] [TestReview][Fix] TR3 (medium; AC 4, Always "`as_of` = the newest import's `created_at`") Proven: `max(created_at)` to `min(created_at)` keeps every test green (R3). Fix: in `a_newer_bundle_re_evaluates_and_is_in_the_ledger`, after the second import, assert the bundle `as_of` equals the newer manifest's `created_at` and differs from the first one's [control-plane/src/posture/store.rs:166; control-plane/tests/bundle_import.rs:155]
- [ ] [TestReview][Fix] TR4 (medium; AC 1 trusted keys, Always "the key is the one whose fingerprint equals the signature's hint") Proven: `.iter().take(1).find(...)` keeps every test green (T3); every test trusts one key. Fix: in `the_key_is_chosen_by_the_signature_hint`, parse another P-256 key and then `PUBLIC`, and assert that `by_hint` gives `PUBLIC` [control-plane/src/feeds/bundle/import/trust.rs:43; control-plane/src/feeds/bundle/import/tests.rs:16]
- [ ] [TestReview][Fix] TR5 (medium; AC 4, UX-DR30 "Import bundle" for admins) Proven: `hasBundle` only for a bundle that is not stale (W1), and Home's `canManage(role)` replaced by `role !== 'auditor'` (W5), each keep every web test green. Fix: in `import-bundle.test.ts`, an admin with a stale bundle entry (with a reason) still gets the link, and an analyst gets none [web/src/lib/posture/posture.ts:198; web/src/routes/(app)/import-bundle.test.ts:6]
- [ ] [TestReview][Fix] TR6 (medium; AC 1 "the reason is shown", Always "the result lists each component and version, or the API reason") Proven: `{#if false}` for the error (W2), `words.activated` for every outcome (W4) and `components.slice(0, 1)` (W7) each keep every web test green. Fix: move the result and error block of the Sources page into a small component with `imported` and `error` props, and render it in `sources.test.ts` with `IMPORTED` (five lines, `cve_list` unchanged) and with an `ApiError` (its message in `role="alert"`) [web/src/routes/(app)/settings/sources/+page.svelte:54; sources.test.ts]
- [ ] [TestReview][Fix] TR7 (low; AC 1 "schema is validated") Proven green: both `same_version` checks deleted (S), the delta file-name and final-version checks disabled (C1, C2). Fix: unit tests of `cve_list::documents` and `same_version` with a wrong file name, a short delta list and another document version [control-plane/src/feeds/bundle/import/activate.rs:87, :98; cve_list.rs:70, :89]
- [ ] [TestReview][Fix] TR8 (low; Always "Failure (rejected, or activation failed) ... reports stale") Proven: a `Refusal::Failed` that marks nothing keeps every test green (R5). Fix: extract the outcome-to-mark mapping of `Importer::import` and unit-test it, or one database case with a fault after verification [control-plane/src/feeds/bundle/import/mod.rs:139]
- [ ] [TestReview][Fix] TR9 (low; AC 2 ledger payload) Proven green: payload outcomes all `activated` (P4), KEV and EPSS outcomes swapped (P5), `imported_by` bound to a constant (P12). Fix: in the DW-86 test, compare the newest `feed.bundle.imported` payload `components` with the mixed answer; read `imported_by` in the first test [control-plane/src/feeds/bundle/import/activate.rs:150, :243, :256]
- [ ] [TestReview][Fix] TR10 (low) Proven: `is_none_or` (no Content-Type accepted) keeps every test green (R6); dev answers 415 correctly. Fix: a case without a Content-Type header in the rights loop [control-plane/src/feeds/bundle/import/api.rs:203; control-plane/tests/bundle_import_refusals.rs:216]
- [ ] [TestReview][Fix] TR11 (low) Proven green: `keys.any()` deleted (R7), `details.unchanged` always empty (R8). Fix: assert "trusts no bundle key" in `bundle_import_trust.rs:32`; assert `details == {"older": [], "unchanged": [all five]}` for the same bundle [control-plane/tests/bundle_import_refusals.rs:121]
- [ ] [TestReview][Fix] TR12 (low) Proven: the bundle `as_of` dropped while a failure is set keeps every test green (F6). Fix: assert `failed.as_of` in `a_bundle_is_stale_before_an_import_after_a_failure_or_7_days` [control-plane/src/posture/freshness.rs:219]
- [ ] [TestReview][Fix] TR13 (low) Proven: `onSettled` to `onSuccess` keeps every test green (W3). Fix: a named `onSettled` from `sources.ts` with a unit test that it invalidates `postureKey`, or accept with a reason [web/src/routes/(app)/settings/sources/+page.svelte:20]
- [ ] [TestReview][Fix] TR14 (low; registry H2) `newer_db_only()` runs `bundle create` after two imports; `create` reads today's UTC date and the stub has only yesterday's baseline, so the test fails by reading across UTC midnight (false failure only). Fix: make the bundle right after `imports.first()` [control-plane/tests/bundle_import.rs:235]
- [ ] [TestReview][Fix] TR15 (low) The tampered test compares the whole scratch dir without `checkpoints::started`; `freshness()` turns a missing `provenance.freshness` into `[]`, so `posture_bundle.rs:60` passes on a broken answer. Fix: `checkpoints::started` in `imported_first`; `.ok_or("no freshness")?` [control-plane/tests/bundle_import_refusals.rs:30; control-plane/tests/blackbox/bundle/effects.rs:45]
- [ ] [TestReview][Note] TR16 Registry structure rows, optional: M3 `bundle_import_refusals.rs:200` (roles, media type, cap and lock in one test); M2 `["activated"; 5]` ten times and `imported_first` repeated in `bundle_import.rs:207`; M4 `sources.test.ts` and `chart-bundle.test.mjs` without `describe`; L1 `airgap.spec.ts:188` (`getByLabel('Bundle file')`); L6 `bundle_import_refusals.rs:116` and `blackbox/bundle/import.rs:109-120`. Cost: `posture_bundle` could insert a `feeds.bundle_imports` row instead of a real import.

Rejected: "the negative Import check in `sources.test.ts:81` cannot see past the Svelte comment": an Import button for every role (W6) fails that test.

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
