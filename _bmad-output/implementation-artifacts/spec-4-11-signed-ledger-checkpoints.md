---
title: 'Story 4.11: Signed ledger checkpoints'
type: 'feature'
created: '2026-12-13'
status: 'done'
baseline_commit: '6d5fbae63f4090bd7566f1e75914d98fc2e14c88'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
code_review: 'passed'
test_review: 'passed'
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
- [x] T1 `control-plane/src/signing/key.rs` (+ tests) -- load and import the key, fingerprint, trusted set, redacted `Debug`.
- [x] T2 `control-plane/src/blob/` -- write-once put, get, prefix list (+ unit tests).
- [x] T3 `control-plane/src/evidence/checkpoint/` -- statement (strict parse), job run and loop, outside copy, failure state, key entry, restore.
- [x] T4 `control-plane/src/evidence/verify/` -- checkpoint, outside-head and cache checks; `latest_checkpoint`, `uncovered_entries`.
- [x] T5 `api/openapi.yaml`, `mise run gen:api`, `evidence/mod.rs` handler, `health/` warning.
- [x] T6 `control-plane/src/main.rs` and the three `from_env` moves -- `ledger` commands, wiring.
- [x] T7 chart values, Secret template, Deployment mount and env, chart tests.
- [x] T8 tests of the AC-to-test table; S3 stub; harness key.
- [x] T9 `charts/armoury/README.md`, `AGENTS.md`.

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

### Review Findings

Code Review, 2026-12-14, fresh session. Range: `239fa3c8` (the parent of the plan change) to `e7fc1ee3` (64 files, +6116/−378), reviewed in three file groups (source, tests, chart and documents). Layers: Blind Hunter (BH), Edge Case Hunter (ECH), Verification Gap (VG), Acceptance Auditor (AA), each on each group; no layer failed. Model `anthropic/claude-fable-5-2`.

- [x] [Review][Decision] `uncovered_entries` counts from the checkpoint entry, not from the sealed head (AA; reopens R2) — a superuser removes the entries after the newest head, appends other entries and appends the same genuine checkpoint payload again: the report is `intact` with `uncovered_entries` 0, and the job is idle. The frozen definition ("entries with `seq` above the latest verified checkpoint entry") and AC 6 ("entries that no checkpoint covers yet") differ here. Medium. Unattended: the recommended fix is taken (count the entries above the sealed head, without the checkpoint entry itself; the job seals again when a trusted head checkpoint has entries between itself and its head). Fixed: `verify/mod.rs`, `checkpoint/run.rs` `leaves_unsealed`, the test in `ledger_checkpoint_tamper.rs::an_older_checkpoint_appended_again_is_refused`, `architecture.md` "Review changes". [`control-plane/src/evidence/verify/mod.rs:198`, `evidence/checkpoint/run.rs:138`]
- [x] [Review][Patch] A cosign run that a signal ends reads as "not signed by a trusted key" (BH, ECH; low) [`control-plane/src/signing/key.rs:220`]
- [x] [Review][Patch] `record-restore` reads `restored_head` before it holds the chain lock (BH; low) [`control-plane/src/evidence/checkpoint/restore.rs:41`]
- [x] [Review][Patch] Stale comments: `Outcome::Sealed` names `seq`, two test comments contradict each other, the `verify` module line names the hash only (BH, AA; low) [`evidence/checkpoint/run.rs:29`, `blob/once.rs:118`, `evidence/verify/mod.rs:1`]
- [x] [Review][Patch] README: the GitOps (`lookup`) warning for the signing key is only in `values.yaml`, and no test asserts it (BH, ECH, VG, AA; medium) [`charts/armoury/README.md:479`]
- [x] [Review][Patch] README: `record-restore` on a bucket with old checkpoints fails when the signing key is also new; the clean reinstall command deletes `<release>-signing-key`; no backup advice (BH, ECH, AA; medium) [`charts/armoury/README.md:52,513`]
- [x] [Review][Patch] README: "Object lock on the bucket" does not cover a removed checkpoint with this job (a delete marker hides the key from the list; S3 wants a checksum header on a PUT under object lock) (BH, ECH; medium, S3 behaviour not run here) [`charts/armoury/README.md:523`]
- [x] [Review][Patch] README: an external object store must answer 412 to `If-None-Match: *` and allow a list; R19 looked at SeaweedFS only (BH, ECH, AA; low) [`charts/armoury/README.md:472`]
- [x] [Review][Patch] README: only ECDSA P-256 keys; a compromised key must not be in `previousPublicKeys`; how to replace the generated Secret; `verify-blob` proves the signature only (BH; low) [`charts/armoury/README.md:126,482,497`]
- [x] [Review][Patch] The chart test does not pin what stands between two previous public keys (VG; medium) [`mise-tasks/check/chart-signing.test.mjs:80`]
- [x] [Review][Patch] No test restarts with an unwritten outside copy (`first_wait` zero branch, R3), and `Signer::restarted` drops the start settings (VG, AA, BH, ECH; medium) [`control-plane/tests/ledger_checkpoint_failures.rs:85`, `tests/blackbox/checkpoints/signer.rs:83`]
- [x] [Review][Patch] No test runs two checkpoint runs at once (`sealed_meanwhile` guard) (VG; medium) [`control-plane/src/evidence/checkpoint/run.rs:176`]
- [x] [Review][Patch] A newest outside object without a ledger copy, and a signed checkpoint under another key, are untested (`Error::Outside`, `at_its_key`) (VG, BH; medium) [`control-plane/src/evidence/verify/checkpoints.rs:92`, `evidence/checkpoint/outside.rs:68`]
- [x] [Review][Patch] The duplicate-`seq` reason of R21 is not asserted (VG; low) [`control-plane/tests/evidence_verification.rs:376`]
- [x] [Review][Patch] No test reads the report of a ledger without a verified checkpoint (`latest_checkpoint` absent, all entries uncovered) (AA; medium) [`control-plane/src/evidence/verify/mod.rs:198`]
- [x] [Review][Patch] "Nothing of the forgery is kept outside" runs no job between the forgery and the count (AA; medium) [`control-plane/tests/ledger_checkpoint_tamper.rs:198`]
- [x] [Review][Patch] The secrecy test never reads the health warning or the server log of a failed signature (BH, AA; medium) [`control-plane/tests/ledger_checkpoint_secrecy.rs:36`]
- [x] [Review][Patch] Weak assertions: `refused_with(&[])` three times, `!message.is_empty()`, a wrong comment, the unfinished write without its signature object (BH, ECH, AA; low) [`control-plane/tests/ledger_checkpoint_failures.rs:97,169,205`, `ledger_checkpoint_secrecy.rs:42`]
- [x] [Review][Patch] Refused starts: the searched secrets miss the password that the binary read; any exit but 0 passes; one word for five cases; no unset-variable case; the interval test has no `0` (BH, ECH, AA; low) [`control-plane/tests/ledger_checkpoint_key.rs:155`, `ledger_checkpoints.rs:258`]
- [x] [Review][Patch] The restore test does not assert one restore entry or a refused second `record-restore` (BH; low) [`control-plane/tests/ledger_checkpoint_restore.rs:173`]
- [x] [Review][Patch] The unreadable-store test fails the list only, never a read after a good list (BH; low) [`control-plane/tests/ledger_checkpoint_trust.rs:88`]
- [x] [Review][Patch] `api.test.mjs` does not pin the `LatestCheckpoint` fields (BH; low) [`mise-tasks/check/api.test.mjs:127`]
- [x] [Review][Defer] No complete green `check:test-db` run exists for this change, and the run is at the Pod deadline (BH, VG; medium) [`mise-tasks/check/test-db.yaml:13`] — deferred: DW-169 (a deadline change is a gate change, for Daniel); this review adds the CI baseline and its own run result.
- [x] [Review][Defer] `architecture.md:188`, `epics.md` ARCH18 and the Story 4.11 AC 3 still say that the control plane generates the signing key on first start (ECH, AA, BH; low) [`_bmad-output/planning-artifacts/epics.md:128,1392`] — deferred: DW-170, Correct Course (a higher-level artifact).
- [x] [Review][Defer] The retry at `min(backoff, interval)` runs only where the interval wins, and no automated check proves 412 on the deployed store (VG; low) [`control-plane/src/evidence/checkpoint/mod.rs:140`, `control-plane/src/blob/once.rs:13`] — deferred: DW-171.

All 22 Decision and Patch items are fixed in the review change `txytpvxt` (`fix(story-4.11): address review findings`).

Rejected (one line each):

- A restart hides the health warning for up to one interval (BH): low; `GET /api/v1/evidence/verification` reports the state at once, and the fix adds a branch.
- Previous public keys stay trusted without a bound (BH): the frozen "Trusted keys" rule; the README now says that a compromised key must not be listed.
- The ledger entry of the newest outside checkpoint is not required (BH): the frozen Design Notes put the entries after the head inside the stated limit.
- The reason why an outside checkpoint does not verify is not shown (BH): low; the fix changes a return type for a log detail.
- No floor for a short interval, every key listed each run (BH): the spec's `ponytail:` decision; R14.
- No size bound on an object read (BH, ECH): low; it needs write rights on the store, and the request has a time limit.
- `main.rs` reads the key folder setting (BH): style; `main.rs` has 488 lines.
- The job starts before the other start checks (BH): low; the key entry and a checkpoint are durable and happen once.
- "the previous checkpoint stays in force" after a failed outside write (BH): the frozen wording of the health signal.
- Visibility of `GENESIS`, `check` and `run_reported`, the `Debug` line of the CLI, the `armoury-signing-key-` prefix (BH): no named harm; nothing sweeps `armoury-signing-`.
- A stale harness key folder (ECH): R20; the folder appears by one rename.
- A `RoleBinding` to a `ClusterRole` passes the no-Secrets chart test (ECH): the chart has no such binding; a guard for a state that is not shown.
- The stub's paging branches never run (BH): low; `blob/once.rs` tests the client pages.
- Files above the 300-line warning (BH, AA): a warning; no file is above 500.
- The continuity refusal is not read as the health warning, and no `record-restore` from a longer ledger (BH): low; the same `report` path as the tested signing failure, and the job refusal for that shape is tested.
- DW-159 is `resolved` at 488 lines (BH): false; the entry asked for the three constructors, which moved.
- DW-167 has a distant owner and is not in the README (BH): the entry is open with a settle line; a second `record-restore` heals it when the clock passes.
- The `AGENTS.md` layout does not name `blob/once.rs` or the chart Secret (BH, AA): cosmetic, and an agent-context file.
- A seventh copy of the e2e sign-in (BH): pre-existing; DW-59 (test helpers copied) has the e2e sign-in in its Story 2.9 progress line.
- The first checkpoint after a recompute that is also the newest outside one reports the outside reason (AA): the frozen lowest-`seq` rule; no change.

### Test Review Findings

TEA test review (fresh session, unattended, 2026-12-16, change `xwtxsyyy`) of the story's tests at `txytpvxt` (`9d6cb5f5476e`); report `_bmad-output/test-artifacts/test-reviews/test-review-4-11-signed-ledger-checkpoints.md` (79/100, C, Request Changes by the registry). Every test that the `## AC-to-test` table names exists under its exact name, `tests/database.rs` declares its file, and it exercises its AC. 25 product mutations in a copy of the repository: 21 fail a test, 4 keep the targeted tests green (M03 and M20 are equivalent). "Proven" means a mutation run: with the product change, the targeted tests stay green (the report lists each run by its ID). One finding is open at medium, so Build fixes it as an ordinary test change.

- [x] [TestReview][Fix] TR1 (medium; AC 4 "no unsigned checkpoint is ever written", Build review R9) No test makes the job's own signature check refuse a new signature. Proven: without the `verify_sealed` call before the append, all 12 tamper, key, trust and signing-failure tests stay green (M11). The ledger is append-only, so a bad signature there breaks verification for good. Fix: a `refuse_verifying(bool)` flag on `WrappedCosign` (`verify-blob` exits 1, `sign-blob` runs the real cosign); after the first checkpoint, set it, add one entry, and assert the health warning (`the new checkpoint`, `not signed by a trusted key`), no new `ledger.checkpoint_signed` entry and no new outside object; then clear it and see the checkpoint made [control-plane/src/evidence/checkpoint/run.rs:180; control-plane/tests/blackbox/checkpoints/key.rs:239; control-plane/tests/ledger_checkpoint_failures.rs] — Fixed (Build, 2026-12-16): `WrappedCosign::refuse_verifying`; a new step at the end of `a_signing_failure_keeps_the_previous_checkpoint_and_is_retried`. M11 in a copy makes it fail at the warning check.
- [x] [TestReview][Fix] TR2 (low; Boundaries "must parse strictly") The canonical `head.id` text check has no case. Proven: `.is_ok()` in place of it keeps the unit tests green (M23); `matches` still refuses such a head with another reason. Fix: one case with the head `id` in upper case in `a_statement_that_is_not_exactly_version_1_is_refused` [control-plane/src/evidence/checkpoint/statement.rs:88; control-plane/src/evidence/checkpoint/tests.rs] — Fixed (Build, 2026-12-16): the fixture `head.id` has letters; the upper-case, unhyphenated, braced and `urn:uuid:` forms are refused, and the test asserts that each form parses as a UUID. M23 makes it fail.
- [x] [TestReview][Note] TR3 (low; registry H1, triaged low) Two fixed waits prove an absence: `sleep(5 s)` in `ledger_checkpoint_failures.rs:209` and `pg_sleep` to `made_at + 7 s` in `ledger_checkpoints.rs:232`. Neither fails falsely; under load each can pass falsely. Optional: a run of `armoury ledger checkpoint` after the window that must print `Idle` where the rule allows it. Build: not changed (optional, and neither wait can fail falsely).
- [x] [TestReview][Note] TR4 (low; registry M3, L6) Optional: split the three-runs-at-once case of `a_checkpoint_seals_the_head_and_is_kept_outside_the_database` into its own test; name the `0..240` × 250 ms poll limit in `ledger_checkpoint_key.rs:77`. Build: not changed (optional; a split adds one more database test start, DW-169).

Re-review (fresh session, unattended, 2026-12-16, change `qyqrnlyu`) of the Build fixes at `vulyzort` (`00a40bec`): **passed**. TR1 and TR2 are fixed, and each fix can fail: M11 in a copy fails the new step of `a_signing_failure_keeps_the_previous_checkpoint_and_is_retried` at the warning check, and M23 fails `a_statement_that_is_not_exactly_version_1_is_refused`. On the real tree the 3 `ledger_checkpoint_failures` tests and the 6 `evidence::checkpoint` unit tests pass. The new step is deterministic: the verification cache is never pruned, so only the new signature reaches the refusing `verify-blob`. TR3 and TR4 stay open as low, optional notes. No high or medium finding is open. Report: the "Re-review" section of the test review report.

Not a finding (the report's "Advisory"): each database test of the story takes 130 to 330 s in a parallel run (DW-169 has the deadline risk); the `blob::once` unit tests do not check the `If-None-Match` request header (M12), which the database tests catch.

## AC-to-test

ATDD wrote these tests on 2026-12-13 (`_bmad-output/test-artifacts/atdd-checklist-4-11-signed-ledger-checkpoints.md`); all fail before the code. Build adds the unit tests. `DB` is the `test-db` step; `tasks` is `test-tasks`.

| AC | Test (`path::name`) | Level | Result |
|---|---|---|---|
| 1 Decisions recorded and approved | Manual: `architecture.md` Retention item 2 "Decisions (Story 4.11)" and the Signing amendment; Change Log `Unattended: plan approved` | manual | recorded (plan) |
| 2 Daily default, Helm value | `mise-tasks/check/chart-signing.test.mjs::the checkpoint interval is 24h unless the value sets another`; `control-plane/tests/ledger_checkpoints.rs::a_checkpoint_follows_each_interval_and_skips_an_idle_ledger`, `::an_invalid_checkpoint_interval_stops_the_start` | tasks, DB | pass (Build, 2026-12-14) |
| 3 Key, key entries, no leak | `chart-signing.test.mjs::the chart generates and keeps a P-256 key unless an existing Secret is set`, `::previous public keys reach the control plane for a rotation`; `control-plane/tests/ledger_checkpoint_key.rs::each_public_key_in_use_is_appended_once`, `::an_operator_cosign_key_signs_the_checkpoints`, `::a_missing_or_unreadable_key_refuses_the_start`; `control-plane/tests/ledger_checkpoint_secrecy.rs::the_private_key_never_reaches_the_database_the_api_or_the_logs`; code review: the secrecy test also reads the health warning and the server log of a failed signature; the refused-start cases pin exit 1 and their own reason, with an unset folder setting | tasks, DB | pass (Build, 2026-12-14); code review 2026-12-14: pass |
| 4 Job, outside copy, failure | `ledger_checkpoints.rs::a_checkpoint_seals_the_head_and_is_kept_outside_the_database`; `control-plane/tests/ledger_checkpoint_failures.rs::a_signing_failure_keeps_the_previous_checkpoint_and_is_retried`, `::a_failed_outside_write_is_written_from_the_ledger`, `::an_outside_checkpoint_is_never_overwritten`; `control-plane/tests/ledger_checkpoint_restore.rs::a_ledger_without_the_outside_head_is_not_sealed`, `::record_restore_names_the_lost_checkpoint_and_seals_the_restored_ledger`, `::a_chain_that_breaks_after_the_outside_head_is_not_sealed` (review); `control-plane/src/evidence/checkpoint/tests.rs` (first wait, review); `control-plane/src/blob/once.rs` tests (list pages, write once, review); `control-plane/tests/posture.rs` (air-gapped start checkpoint, review); manual: `armoury ledger checkpoint` in the dev Pod; code review: in `::a_failed_outside_write_is_written_from_the_ledger` a restart with an unwritten outside copy, in `::a_signing_failure_keeps_the_previous_checkpoint_and_is_retried` a ledger without a checkpoint and (test review TR1) a new signature that the job's own check refuses, in `ledger_checkpoints.rs::a_checkpoint_seals_the_head_and_is_kept_outside_the_database` three runs at once | DB (S3 stub, real cosign), unit, manual | pass (Build, 2026-12-14); manual pass; code review 2026-12-14: pass; TR1 and TR2 fixes: pass (Build, 2026-12-16); test re-review 2026-12-16: pass (M11 and M23 fail the fixed tests) |
| 5 Verification against superuser changes | `control-plane/tests/ledger_checkpoint_tamper.rs::a_full_recompute_fails_at_the_first_checkpoint_after_the_change`, `::a_removed_tail_ends_before_the_newest_outside_checkpoint`, `::a_checkpoint_signed_with_another_key_is_refused`, `::a_malformed_checkpoint_entry_is_refused`, `::an_older_checkpoint_appended_again_is_refused` (review), `::a_trusted_fingerprint_without_its_signature_is_refused` (review); `control-plane/tests/ledger_checkpoint_trust.rs::a_previous_key_from_the_chart_keeps_old_checkpoints_verifiable`, `::an_unreadable_object_store_never_reports_intact`; code review: in `::an_older_checkpoint_appended_again_is_refused` the newest checkpoint appended again after other entries, in `::a_checkpoint_signed_with_another_key_is_refused` the job run that writes nothing of the forgery, in `ledger_checkpoint_trust.rs::an_unreadable_object_store_never_reports_intact` a failed read after a good list and a checkpoint under another key; `control-plane/src/signing/key/tests.rs::a_cosign_that_a_signal_ends_is_an_error_and_not_a_refusal` | DB | pass (Build, 2026-12-14); code review 2026-12-14: pass |
| 6 API and README | `ledger_checkpoints.rs::the_verification_names_the_latest_checkpoint_and_the_uncovered_entries`; `chart-signing.test.mjs::the README gives the offline verification command and states the limits`; manual: the README's offline command against a checkpoint of the dev deployment | DB, tasks, manual | pass (Build, 2026-12-14); manual pass (dev deployment, 2026-12-14) |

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

- 2026-12-14 -- Build: `rusty-s3` gets its `xml` feature (`ListObjectsV2` and its parser; `instant-xml` in `Cargo.lock`) instead of a hand parser of the list answer.
- 2026-12-14 -- Build: the newest object outside the database that does not verify (other bytes at its key, as in `an_outside_checkpoint_is_never_overwritten`) is reported `broken` at the ledger entry of the same `made_at`, reason `the newest checkpoint kept outside the database does not verify`; without such an entry the endpoint answers an error. Not one of the five listed reasons, which name ledger entries.
- 2026-12-14 -- Build: a run that signed takes the chain lock before its append and appends nothing when a checkpoint entry already follows its head (the Pod's loop and `armoury ledger checkpoint` at once gave two checkpoints of one head in `each_public_key_in_use_is_appended_once`).
- 2026-12-14 -- Build, test corrections: (1) `blackbox/checkpoints/key.rs` `SigningKey::generated` no longer counts a private key line as secret when the public key holds it: the last SEC 1 line of a P-256 key encodes only the public point, at the same base64 alignment as in the SPKI, so `the_private_key_never_reaches_...` found it in the `signing.public_key_added` entry. (2) `blackbox/s3_stub` records a refused PUT in `writes`, as its comment says (`a_failed_outside_write_is_written_from_the_ledger` needs it). (3) `mise-tasks/check/api.test.mjs` (Story 2.1) now expects `uncovered_entries` among the required fields. (4) T8: `blackbox/checkpoints/key.rs::harness_env` gives every served test one operator key, made once in the temporary folder (cosign only, no Helm), and `ARMOURY_TEST_COSIGN`; `Settings::serve_command` applies it before `serve_env`.
- 2026-12-14 -- Build, test correction (5): `tests/evidence_verification.rs` (Story 2.1) waits for the start entries (`blackbox/checkpoints::started`: the key entry and the first checkpoint) and counts and places its entries after them; every served control plane now appends both at its start.
- 2026-12-14 -- Build verification: `mise run check` passes; `check:test-tasks` 116/116; `check:test-db` full run 236/245, where 4 failures were the Story 2.1 counts (fixed, then 13/13 on a rerun with `software_deployment*`) and 5 were the test database Pod reaching its `activeDeadlineSeconds: 3600` at 3584 s; the 19 `ledger_checkpoint*` tests and the 26 `evidence_*` tests pass together (45/45). Risk: the full local run is close to the Pod deadline. Dev deployment not checked: `localhost:8080/readyz` did not answer (no `mise run dev` running), so the manual checks (key Secret kept on redeploy, `armoury ledger checkpoint` in the Pod, the README command) are still open.
- 2026-12-14 -- Build: DW-159 resolved (the three constructors are `inventory::Endpoints::from_env`, `feeds::Source::from_env`, `enrichment::Source::from_env`; `main.rs` 488 lines); DW-72 moved to Story 9.7 with a progress line.
- 2026-12-14 -- Build review: 31 findings (Review Triage Log): 19 patched, 10 rejected, 2 deferred (DW-167, DW-168), and the gate risk recorded as DW-169. Test corrections in the review: `an_outside_checkpoint_is_never_overwritten` (ATDD) asserts the exact report, not only "not intact"; the restore refusals pin their reasons (the second refusal of `a_ledger_without_the_outside_head_is_not_sealed` is `the ledger differs from the newest checkpoint kept outside the database`, because after the new facts another entry holds that `seq`); `run_to_exit` moved to `tests/blackbox/exit.rs` (`mod.rs` was at 495 lines). The Build deviations are in `architecture.md` Retention item 2 "Build changes (Story 4.11, 2026-12-14)": the sixth reason, the chain lock, the unfinished write, the rising head and the job's own signature check.
- 2026-12-14 -- Dev deployment (`mise run dev`, `/readyz` 200; the logs show `signing key loaded` and `ledger checkpoints configured`, so it serves the patch): `armoury ledger checkpoint` in the Pod signed head 2985 and exited 0. `GET /api/v1/evidence/verification` answered `intact`, 2986 entries, `uncovered_entries` 0, `latest_checkpoint` seq 2986 and head_seq 2985; `GET /api/v1/health` had no warning. Both objects are under `ledger/checkpoints/` in SeaweedFS, and a second PUT with `If-None-Match: *` answered 412 `PreconditionFailed`. The README's `openssl ec -pubout` and `cosign verify-blob` commands (cosign 3.1.6) printed `Verified OK`; a changed statement failed. After `mise run dev:migrate` (`okteto deploy`), `armoury-signing-key` kept its creation time and the SHA-256 of its key, and the new Pod answered `intact` with the same checkpoint.
- 2026-12-14 -- Build verification after the review patches: `mise run check` passed (`check: all steps passed`; `MISE_SHELLCHECK_VERSION=0.12.0` for the workstation shim, DW-136). The review worker ran the `ledger_checkpoint*`, `evidence_verification` and `posture` database tests green on the test database Pod, 31 unit tests of `blob`, `evidence` and `signing`, and 55 chart tests. The new air-gapped e2e assertion runs only in CI `ci:e2e`. No full local `check:test-db` run after the patches, because of the Pod deadline (DW-169); CI `ci:cluster` runs it.
- 2026-12-14 -- Code Review (fresh session, `anthropic/claude-fable-5-2`). Unattended: the review target is the full story range `239fa3c8`..`e7fc1ee3` (plan, ATDD, Build; 7715 diff lines); the diff is above 3000 lines, so the chunk option was taken and all three file groups were reviewed in this run (source, tests, chart and documents; generated code, `Cargo.lock` and the Linear manifest left out). Twelve layer runs, none failed. Result: 1 decision, 21 patch, 3 defer, 20 rejected (`### Review Findings`).
- 2026-12-14 -- Unattended: the decision finding took the recommended fix, which changes two frozen lines of this spec. `uncovered_entries` now counts the entries above the head (`head_seq`) of the latest verified checkpoint, without that checkpoint entry (frozen: "above the latest verified checkpoint entry"). Job step 4 skips only when the head checkpoint directly follows its head; a trusted head checkpoint with entries between itself and its head starts a new checkpoint. Reason: a superuser could append the genuine newest checkpoint again after other entries and get `intact` with `uncovered_entries` 0 (AC 6: "entries that no checkpoint covers yet"). `architecture.md` Retention item 2 "Review changes" and the `openapi.yaml` description say it. For Daniel in the decision report.
- 2026-12-14 -- Unattended: "Apply every patch" was taken for the 21 patch findings. Product: a cosign run that a signal ends is an error, not a refused signature (`signing/key.rs`, unit test); `record-restore` holds the chain lock before it reads the restored head; three comments. README: the GitOps `lookup` warning, the reused bucket with another key, the kept and deleted signing Secret, the external store's 412, P-256 only, a rotation of the generated Secret, a delete-deny policy in place of object lock. Tests: a worker patched 12 test findings in existing test functions (no new database test), then this session reviewed its diff.
- 2026-12-14 -- Code Review, a defect of its own first patch: with the first form of the new job rule a forged head checkpoint of another key started a new checkpoint (the worker's run showed `Sealed`). The rule now needs a head checkpoint that verifies with a trusted key (`checkpoint/run.rs` `leaves_unsealed`). Test correction: the forged statement of `a_checkpoint_signed_with_another_key_is_refused` has its own later `made_at`, because with the copied `made_at` its two outside keys already existed and the job never met the forged entry before a write; the test now runs the job and expects the refusal and no PUT.
- 2026-12-14 -- Code Review verification on the final patch: `mise run check` passed (`check: all steps passed`; `MISE_SHELLCHECK_VERSION=0.12.0`, DW-136); `check:test-tasks` 116/116; the database tests `ledger_checkpoint*`, `ledger_checkpoints`, `evidence_verification` and `posture` 30/30 on a new test Pod. The full `mise run check:test-db` was RED: 228 of 248 in 3614 s. The last 19 tests failed when the Pod reached its 3600 s deadline and all 19 passed in a new Pod; the other failure is `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s`, which failed four times of four that night and also on the pre-story tree `239fa3c8` (DW-129, a slow lab). No CI run exists for this change (nothing is pushed); the last green `ci-gate` is run 49159294392 for `c428ddbc` (Story 4.5), with 51 min 28 s for `ci:cluster`. DW-169 and DW-129 have the numbers. For Daniel: the `cluster` job of the Story 4.11 push is the first full proof, and it can reach the Pod deadline.
- 2026-12-14 -- Code Review, dev deployment (`mise run dev` started by this session; `/readyz` 200; the container rebuilt at 03:56Z after the last product patch): `armoury ledger checkpoint` in the Pod printed `Idle` and exited 0; `GET /api/v1/evidence/verification` answered `intact`, 2986 entries, `uncovered_entries` 0, `latest_checkpoint` seq 2986 with `head_seq` 2985; `GET /api/v1/health` answered `ok` with no warning. The re-appended checkpoint and the forged head were not tried there (they need a superuser change of the dev ledger); the database tests cover them.
- 2026-12-14 -- Code Review verdict: `code_review: 'passed'`. No required finding is open; DW-169, DW-170 and DW-171 are deferred with owners, and DW-129 and DW-168 have new evidence. Linear: no status change at a passed review, so no write; the story stays In Review. Next: the TEA test review.
- 2026-12-16 -- TEA test review (unattended run, BMAD loop stage `test-review`, fresh session, change `xwtxsyyy` `docs(story-4.11): record the TEA test review`): STOPPED, no verdict. `localhost:8080/readyz` did not answer. `mise run dev` failed after 4 min with `BuildKit service connection failure` and `dial tcp 100.101.161.107:443: connect: connection refused` (`dev-vcluster-k8s.curlew-vibes.ts.net`). `kubectl get pods` in `danielboothcloud` timed out after 30 s three times, the last at 17:55:59Z. Without the cluster, the dev checks and the 19 `ledger_checkpoint*` database tests (`check:test-db`) cannot run, so story-lifecycle.md "Dev environment" stops this stage. `test_review` is not set and the status is unchanged. Unattended: the session does not hand off to the close stage, because a close without a test review would skip a required step. For Daniel: restore the Okteto lab cluster, then run the test review stage again.
- 2026-12-16 -- TEA test review, continued in the same session and change: the Okteto lab answered again at 19:33Z, so the blocked stage resumed. `mise run dev` deployed again (`/readyz` 200). Seven reviewer launches on `anthropic/claude-fable-5-2` (four registry dimensions, two AC auditors, then one combined registry reviewer) failed with HTTP 429 (rate limit) before any work. Unattended: sequential mode (the workflow's fallback); this session did the registry pass and the AC audit itself on the session model. Result: 79/100 (C, Request Changes by the registry), 0 CRITICAL, 2 HIGH (H1), 2 MEDIUM (M3), 1 LOW (L6). The AC-to-test rows are true. Verdict `test_review: 'changes-requested'`, status `in-progress`: TR1 is open at medium (`### Test Review Findings`). Report: `_bmad-output/test-artifacts/test-reviews/test-review-4-11-signed-ledger-checkpoints.md`.
- 2026-12-16 -- TEA test review, runs: the 27 `ledger_checkpoint*`, `ledger_checkpoints`, `evidence_verification` and `posture` database tests passed (27 of 27, 635 s) on the session's own test database Pod `armoury-test-db-tea411-24652` (deleted by name at the end); `chart-signing.test.mjs` and `api.test.mjs` 11 of 11. 25 product mutations in the copy `/tmp/tea411-m` (removed): 21 fail a test; M03 and M20 are equivalent; M23 (TR2) and M11 (TR1) stay green. Not run: the full `mise run check` and `check:test-db` (the code review's runs of record on this tree), `check:codeql` and `mise run e2e` (close stage).
- 2026-12-16 -- TEA test review, dev (`/readyz` 200): the Pod's `run.rs`, `verify/mod.rs` and `key.rs` have the workstation's SHA-256; the log shows `signing key loaded` with `private_key: "[redacted]"` and the interval `86400s`. `armoury ledger checkpoint` in the Pod printed `Sealed { .., head_seq: 3091 }`, exit 0. `GET /api/v1/evidence/verification`: `intact`, 3101 entries, `uncovered_entries` 9 (seq 3093 to 3101), `latest_checkpoint` seq 3092 with `head_seq` 3091. `GET /api/v1/health`: `ok`, no warning.
- 2026-12-16 -- Unattended: the two H1 rows are triaged low for the team verdict (TR3): neither can fail falsely, as in the Story 4.5 reviews. Daniel can reverse this. No finding needs a product decision, so no deferred entry. DW-169 has a progress line (the test durations). Next: Build fixes TR1, and TR2 where the change is small, as ordinary test changes; then the test review runs again. Sprint status stays `review`. No push.
- 2026-12-16 -- Linear: drift gate `plan --check` exit 3 only for `story:4:4.12` and `story:4:4.13` (no baseline; not this story). INF-85 moved from In Review to In Progress (open test findings, confirmed) with its activity note (comment `4fbb3f9d`, marker `in-progress:test-review-xwtxsyyy`), saved in the manifest. The T1-T9 task issues stay `pending` for Reconcile.
- 2026-12-16 -- TEA test review, end: this session stopped its `mise run dev` loop and its port-forward, deleted its test database Pod by name and removed `/tmp/tea411-m`.
- 2026-12-16 -- Build, test review fixes (BMAD loop stage `build`, change `vulyzort` `test(story-4.11): address the test review findings`; `baseline_commit` kept). TR1: `WrappedCosign::refuse_verifying` makes `verify-blob` exit 1 while `sign-blob` signs; a new step at the end of `ledger_checkpoint_failures.rs::a_signing_failure_keeps_the_previous_checkpoint_and_is_retried` asserts the warning (`the new checkpoint`, `not signed by a trusted key`), no new entry and no new outside object, then the third checkpoint (its head and signature) and no warning. TR2: the fixture `head.id` in `checkpoint/tests.rs` has letters, and four non-canonical forms that parse as UUIDs are refused. TR3 and TR4 (optional notes) are not changed. No product code changed.
- 2026-12-16 -- Build, mutation proof: M11 (no `verify_sealed` before the append) in a copy `/tmp/tr411-m` (removed): the new step fails at the warning check (the job appended, and its next run refused at `the newest checkpoint kept outside the database does not verify`). M23 (`.is_ok()` in place of the canonical text check): `a_statement_that_is_not_exactly_version_1_is_refused` fails.
- 2026-12-16 -- Unattended: the Build review layers ran on the session model, because `anthropic/claude-fable-5-2` answered HTTP 429 (rate limit) for all four launches. The review range is this stage only (`b4008e14`..`@`): the earlier story range had the Build review and the fresh-session Code Review. 8 findings: 5 patched, 3 rejected (R32-R39). For Daniel in the decision report.
- 2026-12-16 -- Build, a defect of this session: `cargo fmt --all` reformatted the generated crate `control-plane/src/httpapi/server/generated/`; each file was written back from `@-` with `jj file show` before the review (no `jj restore`). `mise run check` (`api`: generated code matches `api/openapi.yaml`) confirms it.
- 2026-12-16 -- Build verification: the 22 `ledger_checkpoint*` database tests passed (22 of 22, 429 s) on the session's own test database Pod before the review patches, and the 3 `ledger_checkpoint_failures` tests passed (3 of 3) after them (Pods `armoury-test-db-tr411-*`, deleted by name); the 6 `evidence::checkpoint` unit tests pass; `mise run check` passed (`check: all steps passed`; `MISE_SHELLCHECK_VERSION=0.12.0`, DW-136). Not run: the full `check:test-db` (Pod deadline, DW-169).
- 2026-12-16 -- Dev deployment (`mise run dev`, `/readyz` 200; the Pod's `run.rs` and `checkpoint/tests.rs` have the workstation's SHA-256): `armoury ledger checkpoint` in the Pod printed `Sealed { .., head_seq: 3476 }`, exit 0; `GET /api/v1/evidence/verification` answered `intact`, 3477 entries, `uncovered_entries` 0, `latest_checkpoint` seq 3477 with `head_seq` 3476; `GET /api/v1/health` answered `ok` with no warning. This stage changes tests only, so the dev check confirms that nothing regressed.
- 2026-12-16 -- Build: status `done` with `code_review: 'passed'` and `test_review: 'changes-requested'` kept, so the loop runs the TEA test review again (router: `done`, high risk, test review not passed). Sprint status stays `review`. No push.
- 2026-12-16 -- Linear: drift gate `plan --check` exit 3 only for `story:4:4.12` and `story:4:4.13` (no baseline; not this story). INF-85 moved from In Progress to In Review (confirmed) with its activity note (comment `2396f43e`, marker `in-review:test-fixes-vulyzort`), saved in the manifest. The T1-T9 task issues stay `pending` for Reconcile.

- 2026-12-16 -- TEA test re-review (unattended run, BMAD loop stage `test-review`, fresh session, change `qyqrnlyu` `docs(story-4.11): record the TEA test re-review`) of `vulyzort` (`00a40bec`). Unattended: Create mode, sequential, on the session model; no reviewer subagent, because the scope is one test change of 99 lines and the earlier launches on `anthropic/claude-fable-5-2` failed with HTTP 429. Runs on the session's own test database Pod `armoury-test-db-tr411r-52387` (deleted by name): the 3 `ledger_checkpoint_failures` tests passed (108 s); the 6 `evidence::checkpoint` unit tests passed. Mutations in the copy `/tmp/tr411r-m` (removed): M11 fails the new TR1 step at line 117, and M23 fails the TR2 case on the upper-case `id`. Verdict `test_review: 'passed'`: no high or medium finding is open; TR3 and TR4 stay low, optional notes, and the registry score stays 79 (the H1 rows are triaged low, as in the first pass). No product decision is needed, so no deferred entry. Not run: the full `mise run check` (Build ran it on this tip), the full `check:test-db` (Pod deadline, DW-169), `check:codeql` and `mise run e2e` (close stage).
- 2026-12-16 -- TEA test re-review, dev (`mise run dev` started by this session; `/readyz` 200; the Pod's `run.rs`, `statement.rs` and `checkpoint/tests.rs` have the workstation's SHA-256; the log shows `signing key loaded` with `private_key: "[redacted]"`): `armoury ledger checkpoint` in the Pod printed `Idle`, exit 0; `GET /api/v1/evidence/verification` answered `intact`, 3477 entries, `uncovered_entries` 0, `latest_checkpoint` seq 3477 with `head_seq` 3476; `GET /api/v1/health` answered `ok` with no warning. The session stopped its `mise run dev` loop and its port-forward at the end.
- 2026-12-16 -- TEA test re-review, Linear: no write. A passed test review does not change the status: INF-85 stays In Review, as after the passed Code Review. Status `done` stays as Build set it; the sprint status stays `review`. Next: the close stage. No push.
- 2026-12-16 -- Close stage (unattended run, BMAD loop stage `close`, change `qqpkyttw`). `mise run check` on `qyqrnlyu` (`61e62ebf`): `check: all steps passed`, Rust 415/415, Vitest 569/569, `api` matches (`MISE_SHELLCHECK_VERSION=0.12.0`, DW-136). `mise run check:codeql`: no results (the one Story 4.5 dismissal); nothing to fix.
- 2026-12-16 -- Close stage, dev (`mise run dev` started by this session; `/api/v1/readyz` 200, schema 27): the Pod's `run.rs`, `statement.rs`, `verify/mod.rs`, `signing/key.rs` and `main.rs` have the workstation's SHA-256, and `cargo run` found the build current; the log shows `signing key loaded` with `private_key: "[redacted]"` and the interval `86400s`. `armoury ledger checkpoint` in the Pod printed `Idle`, exit 0; `GET /api/v1/evidence/verification` answered `intact`, 3477 entries, `uncovered_entries` 0, `latest_checkpoint` seq 3477 with `head_seq` 3476; `GET /api/v1/health` answered `ok` with no warning.
- 2026-12-16 -- Close stage, `mise run e2e` against `localhost:8080`: the first run (while `check:codeql` used the workstation) was 49 passed, 2 failed, 4 did not run: `home.spec.ts:86` (the `beforeAll` sign-in passed its 30 s timeout, DW-102) and `software.spec.ts:277` (axe `color-contrast` 2.74 on the detail tabs, DW-172). The second run on the idle workstation, same patch and deployment: 55/55 in 11.0 min. Unattended: the second run is the run of record; both failures have a deferred entry, because no story code changed the web app.
- 2026-12-16 -- `develop` pushed to `61e62ebf` (`qyqrnlyu`; forward from `c428ddbc`; push gate task tests 116/116). CI run 49920051643 (https://github.com/Infantry-Cloud/Armoury/actions/runs/49920051643), attempt 1, read through the GitHub Actions MCP: `fast` (Rust 415/415, Vitest 44 files, tasks 116/116), `cluster` (`check:test-db` 248/248 in 2,304 s, 119 slow; `ci:cluster: all steps passed`), `codeql` success, `e2e` (58/58; durability 1/1; air-gapped 2/2, with `the redeploy keeps the signing key, so the ledger and its checkpoints verify`), `ci-gate` success at 23:11:32Z. This is the first full `check:test-db` run after the story, under the Pod deadline (DW-169 progress).
- 2026-12-16 -- Story closed (change `qqpkyttw` `docs(story-4.11): close signed ledger checkpoints`): sprint status `done`; Linear INF-85 Done with its activity note. Deferred work: DW-159 was resolved and DW-72 moved to Story 9.7 at Build, so no open entry has Story 4.11 as owner. DW-167 to DW-171 keep their owners; DW-102, DW-129 and DW-169 have progress lines; DW-172 is new (the axe flake of the first e2e run).

## Review Triage Log

Build review, 2026-12-14 (Blind Hunter BH, Edge Case Hunter ECH, Verification Gap VG, Acceptance Auditor AA; model `anthropic/claude-fable-5-2`).

| # | Finding | Verdict | Route | Evidence |
|---|---|---|---|---|
| R1 | BH, ECH, AA: a re-appended older checkpoint payload verifies, becomes `latest_checkpoint`, `uncovered_entries` 0 | medium | patch | `check_entries` checked only `head.seq < seq`; now a head must be above the previous verified head (`an_older_checkpoint_appended_again_is_refused`) |
| R2 | BH, ECH, AA: entries appended while cosign signs count as covered, and an idle ledger leaves them unsealed | low | reject | `uncovered_entries` is the frozen definition (entries above the checkpoint entry); the window is one cosign run, and the next entry gets a checkpoint that covers them |
| R3 | BH, ECH: a restart with an unwritten outside copy waits a full interval; `first_wait` not capped | medium | patch | `first_wait` uses `wait_until_due`, capped at the interval, zero when the latest checkpoint is missing outside (unit test) |
| R4 | ECH: the key-entry retry loop sets no health warning | medium | patch | `every` sets `LastFailure` in that loop |
| R5 | BH: `record-restore` seals the database as it is, without a chain check | false | reject | the frozen spec says `record-restore` signs "without the continuity step"; it is refused while the ledger holds the outside head |
| R6 | BH, ECH: a rerun of `record-restore` after a signing failure appends a second restore entry; `restored_head` read before the lock | low | reject | the extra entry is visible and harmless; no state is lost |
| R7 | BH, ECH: no order check of `made_at` against the newest outside checkpoint (clock) | medium (unverified) | defer | DW-167 |
| R8 | BH, ECH: an unverifiable newest outside object without a ledger copy answers a generic 500, also when the chain is broken earlier | low | reject | the ATDD decision "never `intact`" holds; the reason is in the log; a stray object needs write rights on the store |
| R9 | BH: the job appends its signature without a check against the trusted keys | medium | patch | `seal_snapshot` calls `verify_sealed` before the append |
| R10 | BH, AA: README: rotation without a restart, the wrong `k8s://` name, no public key route for the generated key, "at start when none is due" | medium | patch | README and `values.yaml` corrected; the offline command ran on the dev deployment |
| R11 | BH: a new database on a bucket with old checkpoints is `broken` | low | patch | the README states it and the way out |
| R12 | ECH: an emptied checkpoint folder hides a removed tail | medium | defer | DW-168; the README limit now names it |
| R13 | BH, VG: the `ListObjectsV2` pages and the non-empty same-bytes PUT never run | medium | patch | two unit tests in `blob/once.rs` |
| R14 | BH, ECH: one cosign run per checkpoint on the first verification after a start | low | reject | the spec's `ponytail:` decision (one cosign run per new checkpoint, upgrade path `aws-lc-rs`) |
| R15 | BH, AA: the dev deployment checks and a complete `check:test-db` run are missing | medium | patch | manual checks done (Change Log); the Pod deadline is DW-169 |
| R16 | BH, AA: Build deviations without an `architecture.md` edit; a stale comment; the `BrokenEntry` text | medium | patch | Retention item 2 "Build changes (Story 4.11, 2026-12-14)"; comment and `openapi.yaml` corrected; `gen:api` |
| R17 | BH: `enrichment::Source::from_env` sits in `schedule.rs`; capabilities build their own HTTP client | low | reject | `enrichment/mod.rs` is 344 lines, so a move passes the 300-line warning; `from_env` constructors are the existing pattern (`MasterKeys::from_env`) |
| R18 | ECH: cosign exit 1 for an environment fault reads as an untrusted key | low | reject | a file write fails before cosign and is an error; cosign has no separate exit code |
| R19 | ECH: a store that ignores `If-None-Match` would replace an object | false | reject | SeaweedFS 4.56 answers 412 (ATDD probe, and again on the dev deployment) |
| R20 | ECH: a stale harness key folder without `cosign.password` | low | reject | the folder appears by an atomic rename of a complete folder |
| R21 | ECH, VG, AA: `min_by_key` changed the Story 2.1 tie: a duplicate `seq` gives a chain reason | low | patch | `stray` first in the array |
| R22 | VG: no bad signature under a trusted fingerprint is tested | high | patch | `a_trusted_fingerprint_without_its_signature_is_refused` (two cases) |
| R23 | VG, AA: the unverifiable newest outside object is asserted only as "not intact" | medium | patch | `an_outside_checkpoint_is_never_overwritten` asserts the exact report |
| R24 | VG, AA: the first wait after a restart is untested | medium | patch | unit test of `wait_until_due` |
| R25 | VG: the `lookup` keep branch is matched as template text only | medium | patch | `web/e2e/airgap.spec.ts` checks `intact` with a checkpoint after the CI redeploy; the dev redeploy kept the Secret |
| R26 | VG: the job's chain check after the outside head is untested | medium | patch | `a_chain_that_breaks_after_the_outside_head_is_not_sealed` |
| R27 | VG: "air-gapped too" is untested | medium | patch | the air-gapped `posture.rs` test waits for the start checkpoint |
| R28 | VG: a refused start's sweep can delete a concurrent `armoury ledger` run folder in tests | medium | patch | `blackbox/exit.rs`: each `run_to_exit` gets its own `TMPDIR` |
| R29 | VG, AA: `refused_with(&[])` accepts any reason | low | patch | the restore tests pin the reasons |
| R30 | AA: the fingerprint test recomputes the implementation's formula | low | patch | literal known answer |
| R31 | AA: AC 1 approval and the AC 3 deviation rest on the standing approval | false | reject | story-lifecycle.md "Unattended loop" allows it; listed for Daniel in the decision report |

Build review of the test review fixes, 2026-12-16 (range `b4008e14`..`@`, the TR1 and TR2 change only; session model, because `anthropic/claude-fable-5-2` answered HTTP 429). ECH and VG: no findings.

| # | Finding | Verdict | Route | Evidence |
| R32 | BH: `ledger_checkpoint_failures.rs` passes the 300-line warning (320 lines) | low | reject | a warning, not a failure; a split adds one more database test start (DW-169) |
| R33 | BH: the new step relies on the verification cache for the newest outside checkpoint, and nothing says so | low | patch | `NOTE:` line in the test |
| R34 | BH: the third checkpoint's head and signature are not checked | low | patch | `head_seq` is the waiting entry, and the real cosign verifies it |
| R35 | BH: no verification report while the check refuses | low | reject | the earlier step shows the previous checkpoint in force on the same `report` path; a report call while `verify-blob` refuses tests the stub, not the product |
| R36 | BH: nothing pins that the new UUID forms parse; the braced and `urn:uuid:` forms are not cases | low | patch | both forms added; the test asserts that each form parses as a UUID |
| R37 | BH: the file header does not name the new case | low | patch | header updated |
| R38 | BH: the flag file `refuse` reads as "refuse all"; `refuse_signing` has no doc line | low | patch (doc) / reject (rename) | doc line added; the rename has no named harm |
| R39 | AA: the spec does not record that TR1 and TR2 are fixed | low | reject | a spec edit; done by this Build in the same change |

## Design Notes

Removed tail versus window: the outside checkpoint names its head entry, not its own ledger position. Entries after that head (the checkpoint entry included) are inside the stated limit. The superuser tests therefore delete from at or below the newest outside head.


## Verification

**Commands:**
- `mise run check` -- expected: all steps pass.
- `mise run check:test-db` -- expected: the `ledger_*` tests pass.
- `mise run check:codeql` (close stage) -- expected: no result.

**Manual checks:**
- Dev deployment: `/readyz` 200; `<release>-signing-key` keeps its bytes after a redeploy; `armoury ledger checkpoint` in the Pod writes both objects (a second PUT answers 412); verification names the checkpoint; the README command verifies it offline.
