---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-13'
storyId: '4.11'
storyKey: 4-11-signed-ledger-checkpoints
storyFile: _bmad-output/implementation-artifacts/spec-4-11-signed-ledger-checkpoints.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-4-11-signed-ledger-checkpoints.md
change: kqnmrpnz (test(story-4.11): add acceptance tests; the tests, the S3 stub, this checklist and the spec records)
detectedStack: fullstack (Rust control plane, PostgreSQL, Helm chart, SvelteKit); this story is backend and chart only
generationMode: AI generation from the spec ACs, the I/O matrix and architecture "Retention" item 2 "Decisions (Story 4.11)" (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/ledger_checkpoints.rs
  - control-plane/tests/ledger_checkpoint_failures.rs
  - control-plane/tests/ledger_checkpoint_restore.rs
  - control-plane/tests/ledger_checkpoint_key.rs
  - control-plane/tests/ledger_checkpoint_secrecy.rs
  - control-plane/tests/ledger_checkpoint_tamper.rs
  - control-plane/tests/ledger_checkpoint_trust.rs
  - mise-tasks/check/chart-signing.test.mjs
supportFiles:
  - control-plane/tests/blackbox/checkpoints/mod.rs (`armoury ledger` runs, the checkpoint entries, the outside objects, the verification and health reports, the reason texts)
  - control-plane/tests/blackbox/checkpoints/signer.rs (`Signer`, a store and a control plane with a signing key, its restarts and its key rotation)
  - control-plane/tests/blackbox/checkpoints/key.rs (a chart-made key from Helm's `genPrivateKey`, an operator cosign key, the real cosign, a cosign that the test can watch and stop)
  - control-plane/tests/blackbox/checkpoints/statement.rs (the statement fields, a ledger head, a superuser's recompute and tail removal)
  - control-plane/tests/blackbox/s3_stub/mod.rs, s3_stub/answers.rs (was `s3_stub.rs`; `If-None-Match: *` with 412, `ListObjectsV2`, refused calls, another writer that is first)
  - control-plane/tests/blackbox/evidence_search.rs (`tables_holding`, a search of every table)
  - control-plane/tests/blackbox/mod.rs, tests/database.rs (new modules)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-11-signed-ledger-checkpoints.md
  - _bmad-output/planning-artifacts/architecture.md (Retention item 2 "Decisions (Story 4.11, 2026-12-13)"; Signing, `key` mode)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md (the earlier convention)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'The decisions on the open questions (a database restore, where the newest checkpoint is kept outside the database, which public keys verification trusts after a rotation) are recorded in architecture.md (Retention) and approved before implementation' }
  - { id: AC-2, idSource: generated, text: 'With no interval value a checkpoint is made daily; an admin can set another interval in Helm values' }
  - { id: AC-3, idSource: generated, text: 'At start the control plane uses the operator key from the configured Secret, or a generated key in a named Secret; each public key in use is appended to the ledger; the private key never appears in the database, in API responses or in logs, proven by a test' }
  - { id: AC-4, idSource: generated, text: 'When the interval elapses the job appends a checkpoint entry (head hash, entry count, covered time range) signed by the signing module; the same signed checkpoint is written outside the database and never overwritten; a signing failure keeps the previous checkpoint, is a health signal and is retried; no unsigned checkpoint is written' }
  - { id: AC-5, idSource: generated, text: 'Verification checks every checkpoint signature and its match with the chain, trusts only public keys from outside the database, and tests show: a full recompute fails at the first checkpoint after the change, a removed tail ends before the newest outside checkpoint, a checkpoint signed with another key is refused' }
  - { id: AC-6, idSource: generated, text: 'GET /api/v1/evidence/verification names the latest signed checkpoint, its time and the number of newer entries; the chart README gives the offline verification command and states the limits' }
---

# ATDD checklist: Story 4.11, signed ledger checkpoints

The Rust tests run the built `armoury` binary as a black box against a migrated test database, the
S3 stub and the real pinned cosign. A unit test against `signing::key`, `evidence::checkpoint` or
`blob` stops the build before the modules exist, so Build writes those. No private key is in the
repository: each test makes its keys at run time. No test uses `#[ignore]` or a fixed sleep; the
interval test waits for a point in time on the database clock, because it asserts that nothing happens.

## Acceptance criteria and tests

| AC | Tests | Level |
|---|---|---|
| AC-1 decisions recorded | Manual: `architecture.md` Retention item 2 "Decisions (Story 4.11)" and the Signing `key` bullet; the spec Change Log has the approval. The tests below use those decisions as the contract. | manual |
| AC-2 daily default, Helm value | `chart-signing.test.mjs` `the checkpoint interval is 24h unless the value sets another` (default and air-gapped `24h`; `control-plane.evidence.checkpointInterval=6h`; `0` reaches the binary). `ledger_checkpoints.rs`: `a_checkpoint_follows_each_interval_and_skips_an_idle_ledger` (interval `3s`: the second checkpoint is 3 s or more after the first; two idle intervals make none; the job still runs after them), `an_invalid_checkpoint_interval_stops_the_start` (`0s`, `24`, `daily` refuse the start and name the setting; `12h` serves). `the_verification_names_...` shows that three new entries stay without a checkpoint under the default interval. | chart, DB, binary |
| AC-3 key from the Secret | `chart-signing.test.mjs`: `the chart generates and keeps a P-256 key unless an existing Secret is set` (Secret `armoury-signing-key`, `keep`, one SEC 1 P-256 key, a new key for each render, `lookup` beside `genPrivateKey`; read-only mount at `/etc/armoury/signing`; `ARMOURY_SIGNING_KEY_DIR`; no other workload reads it; no right on Secrets; `signing.existingSecret`), `previous public keys reach the control plane for a rotation`. `ledger_checkpoint_key.rs`: `an_operator_cosign_key_signs_the_checkpoints` (`cosign.key`, `cosign.password`, `cosign.pub`; `cosign.pub` verifies each checkpoint), `a_missing_or_unreadable_key_refuses_the_start` (no folder, an empty folder, a file that is no key, a wrong password, no password, a bad previous public key; no key material in the output; then the control). | chart, DB |
| AC-3 public keys in the ledger | `ledger_checkpoint_key.rs` `each_public_key_in_use_is_appended_once` (one `signing.public_key_added` entry before the first signature: subject `key:<fingerprint>`, the PEM, the fingerprint, mode `key`; a restart adds none; a rotation adds the new key and keeps the old entry; the new key signs from then on). | DB |
| AC-3 private key never leaves | `ledger_checkpoint_secrecy.rs` `the_private_key_never_reaches_the_database_the_api_or_the_logs` (both key layouts; a signed checkpoint and a failed signature; the key lines, the operator password and each password that cosign got in its environment are in no table of the database, no API response, no log line, no command output, no cosign argument and no outside object; the control: the search finds a public key line in the ledger). | DB |
| AC-4 checkpoint and outside copy | `ledger_checkpoints.rs` `a_checkpoint_seals_the_head_and_is_kept_outside_the_database` (one checkpoint at the start without an interval; the statement names the head entry, the entry count, the range, the key fingerprint and a fixed-width `made_at`; cosign verifies the stored bytes with the public key that it derived from the mounted key, not with another key and not a changed statement; the object store holds the same bytes under `ledger/checkpoints/<made_at>.json` and `.json.sigstore.json`; each write has `If-None-Match: *`; no DELETE; one chain; an idle run seals nothing). | DB |
| AC-4 failures | `ledger_checkpoint_failures.rs`: `a_signing_failure_keeps_the_previous_checkpoint_and_is_retried` (cosign refuses `sign-blob`: health warning `checkpoint` with the reason; no new entry and no new object; the report names the first checkpoint and one uncovered entry; after the fault the job seals that entry without a restart and the warning goes), `a_failed_outside_write_is_written_from_the_ledger` (the store fails the statement object: warning; the entry is in the ledger; the report stays `intact`; the next run writes the missing object with the ledger bytes and signs nothing new), `an_outside_checkpoint_is_never_overwritten` (another writer holds the statement key: exit 1 with one reason line; the other bytes stay; no DELETE; a second run is the same; the report is never `intact`). | DB |
| AC-4 continuity and restore (AC-1 decisions) | `ledger_checkpoint_restore.rs`: `a_ledger_without_the_outside_head_is_not_sealed` (a removed tail: the run refuses, appends nothing, writes nothing, also after new entries), `record_restore_names_the_lost_checkpoint_and_seals_the_restored_ledger` (refused on a healthy ledger and without a reason; after a restore: one `ledger.restore_recorded` entry with the reason, the lost checkpoint's key and head, the restored head; a new checkpoint of it; the lost checkpoint stays outside; the report is `intact`; the next entry is sealed as before). | DB |
| AC-5 superuser changes | `ledger_checkpoint_tamper.rs`: `a_full_recompute_fails_at_the_first_checkpoint_after_the_change` (a changed fact and every later hash recomputed: `broken` at the second checkpoint entry, `the chain does not match the signed checkpoint`; then the same rewrite without its checkpoint entries and a refilled ledger: `the ledger differs from the newest checkpoint kept outside the database`), `a_removed_tail_ends_before_the_newest_outside_checkpoint` (three tails that start at or below the outside head, the newest checkpoint entry included: the report names that head's `seq` and `id`), `a_checkpoint_signed_with_another_key_is_refused` (the newest real statement with the forger's fingerprint, signed by the forger, appended with the forger's public key entry: `broken` at that entry, `the checkpoint is not signed by a trusted key`), `a_malformed_checkpoint_entry_is_refused` (five payloads that are not exactly a statement and its signature). | DB |
| AC-5 trusted sources | `ledger_checkpoint_trust.rs`: `a_previous_key_from_the_chart_keeps_old_checkpoints_verifiable` (a rotation with the old public key in `previousPublicKeys`: `intact`; without it: `broken` at the first old checkpoint although the ledger holds both keys; with it again: `intact`), `an_unreadable_object_store_never_reports_intact` (500 for the checkpoints, then no bucket: status 500 or more and no `intact`; then the controls). | DB |
| AC-6 API | `ledger_checkpoints.rs` `the_verification_names_the_latest_checkpoint_and_the_uncovered_entries` (`latest_checkpoint` with `id`, `seq`, `head_seq`, `made_at`; `uncovered_entries` 0, 3, 0 and 1 as entries and a checkpoint follow). | DB |
| AC-6 README | `chart-signing.test.mjs` `the README gives the offline verification command and states the limits` (the three values; one `cosign verify-blob` block with `--key`, `--bundle <file>.json.sigstore.json` and `--insecure-ignore-tlog`; `ledger/checkpoints/`; the two commands; the two limits, each in one paragraph). Manual (Build): the README command against a checkpoint of the dev deployment. | file check, manual |

Not covered here, and why (Build writes them with the code):

- `signing/key.rs` tests: the redacted `Debug`, the import of each PEM form, a bad PEM block.
- `evidence/checkpoint` and `evidence/verify` tests: the default interval of `24h` in the binary, the
  retry time `backoff(failures).min(interval)`, the verification cache, a statement of another
  `format` or `version`.
- `blob` tests: the write-once put, get and list against `blob/tests.rs` `listen`.
- The `warn!` log line of a failed attempt: the spec gives no text. The secrecy test reads the log.
- The key that stays after `helm upgrade`: `helm template` runs no `lookup`. The chart test checks
  that the template that generates the key also reads the Secret; the spec has the manual check.

## Red-phase evidence (2026-12-13, before any implementation)

- The database tests, by the steps of `check:test-db` (an AGE Pod of this run, a port-forward,
  `cargo nextest run --profile ci-db --locked` with a filter on `ledger_checkpoint`): 19 run, 19 fail
  (18 in one run; `a_malformed_checkpoint_entry_is_refused` came after it and failed in the next run).
  17 fail on `0 checkpoint entries and 0 outside objects after 90s, where 1 checkpoints were expected`
  (the binary makes no checkpoint). `a_missing_or_unreadable_key_refuses_the_start` and
  `an_invalid_checkpoint_interval_stops_the_start` fail on `` `armoury serve` did not exit within 30s ``
  (the binary reads neither setting). Each test got past its setup: the store migrated, Helm and
  cosign made the keys and the control plane served. The Pod is deleted.
- `check:test-tasks` with `MISE_SHELLCHECK_VERSION=0.12.0`: 116 run, 112 pass, 4 fail. The 4 are the
  new chart tests (`expected exactly one signing key Secret, found 0`; no
  `ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS`; `undefined !== '24h'`; `README documents
  control-plane.evidence.checkpointInterval`). Without the variable one more test fails on the stray
  `shellcheck` shim of this workstation (DW-136, open, not from this change).
- Regression of the changed S3 stub: `check:test-rust` 399 pass; 29 database tests that use the stub
  (`sbom`, `sbom_runs`, `scan`, `readiness`, `readiness_store`, `health_storage`, `evidence_verification`,
  `evidence_credentials`, `feed_findings`, `migrate`) pass.
- `check:rust` (rustfmt, clippy `-D warnings`, `cargo deny`), `check:pins`, `check:lob` and
  `check:secrets`: clean.
- Dev deployment (`/readyz` 200, the binary that `cargo watch` built): `armoury ledger checkpoint` in
  the control-plane Pod answers `unknown command "ledger"`; the Pod has no `/etc/armoury`;
  `GET /api/v1/evidence/verification` answers `{"status":"intact","entries":2982}` without
  `uncovered_entries` and `latest_checkpoint`; `GET /api/v1/health` has no warning.

## Checks that the tests can pass and can fail

- **SeaweedFS honours `If-None-Match: *`** (the spec's open check). From the control-plane Pod of the
  dev deployment, with curl and SigV4: the first PUT of a probe key answered 200, the second 412
  `PreconditionFailed`, and a GET gave the first bytes. The probe object is removed. The stub
  answers the same status and error code.
- A throwaway probe (never committed) used `rusty-s3` against the changed stub: a write-once PUT
  (200, then 412), a key with `:` (the client sends `%3A`; the stub decodes it), `ListObjectsV2`
  with a prefix, `max-keys` and a continuation token (the `rusty-s3` parser read each answer), a key
  that another writer takes first, and refused calls (500 for the list and the GET, 200 for another key).
- The same probe made both key layouts and ran the helpers: Helm's `genPrivateKey "ecdsa"` gives a
  SEC 1 P-256 key; `cosign import-key-pair` reads it and gives the public key; `signed` and
  `verifies` agree (the right key verifies; another key and another blob do not); the wrapped cosign
  refuses only `sign-blob`, and writes down its arguments and its password.
- A second probe ran the database helpers against the binary of today. After
  `change_and_recompute` (a changed payload at `seq` 3, and a changed first entry) the old
  verification reports `intact`, so the recompute is complete: this is the DW-72 gap. A change
  without the recompute reports `broken` at that entry. After `remove_from` the old verification
  reports `intact` with fewer entries, and the append-only trigger is on again. `statement::parse`
  refuses a missing field, a space and one more field. `tables_holding` finds a planted value in
  `evidence.ledger_y2026m12` and nothing for an absent one, in one statement of 0.6 s.
- Each refusal has a control with the same store and settings: the good key serves and signs, a valid
  interval serves, `record-restore` succeeds after a real removal, the object store answers again.
  Before the code, `armoury ledger` answers `Error: unknown command`, which is no reason line
  (`armoury ledger: `), so `refused_with` is false.
- No prototype of the job, the verification or the commands ran. The assertions after the first
  checkpoint are unproven until Build.

## Notes for Build

The tests fix these interfaces where the spec and the architecture give no name. Correct a test with
a Change Log reason; each name is in one helper file.

- **Statement** (`blackbox/checkpoints/statement.rs`): one compact JSON object with exactly
  `format` (`armoury-ledger-checkpoint`), `version` (1), `head` (`seq`, `id`, `hash` as 64 hex
  characters), `entries`, `from`, `to`, `made_at` and `key_fingerprint` (`sha256:<hex>` of the public
  key's DER). The three times have the text form of the hash format
  (`2026-12-13T10:11:12.123456Z`, 27 characters). `entries` equals the head `seq`.
- **Outside keys**: `ledger/checkpoints/<made_at>.json` and `<made_at>.json.sigstore.json`, with the
  `made_at` text of the statement. `rusty-s3` sends `:` as `%3A`.
- **Entries**: `ledger.checkpoint_signed` has the payload `{"statement": <string>, "signature":
  <string>}` and no other field. `signing.public_key_added` has the subject `key:<fingerprint>` and
  the payload fields `public_key` (PEM), `fingerprint` and `mode`. `ledger.restore_recorded` has
  `reason`, `lost_checkpoint` (`key`: the statement key; `head`: `seq`, `id`, `hash`) and
  `restored_head` (`seq`, `id`, `hash`).
- **Start**: the key entry is appended before the first checkpoint, and a ledger without a
  checkpoint gets one at the start. 17 tests wait for that checkpoint.
- **A signature object without its statement object is an unfinished write, not a checkpoint.**
  The job writes the signature first, so the statement object is the mark of a complete outside
  checkpoint. While the statement is missing, verification stays `intact` on the newest complete
  outside checkpoint. A statement object with other bytes at the newest key is a checkpoint that
  does not verify: the report is then `broken` or an error, never `intact`.
- **Report fields**: `the chain does not match the signed checkpoint`, `the checkpoint is not signed
  by a trusted key` and `the checkpoint is malformed` name the checkpoint entry (`seq`, `id`). `the
  ledger ends before the newest checkpoint kept outside the database` names the outside head (`seq`,
  `id`). `the ledger differs from the newest checkpoint kept outside the database` has the outside
  head's `seq`. The tests look for each text inside `reason`.
- **Commands**: `armoury ledger checkpoint` and `armoury ledger record-restore --reason <text>` read
  the database, the object store, `ARMOURY_SIGNING_KEY_DIR`, `ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS`
  and `ARMOURY_TEST_COSIGN`. A refusal is exit 1 and exactly one line that starts with
  `armoury ledger: ` (stdout and stderr are one stream in the tests, so a log line must not start
  with it). A missing or empty `--reason` is refused. `checkpoint` with nothing new exits with 0.
- **Health**: the message of the warning `checkpoint` holds the reason of the failure; for a cosign
  failure the test looks for cosign's stderr text, as the feed tests do for Grype.
- **Start refusals**: the output of a refused start has the word `signing` (any case) for a key
  fault, `ARMOURY_SIGNING_PREVIOUS_PUBLIC_KEYS` for a bad previous key, and
  `ARMOURY_LEDGER_CHECKPOINT_INTERVAL` for a bad interval. It holds no key line and no password.
- **Chart**: the values are `control-plane.evidence.checkpointInterval`,
  `control-plane.signing.existingSecret` and `control-plane.signing.previousPublicKeys` (a list of
  PEM blocks). The generated Secret is `<release>-signing-key` with the one key `signing-key.pem`.
- **`rusty-s3` has no `xml` feature in this workspace**, so `actions::ListObjectsV2` does not exist
  for T2. The feature adds `instant-xml`, `instant-xml-macros` and `xmlparser` to `Cargo.lock`
  (`cargo deny` must pass); the other way is a small parser of the list answer.
- **T8, harness key**: these tests give their own servers a key through `serve_env`. All other
  served tests still start without `ARMOURY_SIGNING_KEY_DIR` and `ARMOURY_TEST_COSIGN`, so they fail
  when `serve` refuses a missing key. Put `SigningKey::generated(..)?.env(&[])` into
  `Settings::serve_command` (one key for each test process is enough: Helm takes 60 ms and the cosign
  import 0.4 s). The database tests then need `helm` and `cosign` on `PATH`, as the mise tasks give them.
- `blackbox/mod.rs` has 494 lines (500 fails `check/lob`, DW-80). `blackbox/s3_stub/mod.rs` has 300.
- The interval test needs about 15 s of wall time after its setup. A test waits 90 s for a
  checkpoint before it fails, and 30 s for a refused start.
- T9: the AGENTS.md layout needs `evidence/checkpoint/`, `evidence/verify/` and `signing/key.rs`
  only, as the spec says. It lists no test folder of the control plane.
- Linear: INF-85 is In Progress and the manifest has no ATDD item for Story 4.11, so this stage made
  no Linear write. The drift gate (`plan --check`) answered exit 3 for `story:4:4.12` and
  `story:4:4.13` only (no baseline; not this story), as at the plan. Tasks T1 to T9 stay `pending`
  (the free issue limit; Reconcile retries).
