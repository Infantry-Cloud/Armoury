---
title: 'Story 4.11: Signed ledger checkpoints'
type: 'feature'
created: '2026-12-13'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '4-11-signed-ledger-checkpoints'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** A database superuser can remove the newest ledger entries or rewrite the chain and recompute every hash, and verification still reports `intact` (DW-72, NFR11).

**Approach:** Record the decisions in `architecture.md` (Retention, item 2, "Decisions (Story 4.11, 2026-12-13)"). A periodic job signs a checkpoint of the chain head with the control-plane cosign key, appends it to the ledger and writes it once to the object store. Verification checks every checkpoint against keys from outside the database and requires the ledger to hold the head of the newest outside checkpoint.

## Acceptance Criteria (from epics.md, Story 4.11)

**Given** the open questions of this story (how an operator records a database restore, which looks the same as a removed tail; where the newest checkpoint is kept outside the database; which public keys verification trusts after a key rotation)
**When** this story is planned
**Then** the decisions are recorded in `architecture.md` (Retention) and approved by the user before implementation.

**Given** the checkpoint interval setting
**When** no value is set
**Then** a checkpoint is made daily; an admin can set another interval in Helm values (ARCH30, PROC2).

**Given** the `signing` module from Story 4.5
**When** the control plane starts
**Then** it uses the operator key from the configured Secret, or generates a key on first start and stores it in a named Secret in its own namespace when none was supplied (ARCH18, `key` mode; Story 9.4 adds `keyless`)
**And** each public key in use is appended to the ledger, so older checkpoints stay verifiable after rotation
**And** the private key never appears in the database, in API responses or in logs, proven by a test.

**Given** the interval elapses
**When** the checkpoint job runs
**Then** it appends a checkpoint entry with the chain head hash, entry count and covered time range, signed by the `signing` module with that key (NFR11, ARCH18, ARCH30)
**And** the same signed checkpoint is written outside the database and is never overwritten there
**And** a signing failure leaves the previous checkpoint in force, is reported as a health signal (Story 8.3 adds the `/metrics` value), and is retried; no unsigned checkpoint is ever written.

**Given** chain verification (Story 2.1)
**When** it runs
**Then** it also verifies every checkpoint signature and that each checkpoint matches the chain at its position, and it trusts only public keys that it reads from outside the database
**And** a test that rewrites and fully recomputes the chain as a superuser makes verification fail at the first checkpoint after the change
**And** a test that removes the newest entries as a superuser, the newest checkpoint entries included, makes verification report that the ledger ends before the newest checkpoint kept outside the database
**And** a test that appends, as a superuser, a checkpoint signed with another key and that key's public key makes verification refuse that checkpoint.

**Given** a ledger with checkpoints
**When** `GET /api/v1/evidence/verification` responds
**Then** it names the latest signed checkpoint, its time and the number of newer entries that no checkpoint covers yet
**And** the chart README gives the offline verification command for a checkpoint and states the limits: a change to entries newer than the latest checkpoint is not detected until the next checkpoint, and a person who controls the database, the object store and the signing key is covered only by Rekor anchoring (Story 9.9).

## Boundaries & Constraints

**Always:**
- The design is `architecture.md` Retention item 2 "Decisions (Story 4.11)" and the amended Signing `key` bullet. A deviation is a Change Log line and an architecture edit.
- Key: the control-plane subchart mounts Secret `signing.existingSecret` or `<release>-signing-key` read-only at `/etc/armoury/signing` (`ARMOURY_SIGNING_KEY_DIR`). The chart generates `<release>-signing-key` with `genPrivateKey "ecdsa"` (P-256, key `signing-key.pem`), `lookup` to keep it and `helm.sh/resource-policy: keep`. An operator Secret uses cosign's `k8s://` layout (`cosign.key`, `cosign.password`). At start the control plane loads the key: `cosign import-key-pair` (PEM, random in-memory password) or `cosign public-key` (cosign key) in a run folder, and keeps the encrypted key, its password, the public PEM and its fingerprint in memory (`Debug` redacted). Each signature writes the key into the cosign run folder only. A missing or unreadable key refuses the start of `serve`. The control plane gets no Kubernetes right on Secrets.
- Trusted keys: the loaded public key plus `ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS` (PEM blocks from `signing.previousPublicKeys`; a bad block refuses the start). Never a key from the database.
- At start, append `signing.public_key_added` (subject `key:<fingerprint>`, payload: PEM, fingerprint, mode `key`) when no entry with that subject exists.
- Interval: `ARMOURY_LEDGER_CHECKPOINT_INTERVAL` through `postgres::interval_setting`, default `24h`, chart value `evidence.checkpointInterval`. The job is a tokio loop in `serve`, air-gapped too. Next run: the latest checkpoint's `made_at` plus the interval (at start when none or overdue); a failure retries after `inventory::backoff(failures).min(interval)`.
- One job run, in order: (1) read and verify the newest outside checkpoint; (2) when the latest in-ledger checkpoint is missing outside, verify it and write it; (3) continuity: the ledger holds the outside head (`seq`, `id`, `hash`) and the chain from it to the current head verifies; (4) skip when the head is the latest checkpoint entry; (5) build the statement from one `REPEATABLE READ` snapshot (`made_at` from `clock_timestamp()`), sign with `signing::Cosign::sign_blob`, append `ledger.checkpoint_signed` (payload: `statement` and `signature` strings), commit; (6) write the signature object, then the statement object, each with `If-None-Match: *`. A 412 reads the object: equal bytes count as written, other bytes are a failure. Any failure keeps the previous checkpoint and sets the in-memory failure (time, reason); a success clears it.
- Health signal: `GET /api/v1/health` adds warning code `checkpoint` (when and why the last attempt failed, and that the previous checkpoint stays in force) while a failure is set; `warn!` log without key material.
- Verification (`verify.rs`, one snapshot): each `ledger.checkpoint_signed` entry must parse strictly, its signature must verify with a trusted key through `signing::Cosign::verify_blob` (cache: digests of statement, signature and key that verified), and its head must match the stored entry at that `seq` (`id`, `hash`) below the checkpoint's own `seq`. Then the newest outside checkpoint must verify, and the ledger must hold its head. The lowest-`seq` problem wins. Reasons: `the checkpoint is not signed by a trusted key`, `the chain does not match the signed checkpoint`, `the checkpoint is malformed`, `the ledger ends before the newest checkpoint kept outside the database` (with the outside head's `id` and `seq`), `the ledger differs from the newest checkpoint kept outside the database`. When the object store cannot be read, the endpoint answers an error and never `intact`.
- API: `EvidenceVerification` adds required `uncovered_entries` (entries with `seq` above the latest verified checkpoint entry, all entries when none) and optional `latest_checkpoint` (`id`, `seq`, `head_seq`, `made_at`). `HealthWarning.code` documents `checkpoint`. Then `mise run gen:api`.
- CLI (hand-parsed in `main.rs`): `armoury ledger checkpoint` (one run now) and `armoury ledger record-restore --reason <text>` (refused when the ledger holds the outside head; appends `ledger.restore_recorded` with the lost outside checkpoint's key and head, the restored head and the reason, then signs a checkpoint without the continuity step). Exit 0, or one reason line on stderr and exit 1.
- Decided (unattended, recommended): chart-generated key, not runtime generation (architecture Signing amendment: no Secret rights, no API-server egress under the air-gapped NetworkPolicy); cosign for verification with a cache, not a Rust ECDSA path (`ponytail:` one cosign run per new checkpoint, upgrade path `aws-lc-rs`); the outside newest is found by listing `ledger/checkpoints/` (`ponytail:` every key each run, upgrade path `start-after`); SeaweedFS 4.56 `If-None-Match` is checked on the dev deployment, else HEAD then PUT with a DW entry.

**Never:**
- No unsigned checkpoint, no overwrite of an outside object, no private key or password in the database, an API response, a log line or argv.
- No Kubernetes API call for the key, no `keyless` mode, no Rekor (Story 9.9), no archive (Story 9.7), no UI (Story 5.5), no `/metrics` (Story 8.3).
- No change to the entry hash format or `evidence.append`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|---|---|---|---|
| First checkpoint | new ledger, key entry only | checkpoint entry + two outside objects; verification `intact`, `uncovered_entries` 0 | N/A |
| Signing fails | cosign exits non-zero | no entry, no object; health `checkpoint`; retried | previous checkpoint stays |
| Outside write fails | S3 500 after the append | health `checkpoint`; next run writes it from the ledger | N/A |
| Outside object differs | 412 and other bytes | nothing replaced; health `checkpoint` | job retries, never overwrites |
| Removed tail | superuser deletes from below the outside head | job signs nothing; verification `broken`, ends-before reason | `record-restore` after a real restore |
| Rotation | new Secret, old key in `previousPublicKeys` | old checkpoints verify; new key entry appended | without it: `not signed by a trusted key` |

</frozen-after-approval>

## Code Map

- `control-plane/src/evidence/{mod.rs:22 Error,:42 append,:59 Ledger,:91 handler}`, `verify.rs:60 entry_hash,:92 check,:113 verify` (234 lines: make `verify/` a folder; keep the hash format and its known-answer test). New `evidence/checkpoint/` (statement, job, outside copy, restore, tests).
- `control-plane/src/signing/mod.rs:37 Cosign,:45 sign_blob,:76 verify_blob` -- reuse; add `signing/key.rs`. `tests/blackbox/bundle/mod.rs:61-92` has `KeyPair::generate` and the real cosign.
- `control-plane/src/blob/{mod.rs:68 Config,content.rs:21 put_content}` -- add a write-once put (`If-None-Match: *` via `headers_mut`), get and `ListObjectsV2` for a prefix; `blob/tests.rs` `listen` for unit tests. `tests/blackbox/s3_stub.rs` gains `If-None-Match` (412) and list.
- `control-plane/src/health/{mod.rs,storage.rs:124}` -- warnings list; add `checkpoint`.
- `control-plane/src/main.rs` (495 lines; 500 fails `check/lob`): move `provider_endpoints`, `grype_db_source`, `enrichment_source` (`:373-466`) to `from_env` constructors in `inventory`, `feeds`, `enrichment` (DW-159), then add the `ledger` dispatch, key load and loop. `feeds/schedule.rs:9-60` is the interval and loop pattern.
- `api/openapi.yaml:71-90,1177-1250` -- verification and health schemas.
- Chart: `charts/armoury/charts/control-plane/{values.yaml,templates/deployment.yaml}`, new `templates/signing-key-secret.yaml`; pattern: `charts/armoury/templates/master-key-secret.yaml`, `_storage.tpl:131-138`; tests `mise-tasks/check/chart*.test.mjs`.
- Tests: `control-plane/tests/blackbox/{database.rs:22 Store,:139 superuser,evidence.rs:76 append,:224 set_clock}`, `tests/evidence_verification.rs:139-216` (replica-mode tamper and restore); `blackbox/mod.rs:111-150` Settings must give every `serve` a key (generate it in the harness; commit no private key). Declare new files in `tests/database.rs` or `tests/standalone.rs`.

## Tasks & Acceptance

**Execution:**
- [ ] T1 `control-plane/src/signing/key.rs` (+ tests) -- load and import the key, fingerprint, trusted set, redacted `Debug`.
- [ ] T2 `control-plane/src/blob/` -- write-once put, get, prefix list (+ unit tests).
- [ ] T3 `control-plane/src/evidence/checkpoint/` -- statement (strict parse), job run and loop, outside copy, failure state, key entry, restore.
- [ ] T4 `control-plane/src/evidence/verify/` -- checkpoint, outside-head and cache checks; `latest_checkpoint`, `uncovered_entries`.
- [ ] T5 `api/openapi.yaml`, `mise run gen:api`, `evidence/mod.rs` handler, `health/` warning.
- [ ] T6 `control-plane/src/main.rs` and the three `from_env` moves -- `ledger` commands, wiring.
- [ ] T7 chart values, Secret template, Deployment mount and env, chart tests.
- [ ] T8 tests of the AC-to-test table; S3 stub; harness key.
- [ ] T9 `charts/armoury/README.md`, `AGENTS.md`.

**Acceptance Criteria:** as above (epics.md); the matrix lists the edge cases.

**Acceptance tests (ATDD, 2026-12-13; ordinary code, all red before Build):**
- `control-plane/tests/ledger_checkpoints.rs` -- AC 2 (interval, a bad interval), AC 4 (the checkpoint and its outside copy), AC 6 (the report fields).
- `control-plane/tests/ledger_checkpoint_failures.rs` -- AC 4 (a signing failure, a failed outside write, no overwrite).
- `control-plane/tests/ledger_checkpoint_restore.rs` -- AC 4 with the AC 1 decisions (continuity, `record-restore`).
- `control-plane/tests/ledger_checkpoint_key.rs` -- AC 3 (key entries, an operator cosign key, a refused start).
- `control-plane/tests/ledger_checkpoint_secrecy.rs` -- AC 3 (the private key never leaves).
- `control-plane/tests/ledger_checkpoint_tamper.rs` -- AC 5 (recompute, removed tail, another key, a malformed entry).
- `control-plane/tests/ledger_checkpoint_trust.rs` -- AC 5 (previous public keys, an unreadable object store).
- `mise-tasks/check/chart-signing.test.mjs` -- AC 2, AC 3, AC 6 (chart values, the key Secret, the README).
- Helpers: `control-plane/tests/blackbox/checkpoints/`, `blackbox/s3_stub/` (was `s3_stub.rs`: `If-None-Match`, list, faults), `blackbox/evidence_search.rs::tables_holding`. T8 keeps the harness key for all other served tests.

## AC-to-test

ATDD wrote these tests on 2026-12-13 (`_bmad-output/test-artifacts/atdd-checklist-4-11-signed-ledger-checkpoints.md`); all fail before the code. Build adds the unit tests. `DB` is the `test-db` step; `tasks` is `test-tasks`.

| AC | Test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 Decisions recorded and approved | Manual: `architecture.md` Retention item 2 "Decisions (Story 4.11)" and the Signing amendment; Change Log `Unattended: plan approved` | manual | |
| 2 Daily default, Helm value | `mise-tasks/check/chart-signing.test.mjs::the checkpoint interval is 24h unless the value sets another`; `control-plane/tests/ledger_checkpoints.rs::a_checkpoint_follows_each_interval_and_skips_an_idle_ledger`, `::an_invalid_checkpoint_interval_stops_the_start` | tasks, DB | red (ATDD) |
| 3 Key, key entries, no leak | `chart-signing.test.mjs::the chart generates and keeps a P-256 key unless an existing Secret is set`, `::previous public keys reach the control plane for a rotation`; `control-plane/tests/ledger_checkpoint_key.rs::each_public_key_in_use_is_appended_once`, `::an_operator_cosign_key_signs_the_checkpoints`, `::a_missing_or_unreadable_key_refuses_the_start`; `control-plane/tests/ledger_checkpoint_secrecy.rs::the_private_key_never_reaches_the_database_the_api_or_the_logs` | tasks, DB | red (ATDD) |
| 4 Job, outside copy, failure | `ledger_checkpoints.rs::a_checkpoint_seals_the_head_and_is_kept_outside_the_database`; `control-plane/tests/ledger_checkpoint_failures.rs::a_signing_failure_keeps_the_previous_checkpoint_and_is_retried`, `::a_failed_outside_write_is_written_from_the_ledger`, `::an_outside_checkpoint_is_never_overwritten`; `control-plane/tests/ledger_checkpoint_restore.rs::a_ledger_without_the_outside_head_is_not_sealed`, `::record_restore_names_the_lost_checkpoint_and_seals_the_restored_ledger` | DB (S3 stub, real cosign) | red (ATDD) |
| 5 Verification against superuser changes | `control-plane/tests/ledger_checkpoint_tamper.rs::a_full_recompute_fails_at_the_first_checkpoint_after_the_change`, `::a_removed_tail_ends_before_the_newest_outside_checkpoint`, `::a_checkpoint_signed_with_another_key_is_refused`, `::a_malformed_checkpoint_entry_is_refused`; `control-plane/tests/ledger_checkpoint_trust.rs::a_previous_key_from_the_chart_keeps_old_checkpoints_verifiable`, `::an_unreadable_object_store_never_reports_intact` | DB | red (ATDD) |
| 6 API and README | `ledger_checkpoints.rs::the_verification_names_the_latest_checkpoint_and_the_uncovered_entries`; `chart-signing.test.mjs::the README gives the offline verification command and states the limits`; manual: the README's offline command against a checkpoint of the dev deployment | DB, tasks, manual | red (ATDD) |

## Deferred work in scope

- DW-72 (owner Story 4.11 for the removed tail and the chain head; Story 9.7 for the archive anchor): this story resolves its part.
- DW-159 (owner Story 4.6): `main.rs` needs room now; this story moves the three source constructors and resolves it.
- DW-76, DW-80, DW-59, DW-93: files touched; owners unchanged.

## Implementation Notes

- Linear (CHECKPOINT 1): story INF-85 moved to In Progress (confirmed). Tasks T1-T9 are `pending` in the manifest (`task:story:9:9.6:t1`..`t9`, the story's stable key): `save_issue` failed with the workspace free issue limit (HTTP 400, request a6988ac41de724be); Reconcile retries. `plan --check` exit 3 before the writes: only `story:4:4.12` and `story:4:4.13` have no baseline (not this story).

## Spec Change Log

- 2026-12-13 -- Epic 4 context recompiled (`architecture.md`, `epics.md` and the OSV privacy proposal were newer). The file was written before the planning change existed, so it sits in the Story 4.5 closure change `ozywzrzu`.
- 2026-12-13 -- AC 1: the decisions are recorded in `architecture.md` Retention item 2 "Decisions (Story 4.11, 2026-12-13)" (statement, outside copy, trusted keys, continuity, restore) and in the Signing `key` bullet (the chart generates the key). Probe on the workstation: cosign 3.1.6 refuses a plain `EC PRIVATE KEY` PEM for `sign-blob`, and `import-key-pair` turns one into a cosign key that signs and verifies offline.
- 2026-12-13 -- Unattended: the three open questions took the recommended options: the object store with `If-None-Match: *` for the outside copy; trusted keys from the mounted Secret and `signing.previousPublicKeys`; `armoury ledger record-restore` in the Pod for a restore. For Daniel in the decision report.
- 2026-12-13 -- Unattended: the chart generates the key (`genPrivateKey`, `lookup`, keep) instead of the control plane through the Kubernetes API. The AC says that the control plane generates it on first start; the master key reads the same architecture words the same way. Runtime generation needs Secret rights and API-server egress, which the air-gapped NetworkPolicy blocks, and `create` on Secrets cannot be limited to one name. GitOps tools without `lookup` must set `signing.existingSecret`, as for the master key. For Daniel in the decision report.
- 2026-12-13 -- Unattended: `risk: 'high'` (signing and tamper evidence; `flow.json` lists 4.11). Spec about 3,900 tokens, inside the 4,000 target.
- 2026-12-13 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk), including the `architecture.md` amendment of AC 1 (Daniel's standing approval, story-lifecycle.md "Unattended loop"). Status `ready-for-dev`. Next: `bmad-testarch-atdd` with this spec.
- 2026-12-13 -- Unattended: ATDD ran in Create mode (the first option), with AI generation and one writer; no question went to Daniel.
- 2026-12-13 -- ATDD (change `kqnmrpnz`): 19 database tests and 4 chart tests, all red before the code (`atdd-checklist-4-11-signed-ledger-checkpoints.md` has the evidence and the notes for Build). The planned `ledger_checkpoints.rs` is split by behaviour group into `ledger_checkpoints.rs`, `ledger_checkpoint_failures.rs` and `ledger_checkpoint_restore.rs`; the key leak test is in `ledger_checkpoint_secrecy.rs` and the trust tests in `ledger_checkpoint_trust.rs`. Added to the plan: `an_invalid_checkpoint_interval_stops_the_start`, `a_malformed_checkpoint_entry_is_refused`, the chart tests for the previous public keys and the README, and a second case of the recompute test (the rewrite without its checkpoint entries).
- 2026-12-13 -- Unattended: ATDD fixed the names that the spec leaves open (the statement fields `entries` and `key_fingerprint` with flat `from` and `to`; the payload fields of the key and restore entries; the reason line `armoury ledger: `; chart values under `control-plane.evidence` and `control-plane.signing`, `previousPublicKeys` as a list). Build can change a name with a Change Log line and one helper edit. For Daniel in the decision report.
- 2026-12-13 -- Unattended: ATDD fixed two behaviours from the spec's rules. A signature object without its statement object is an unfinished write, so the report stays `intact` on the newest complete outside checkpoint. A statement object with other bytes at the newest key makes the report never `intact`. For Daniel in the decision report.
- 2026-12-13 -- Dev deployment at ATDD (`/readyz` 200): `armoury ledger checkpoint` in the Pod answers `unknown command "ledger"`; the verification report has no `uncovered_entries`; the health report has no warning. SeaweedFS answers 412 `PreconditionFailed` to a second PUT with `If-None-Match: *` and keeps the first bytes (probe from the Pod, object removed), so T2 needs no HEAD-then-PUT fallback. `rusty-s3` has no `xml` feature here: `ListObjectsV2` needs it or a small parser (T2).

## Review Triage Log

## Design Notes

Removed tail versus window: the outside checkpoint names its head entry, not its own ledger position. Entries after that head (the checkpoint entry included) are inside the stated limit. The superuser tests therefore delete from at or below the newest outside head.


## Verification

**Commands:**
- `mise run check` -- expected: all steps pass.
- `mise run check:test-db` -- expected: the `ledger_*` tests pass.
- `mise run check:codeql` (close stage) -- expected: no result.

**Manual checks:**
- Dev deployment: `/readyz` 200; `<release>-signing-key` keeps its bytes after a redeploy; `armoury ledger checkpoint` in the Pod writes both objects (a second PUT answers 412); verification names the checkpoint; the README command verifies it offline.
