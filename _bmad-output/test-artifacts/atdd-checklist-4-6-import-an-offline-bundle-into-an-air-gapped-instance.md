---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-17'
storyId: '4.6'
storyKey: 4-6-import-an-offline-bundle-into-an-air-gapped-instance
storyFile: _bmad-output/implementation-artifacts/spec-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md
change: rtrlrlwu (test(story-4.6): add acceptance tests; the tests, their helpers, this checklist and the spec records)
detectedStack: fullstack (Rust control plane, PostgreSQL, Helm chart, SvelteKit)
generationMode: AI generation from the spec ACs and its I/O matrix (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/bundle_import.rs
  - control-plane/tests/bundle_import_refusals.rs
  - control-plane/tests/posture_bundle.rs
  - control-plane/tests/posture.rs (the empty air-gapped freshness list gets `bundle`)
  - mise-tasks/check/chart-bundle.test.mjs
  - web/src/lib/posture/posture.test.ts (one new test)
  - web/src/routes/(app)/import-bundle.test.ts
  - web/src/routes/(app)/settings/sources/sources.test.ts
  - web/e2e/airgap.spec.ts (one new test)
supportFiles:
  - control-plane/tests/blackbox/bundle/import.rs (the first and newer bundles from the Story 4.5 stubs, another key, the broken forms, the trusted-key setting, the import call, `assert_imported`)
  - control-plane/tests/blackbox/bundle/effects.rs (the written feed state, the freshness entries and their reasons, the KEV join of an issue)
  - control-plane/tests/blackbox/http.rs (moved out of blackbox/mod.rs; a binary body, a head-only request, `Expect: 100-continue`)
  - control-plane/tests/blackbox/reeval.rs (`fleet` split into `fleet_syft` and `enumerated`)
  - control-plane/tests/database.rs (three new modules)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-6-import-an-offline-bundle-into-an-air-gapped-instance.md
  - _bmad-output/planning-artifacts/architecture.md ("Offline feed bundles", items 1 to 7)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-4-11-signed-ledger-checkpoints.md (the earlier convention)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'An admin upload (Settings → Sources or the API) is verified against the trusted public keys of the chart values; every checksum and schema is checked, then all components activate together in one step; a partial, corrupt, unsigned or untrusted bundle is rejected as a whole, the previous feeds stay active and report stale, and the reason is shown' }
  - { id: AC-2, idSource: generated, text: 'After activation, feed-delta re-evaluation and the enrichment re-join run as for online updates, and the import is appended to the ledger with the manifest digest' }
  - { id: AC-3, idSource: generated, text: 'A bundle older than or equal to the active feed versions is refused with "This bundle is not newer than the active feeds"' }
  - { id: AC-4, idSource: generated, text: 'Air-gapped, the freshness strip shows the bundle age beside the feed ages and offers "Import bundle" to admins' }
---

# ATDD checklist: Story 4.6, import an offline bundle into an air-gapped instance

The Rust tests run the built `armoury` binary as a black box against a migrated test database, a
fake Grype and bundles that the real `armoury bundle create` makes from the Story 4.5 stubs with the
pinned cosign. Each test makes its key pairs at run time. The first bundle has no CVE List base, so it
carries yesterday's baseline; the newer bundle publishes a newer Grype DB, KEV, EPSS and OSV record and
builds on yesterday, so all five components are newer. No test uses `#[ignore]` or a fixed sleep: the
concurrency test waits for the run folder of the first upload.

## Acceptance criteria and tests

| AC | Tests | Level |
|---|---|---|
| AC-1 verified, all together | `bundle_import.rs` `an_admin_import_activates_every_component_together`: 201 with the manifest digest, `created_at` and each component `activated`; the DB row and its folder; the KEV, EPSS, CVE List and OSV snapshots and records; the five online entries, `feed.bundle.imported` and the rows have one `xmin`; the entry's subject `feed_bundle:<digest>`, actor `user:ada` and payload; the posture is fresh. | DB |
| AC-1 rejected as a whole | `bundle_import_refusals.rs` `a_tampered_partial_unsigned_or_untrusted_bundle_changes_nothing` (a changed byte, a cut tar, no signature entry, another key: 400 `bundle_rejected`; the same state; no staging; the six freshness entries stale with the reason; the control clears them), `a_cve_list_delta_on_another_base_is_refused` (400 naming both versions). | DB |
| AC-1 admin only, cap, one at a time | `only_an_admin_imports_one_bundle_at_a_time_within_the_cap`: analyst and auditor 403, no session 401, nothing written; 413 from the declared length with nothing staged; 409 `import_running` while an upload streams; the first upload then completes. `sources.test.ts`: only an admin gets the file input and Import. | DB, unit |
| AC-1 trusted keys | `the_trusted_keys_come_from_the_chart_value`: no key rejects naming `control-plane.feeds.bundle.trustedPublicKeys`; a bad PEM stops the start naming `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`; the operator key imports. `chart-bundle.test.mjs`: none by default, each key in order, apart from the checkpoint keys, the README row and paragraphs (DW-160, DW-86). | DB, chart |
| AC-1 reason shown | `sources.test.ts`: `importBundle` sends the `File` as an `application/octet-stream` body and gives the answer; a 409 rejects with the API message. | unit |
| AC-2 | `bundle_import.rs` `a_newer_bundle_re_evaluates_and_is_in_the_ledger`: a run of the newer DB, the first DB as previous, the delta's selection (A, B); the newer KEV joins `CVE-2023-44487` at read time; both imports in the ledger by digest; the newer DB's own `feed.grype_db.activated`. | DB |
| AC-3 | `a_bundle_not_newer_than_the_active_feeds_is_refused`: the same bundle and, after a newer one, the first: 409 `bundle_not_newer` with the exact message, `details` naming `grype_db`, nothing written, no failure set. | DB |
| AC-4 | `posture_bundle.rs` `air_gapped_posture_names_the_bundle_age` (stale without an age, then the bundle's `created_at`, stale after 8 days, none when connected); `posture.rs` (the empty air-gapped list ends with `bundle`); `posture.test.ts` (the words); `import-bundle.test.ts` ("Import bundle" to `/settings/sources` for an admin only, not without the entry); `airgap.spec.ts` (live air-gapped posture and the Sources control). | DB, unit, e2e |

Not covered here, and why (Build writes them with the code):

- `feeds/bundle/import/tests.rs` `the_key_is_chosen_by_the_signature_hint` and the trust parser: unit
  tests of modules that do not exist yet would stop the build.
- `httpapi/route_test.rs`: it covers the new operation by role once `gen:api` lists it.
- The verify error split ("rejected" against "could not check"; cosign missing, timeout): Build adds a
  unit test in `feeds/bundle/verify.rs`.
- The Sources page states after an answer (busy button, the component list, the reason): a server
  render cannot click; Build adds them with the component.
- Re-import after a restart (DW-86): the README paragraph is checked; the behaviour follows from
  `Feeds::current()` reading the folder.

## Red-phase evidence (2026-12-17, before any implementation)

- Database tests, by the steps of `check:test-db` with a filter (an AGE Pod of this run, a
  port-forward, `cargo nextest run --profile ci-db`): 8 of 8 new tests fail on their criterion. Seven
  fail on `404` where 201, 400 or 403 is expected (the route does not exist); `posture_bundle` fails on
  `no freshness entry bundle`; `posture::the_posture_counts_states_gaps_and_sources` fails on the
  added `bundle` entry. Each got past its setup: the store migrated, `bundle create` made the bundles
  and the control plane served. The Pods are deleted.
- `node --test mise-tasks/check/chart-bundle.test.mjs`: 2 of 3 fail (no
  `ARMOURY_BUNDLE_TRUSTED_PUBLIC_KEYS`; no README row). The default test passes now and fails if the
  chart ever trusts a key by default.
- vitest: `posture.test.ts` and `import-bundle.test.ts` fail on the missing bundle item;
  `sources.test.ts` does not load (`./+page.svelte`, `./sources`). TypeScript reports `'bundle'`
  outside `FreshnessFeed.feed` until `gen:api`; this is part of the red phase, not a test defect.
- Regression of the support changes: `check:rust` clean; `check:test-rust` 419 pass; a sample of
  database tests that use the changed helpers (`reeval_runs`, `roles`, `connections`, `posture`): 9 of
  10 pass; the one failure is the intended `bundle` entry of `posture.rs`. ESLint and Prettier clean on the new web files.
- Dev deployment (`mise run dev`, `/readyz` 200): `POST /api/v1/feed-bundles` as admin answers 404
  `not_found`; the connected posture has no `bundle` entry; `/settings/sources` serves the empty panel.

## Notes for Build

The tests fix these interfaces where the spec gives no name. Correct a test with a Change Log reason.

- `manifest_digest` is `sha256:<hex>` of the `manifest.json` bytes; the entry subject is
  `feed_bundle:` followed by it. `created_at` in the answer is the manifest's.
- The answer lists the components in manifest order as `{name, version, outcome}` with the
  manifest's version strings; the entry payload has the same `components`.
- One transaction: the tests compare `xmin` of the ledger entries, `feeds.grype_databases`,
  `enrichment.snapshots` and `feeds.bundle_imports`.
- `feeds.bundle_imports.created_at` is the bundle's `created_at`; posture reads the newest.
- The import lock is taken before the body streams; the body goes to a run folder in `TMPDIR` (the
  scratch dir), removed on every failure. A declared length over `8 << 30` gets 413 without the body.
- The client sends `Expect: 100-continue`: an answer before the body (404, 403, 409) must not need it.
- The `bundle` freshness entry comes last; its words are "Offline update", "feed bundle" and "not
  imported yet". The strip action reads "Import bundle" and links `/settings/sources`.
- `importBundle(file, fetch)` in `web/src/routes/(app)/settings/sources/sources.ts` returns the
  `FeedBundleImport` and throws `ApiError` with the envelope message.
- A failure reason in each of the six freshness entries holds the API reason's key words (the
  untrusted text, the chart value name, both CVE List versions).
