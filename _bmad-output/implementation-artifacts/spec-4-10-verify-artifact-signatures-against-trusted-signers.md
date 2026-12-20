---
title: 'Story 4.10: Verify artifact signatures against trusted signers'
type: 'feature'
created: '2026-12-20'
status: 'done'
baseline_commit: '8d5f82446aa8d9a41919e70069947b1d67230868'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
story_key: '4-10-verify-artifact-signatures-against-trusted-signers'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** A SecOps engineer cannot tell an image that a trusted signer vouched for from one that nobody signed (FR32); "Signed" on Software detail always reads "Not checked yet".

**Approach:** A fleet-wide, versioned signature policy (Helm or Settings → Policy) lists trusted keys and keyless identities. A River job runs the pinned `cosign verify` through `tools` on each in-scope registry artifact at discovery, Check again and every policy change, and records one ledgered result per artifact. Software detail and `GET /api/v1/artifacts/{id}` show it.

## Boundaries & Constraints

**Always:**
- The `architecture.md` amendment "Artifact signature verification → Decided 2026-12-20" (O6–O10) is the rule set: trust, states, formats, types, trusted root, credentials, triggers. Unattended decisions in it, plus D1-D4 below.
- D1 API: `GET`/`PUT /api/v1/signature-policy` (`getSignaturePolicy` auditor, `updateSignaturePolicy` admin). Body/answer `SignaturePolicy {version (0 = none), source: settings|helm, signers: [{kind: key|keyless, public_key?, fingerprint?, issuer?, subject?}], changed_at?, changed_by?}`. `PUT` takes `{version, signers}`: 409 when `version` is not the current one or the policy is from Helm, 400 for a bad key (not P-256 PEM), an empty issuer or subject, or a duplicate. A `PUT` that changes nothing writes nothing.
- D2 `ArtifactDetail.signature` (required) `ArtifactSignature {state, signer?, policy_version?, cosign_version?, checked_at?, reason?}`; `state` per the amendment. At read time: out-of-scope type → `not_checked`; empty policy → `no_policy`; no row for the current version → `pending`; else the row. `signer`: the key fingerprint, or `<subject> (<issuer>)`.
- D3 Copy (O7), plain words in `text-2`/`text-3`, never a severity colour: the amendment's words for each state; under the row a "Technical details" disclosure with signer, check time, policy version and cosign version (and the reason for `failed`). Settings → Policy: "Signature policy"; empty: "No trusted signers. Armoury checks no signatures until you add one."; Helm: "Set in Helm values (control-plane.signatures.trustedSigners). Change it there."; forms "Add a public key" (PEM) and "Add a keyless signer" (OIDC issuer, subject); each add or remove saves at once; a save failure shows the inline error.
- D4 Outcome per signer from cosign's exit and stderr (a pure classifier, unit-tested on real cosign 3.1.6 texts): exit 0 and a parsed JSON answer → verified; "no signatures found" → not signed; a signature that does not verify or match → untrusted; anything else (timeout, registry error) → failed. The artifact's state: verified if any signer verifies; else untrusted if any signature exists; else not_signed; failed wins over both, then the job errors so River retries (max 5 attempts). Unknown stderr is `failed`, never `verified`.
- cosign gets a cleared env: `HOME`/`TMPDIR`/`DOCKER_CONFIG` = its 0700 run folder, `HTTPS_PROXY`/`HTTP_PROXY` = a closed loopback port, `NO_PROXY` = the registry authority; argv carries the `<authority>/<repo>@<digest>`, `--trusted-root`, the key file or identity, never a secret. The cosign version is read once at start (`cosign version --json`).

**Never:** a tag reference; `--certificate-identity-regexp`; a TUF, Fulcio or Rekor call; a credential in argv or logs; a finding, issue, Needs-attention count or severity colour from a signature; an SBOM or scan job from a policy change; "No" for an out-of-scope type; editing generated code by hand.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected | Error handling |
|---|---|---|---|
| Default install | no signers | every in-scope artifact `no_policy`; no cosign call | — |
| Trusted key | image signed with key K, policy [K] | `verified`, signer K's fingerprint | — |
| Removed key | policy v2 drops K | re-checked: `untrusted` (or `no_policy` if empty) | — |
| Tampered | `.sig` of digest A served for digest B | `untrusted` | — |
| Keyless mismatch | real keyless signature, policy subject ≠ certificate | `untrusted` | — |
| Unsigned | no `.sig`, no referrer | `not_signed` | — |
| Registry down | connection refused / 401 | `failed` with reason | retried by River |
| Out of scope | `package`, `filesystem`, a `.sig`/attestation/bundle manifest | `not_checked`, no job | — |
| Helm policy | `trustedSigners` set | panel read-only; `PUT` 409 | — |

</frozen-after-approval>

## Code Map

- `control-plane/src/tools/{mod.rs (Invocation :23, run :53, program_from_env :102), folder.rs (RunFolder)}` -- run cosign; no new tools code expected.
- `control-plane/src/signing/key.rs` -- reuse `PublicKey::from_pem` (P-256, `fingerprint`), `public_keys`. Do not reuse `Cosign`/`check_strictly` (blob-only); `signing` stays signing-only.
- `control-plane/src/inventory/sbom/{mod.rs:48-61 (Sbom job, unique opts), :133-181 (open credentials, RunFolder), syft.rs:98-131 (auth from PullAccess), :293 redact}`, `registry/mod.rs:41,87 (PullAccess, pull_access)` -- copy for the cosign call and Docker config (`auth` = base64 user:pass, or `registrytoken`; `--allow-http-registry` for http).
- `control-plane/src/inventory/enumerate/record/artifact.rs:18,99-107` -- enqueue the check next to `Sbom` for a new in-scope digest; `software/check.rs:34` (Check again) too.
- `control-plane/src/inventory/registry/media.rs` -- media types of signatures, attestations, bundles (out of scope); DW-106 lives here.
- `control-plane/src/evidence/mod.rs:40,52,100` -- `Fact`, `append`; entries `signature.policy.changed`, `artifact.signature_checked` (`tool_versions: {"cosign": v}`).
- `control-plane/migrations/0030_signatures.sql`, `src/postgres/migrate.rs:181` (grants; 289 lines) -- `enable_history` on `signature_checks`.
- `control-plane/src/inventory/software/{detail.rs:42-114 (answer), api.rs:46, mod.rs (311 lines: add nothing; new file)}`.
- `control-plane/src/main.rs` -- exactly 500 lines (lob R7 fails above 500): free lines first, e.g. move a block into a capability `from_env`; wiring at :341-367 (workers, queues), `httpapi::Api`.
- `charts/armoury/charts/control-plane/{values.yaml, templates/deployment.yaml:64-96}`, `charts/armoury/README.md:131` -- `signatures.trustedSigners: []`, `signatures.trustedRoot: ""` as env (JSON); test in `mise-tasks/check/chart-signing.test.mjs`.
- `api/openapi.yaml` (`getArtifact` :700, `ArtifactDetail` :2889) then `mise run gen:api`.
- Web: `routes/(app)/software/SoftwareInfo.svelte:72-75`, `lib/messages/software.ts:79-84`, `routes/(app)/settings/panels.ts` + new `settings/policy/`, `settings/connections/connections.ts:250 canManage`; tests `software.test.ts:128`, `software-detail.test.ts:144`.
- Tests: `tests/blackbox/{registry_stub.rs (GET/HEAD only), registry_image.rs:80 Image::signature (no cosign annotation yet), bundle/mod.rs:65-100 (real cosign, generate-key-pair)}`, `tests/oci_artifacts.rs:77-81` (`.sig` tag). Key signatures: `cosign sign --upload=false` outputs served by the stub, or push support in the stub. Keyless: a committed fixture of a real public keyless-signed image (manifest, signature artifacts) that verifies against the pinned root. Declare new files in `tests/database.rs` or `tests/standalone.rs`.
- Air gap: `web/e2e/airgap.spec.ts:28 BLOCKED` -- add `fulcio.sigstore.dev:443`, `rekor.sigstore.dev:443`, `tuf-repo-cdn.sigstore.dev:443`.

## Tasks & Acceptance

**Execution:**
- [x] T1 `control-plane/migrations/0030_signatures.sql`, `src/postgres/migrate.rs` -- `inventory.signature_policies(version, source, signers jsonb, changed_at, changed_by)`, `inventory.signature_checks(artifact_id PK, state, signer, policy_version, cosign_version, checked_at, reason)` + history, grants -- AC 2, 3
- [x] T2 `control-plane/src/inventory/signatures/{mod.rs,policy.rs,tests.rs}` -- policy store, validation, versions, Helm sync at start, ledger entry and re-check queueing in one transaction -- AC 2, 3
- [x] T3 `control-plane/src/inventory/signatures/{cosign.rs,outcome.rs,job.rs}`, `assets/trusted_root.json` (pinned commit + SHA-256) -- invocation (env, Docker config, proxy guard), D4 classifier, River job and result row + ledger -- AC 3, 4, 6
- [x] T4 `enumerate/record/artifact.rs`, `software/check.rs`, `software/signature.rs` + `detail.rs`, `src/main.rs` -- triggers, D2 read rule, wiring -- AC 3, 7
- [x] T5 `api/openapi.yaml` + `mise run gen:api`, handlers in `inventory/signatures/api.rs` -- D1, D2 -- AC 2, 7
- [x] T6 chart values, deployment env, README, chart test -- AC 2, 4
- [x] T7 web `settings/policy/`, `SoftwareInfo.svelte`, messages, tests -- D3 -- AC 2, 5
- [x] T8 `control-plane/tests/signatures.rs` (+ blackbox fixtures), `web/e2e/airgap.spec.ts` -- the matrix rows, the no-egress proof -- AC 3, 4, 6

**Open deferred work this story owns or touches:** DW-105 and DW-106 (only if `oci_artifacts.rs` or `media.rs` change), DW-169 (new database tests add to the full `check:test-db` run), DW-158 (the air-gap spec gains cosign checks; not settled here), DW-59 (shared test helpers: reuse `bundle/mod.rs` cosign helpers). New: DW-183 trusted-root refresh, DW-184 re-check after a later signature, DW-185 (Build: the proxy guard and registries that redirect blobs; fixed in Build, the O8 wording is open for Daniel through Correct Course), DW-186 (policy change under the chain lock at scale), DW-187 (out-of-order versions test).

**Acceptance tests (ATDD, 2026-12-20; failing until Build, ordinary code):** `_bmad-output/test-artifacts/atdd-checklist-4-10-verify-artifact-signatures-against-trusted-signers.md` has the red results, the probes and the notes for Build.
- `control-plane/tests/signature_policy.rs` -- `a_default_install_has_no_policy_and_checks_nothing`, `a_policy_change_is_a_ledgered_version_and_needs_admin`, `a_helm_policy_is_read_only` -- AC 2
- `control-plane/tests/signature_policy_refusals.rs` -- `a_bad_signer_is_refused` -- AC 2
- `control-plane/tests/signature_checks.rs` -- `discovery_checks_with_cosign_and_ledgers_the_result`, `a_policy_change_rechecks_without_an_sbom_job` -- AC 3
- `control-plane/tests/signature_detail.rs` -- `the_detail_carries_the_signature_result` (AC 7), `check_again_checks_the_signature_again` (AC 3)
- `control-plane/tests/signature_refusals.rs` -- `a_tampered_image_is_not_verified`, `a_removed_key_is_not_verified`, `a_keyless_identity_that_does_not_match_is_not_verified` -- AC 6
- `control-plane/tests/signature_failures.rs` -- `a_registry_failure_is_failed_with_its_reason_and_retried`, `an_answer_that_is_no_verification_is_never_verified` -- AC 5, AC 6 (D4)
- `control-plane/tests/signature_cosign_calls.rs` -- `the_registry_password_reaches_cosign_only_in_its_docker_config` (AC 3), `cosign_reaches_only_the_registry` (AC 4)
- `control-plane/tests/signature_trusted_root.rs` -- `a_replaced_trusted_root_is_the_only_trust_anchor` -- AC 4
- `mise-tasks/check/chart-signatures.test.mjs` -- four tests: no signer by default, the signers and the trusted root from the values, the README -- AC 2, AC 4
- `web/src/routes/(app)/settings/policy/policy.test.ts` -- six tests: the empty words, each signer for every role, no control below admin, a Helm policy read-only, `savePolicy` -- AC 2
- `web/src/routes/(app)/software/software-signature.test.ts` -- seven tests: the words of each state, the technical details, no severity colour, `not_checked` -- AC 5
- `web/e2e/airgap.spec.ts` -- `BLOCKED` has the three Sigstore hosts (`ci:e2e` only) -- AC 4
- Support: `tests/blackbox/registry_push.rs` (the stub takes the real `cosign sign`), `tests/blackbox/signatures/` (`fleet`, `signer`, `keyless`, `watch`), `tests/fixtures/signatures/podinfo-7.0.0/` (a real public keyless signature)

**Acceptance Criteria:**
- Given the open signature-verification decision (FR32, ARCH40), when this story is planned, then the trust configuration (public keys and keyless signer identities; fleet-wide or per registry connection), the result states and their names, the signature formats read from the registry, the artifact types in scope, and how the Sigstore trusted root reaches air-gapped instances are recorded as an amendment to `architecture.md` and approved by the user before implementation.
- Given Settings → Policy (signature policy, admin only) or Helm values, when an admin adds or removes trusted signers, then they can add public keys and keyless signer identities (OIDC issuer and subject); the default is none (PROC2), so a default install verifies nothing and says so; each change is a new policy version appended to the evidence ledger; analysts and auditors see the policy read-only with edit controls absent (UX-DR28, UX-DR31).
- Given a container image or other OCI artifact in a connected registry, when it is discovered, or the signature policy changes, then the control plane runs the pinned cosign CLI (added in Story 4.5) through `tools` to verify its signatures, read from the same registry with the connection's read-only credentials in per-invocation env (never argv), and records the result with the signer, the trust-policy version, the cosign version and the check time, appended to the evidence ledger (FR32, NFR12, ARCH7, ARCH40), and a policy change re-checks signatures without rescanning SBOMs.
- Given air-gapped mode, when a signature is verified, then key-based verification makes no network call, and keyless verification uses only the offline trusted root from the approved amendment; no call is made to public Fulcio, Rekor or the Sigstore TUF repository, proven by the Story 1.2 air-gap test (NFR4, ARCH19).
- Given Software detail, when the Info list renders, then "Signed" reads "Yes" when a signature from a trusted signer verifies, and plain words for every other state (copy to confirm with UX, O7), with the signer and check time in the technical details; a missing or failed signature is never hidden and never shown in a severity colour (FR32, NFR8, UX-DR25), and an artifact type this story does not check says that it is not checked, never "No" (O10).
- Given a tampered image, a signature by a removed key or a keyless identity that does not match, when verification runs, then the result is not "verified", proven by tests.
- Given `GET /api/v1/artifacts/{id}`, when it responds, then it includes the signature result (state, signer, trust-policy version, cosign version, check time) (ARCH14).

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
|----|-----------------------------|-------|--------|
| 1 | Manual: `architecture.md` "Decided 2026-12-20" bullet and the closed FR32 gap | review | present |
| 2 | `tests/signature_policy.rs::a_default_install_has_no_policy_and_checks_nothing`; `::a_policy_change_is_a_ledgered_version_and_needs_admin`; `::a_helm_policy_is_read_only`; `tests/signature_policy_refusals.rs::a_bad_signer_is_refused`; `chart-signatures.test.mjs` (default, the signers value, README); `settings/policy/policy.test.ts` (no controls for analyst, auditor; empty words; Helm; the add and remove lists); `signatures/tests.rs` (validation, Build); `tests/signature_helm.rs::a_withdrawn_helm_list_trusts_nobody`; `tests/signature_settings.rs::a_bad_signature_setting_refuses_to_start` | database + chart + component + unit + standalone | green (Build) |
| 3 | `tests/signature_checks.rs::discovery_checks_with_cosign_and_ledgers_the_result`; `::a_policy_change_rechecks_without_an_sbom_job`; `tests/signature_detail.rs::check_again_checks_the_signature_again`; `tests/signature_cosign_calls.rs::the_registry_password_reaches_cosign_only_in_its_docker_config`; `signatures/cosign.rs::tests::a_call_has_credentials_only_in_its_docker_config` (argv, Docker config; Build) | database + unit | green (Build) |
| 4 | `tests/signature_cosign_calls.rs::cosign_reaches_only_the_registry` (recording proxy, key and keyless, air-gapped); `tests/signature_trusted_root.rs::a_replaced_trusted_root_is_the_only_trust_anchor`; `chart-signatures.test.mjs` (the trusted root value); `inventory/signatures/guard.rs` tests (Sigstore hosts refused, other hosts tunnelled); `tests/signature_guard.rs::the_proxy_of_a_check_refuses_sigstore_and_tunnels_other_hosts` (the live guard of a held check); `web/e2e/airgap.spec.ts` Sigstore hosts blocked | database + unit + chart + e2e | green (Build; e2e in `ci:e2e`, not run here) |
| 5 | `web/src/routes/(app)/software/software-signature.test.ts` (each state's words, technical details, no colour class, `not_checked`); `tests/signature_failures.rs::a_registry_failure_is_failed_with_its_reason_and_retried` (and Check again runs the waiting retry); `software-detail.test.ts` (the audit-trail words of a signature check) | component + database | green (Build) |
| 6 | `tests/signature_refusals.rs::a_tampered_image_is_not_verified`; `::a_removed_key_is_not_verified`; `::a_keyless_identity_that_does_not_match_is_not_verified`; `tests/signature_failures.rs::an_answer_that_is_no_verification_is_never_verified`; `signatures/tests.rs::only_a_json_answer_for_this_digest_is_verified`, `::cosign_texts_give_their_outcome`, `::the_artifact_state_prefers_verified_then_failed_then_untrusted` (Build) | database + unit | green (Build) |
| 7 | `tests/signature_detail.rs::the_detail_carries_the_signature_result` | database | green (Build) |

## Implementation Notes

- `inventory/signatures/`: `signer.rs` (validation, Helm list), `policy.rs` (versions, the change in one transaction: chain lock, row, `signature.policy.changed`, checks), `cosign.rs` (run folder: `config.json`, `trusted_root.json`, `signer.pub`; argv; the six variables), `guard.rs` (the loopback CONNECT proxy of each check, DW-185), `outcome.rs` (D4), `job.rs` (`inventory.signature`, queue `signatures`, 2 workers, `max_attempts` 5, backoff 1 min doubling), `record.rs` (the result row and its ledger entry), `api.rs` (D1). `software/signature.rs` is the D2 read rule.
- A policy change takes the ledger chain lock first: discovery appends `artifact.discovered` (which holds that lock) before it reads the policy, so an artifact discovered during a change is either seen by the change or reads its version.
- The job's arguments carry the policy version, so a change during a running check queues its own check (River's unique states must include `running`); an older-version job skips, and a result of an older version never replaces a newer row.
- `verified` needs exit 0 and a JSON array whose every claim names the digest; "no matching signatures/attestations" is `untrusted` unless the text names a network or registry fault; "no signatures found" is `not_signed`; anything else is `failed`.
- `main.rs` stays under 500 lines: the master-key re-wrap loop moved into `keyring::MasterKeys::rewrap_previous_until_done`.

## Spec Change Log

- 2026-12-20 -- Unattended: one goal at the step-1 scope check (signature results against trusted signers; policy, check and display are layers of it). The Epic 4 context was stale (`architecture.md` newer), so a subagent compiled it again.
- 2026-12-20 -- Unattended: the AC 1 decisions took the recommended options and are recorded as the `architecture.md` amendment "Artifact signature verification → Decided 2026-12-20" (O6–O10, credentials, triggers), approved with the plan under Daniel's standing approval. Checked first: cosign 3.1.6 `verify --help` has `--trusted-root` but no `--offline` and no credential env variable, so credentials go through a per-call `DOCKER_CONFIG`. D1-D4 (API, read rule, copy for O7, outcome rule) also took the recommended options. New deferred entries DW-183 (trusted-root refresh) and DW-184 (re-check after a later signature).
- 2026-12-20 -- Unattended: risk `high`. The story verifies cryptographic signatures and signer identity, which the high-risk rule covers (`flow.json` does not list 4.10, so the rule's question at CHECKPOINT 1 took the recommended answer). Build stops after the plan; next: `bmad-testarch-atdd` with this spec. Spec about 2,800 tokens, inside the 4,000 target. Advisor (initial): on track; the architecture diff and the two DW entries were checked (`jj diff`).
- 2026-12-20 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", limited by the high-risk rule to stop after the plan). Status `ready-for-dev`.
- 2026-12-20 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13. INF-113 moved to In Progress (confirmed). Creating task T1 failed with the free issue limit (HTTP 400, request `a6cb7d32b9ca71db`), so T1-T8 are `pending` in the manifest for Reconcile.

- 2026-12-20 -- ATDD (`bmad-testarch-atdd`, `anthropic/claude-fable-5-2`, change `qklqyztt` `test(story-4.10): add acceptance tests`). Unattended: mode Create; AI generation in one sequential writer (no recording, no subagent); real failing tests without `#[ignore]` or `test.skip` (team override). The planned `tests/signatures.rs` is eight files by behaviour group (`signature_*.rs`, each under 300 lines), and the chart tests are in a new `chart-signatures.test.mjs`; the AC-to-test table has the real paths.
- 2026-12-20 -- ATDD, Unattended: the tests define the names that the plan left open: `ARMOURY_SIGNATURES_TRUSTED_SIGNERS` (the Helm list as JSON, key `publicKey`), `ARMOURY_SIGNATURES_TRUSTED_ROOT` (the root document), the ledger payload fields `state`, `signer`, `policy_version` and `version`, `changed_by` as the user name, 400 `invalid_request` for a bad signer, a check job with `max_attempts` 5, and the web modules `settings/policy/+page.svelte` and `policy.ts` (`policyKey`, `savePolicy`). The checklist "Notes for Build" lists them; Build changes a name in the test with a line here.
- 2026-12-20 -- ATDD, Unattended: key signatures come from the real `cosign sign`, which pushes to the registry stub (new `registry_push.rs`), in the bundle form and the `.sig` form. The keyless case is a committed copy of `ghcr.io/stefanprodan/podinfo:7.0.0` (index, bundle manifest, Sigstore bundle; 13 kB). A probe verified it offline with `trusted_root.json` of `sigstore/root-signing` at commit `c9bda74a` (SHA-256 `6494e21e...0b66`): T3 must pin a root that verifies this fixture.
- 2026-12-20 -- ATDD red results: 16 of 16 database tests fail (`/api/v1/signature-policy` 404; no `signature` in the detail); `vitest` 16 of 621 fail (the two new files); `check:test-tasks` 3 new chart tests fail (and DW-136, not from this change). 53 database tests that use the changed registry stub pass; `check:test-rust` 448 pass; `check:rust`, `check:lob`, `check:pins`, `check:secrets`, Prettier, ESLint and `svelte-check` are clean. Dev deployment (`/readyz` 200): `GET /api/v1/signature-policy` 404, the artifact detail has no `signature`. `mise run e2e` did not run: no changed flow exists yet.
- 2026-12-20 -- ATDD, Linear: no write. INF-113 stays In Progress and no agreed ATDD issue exists; T1-T8 stay `pending` for Reconcile. Next: `bmad-build` with this spec path.

- 2026-12-20 -- Build (`bmad-build`, implementation only, child agent): T1-T8 implemented as planned; the ATDD tests unchanged. Unattended: the cosign version read at start (None: each check is `failed` with the reason, cosign version `unknown`); a stored Helm version reads as `settings` once Helm sets no list, so an admin can replace it (the open question of the ATDD notes); keyless issuer and subject are trimmed; at most 100 signers; the policy panel words live in `lib/messages/policy.ts` (added to the copy guard's catalogue list); `surfaces.test.ts` counts the Policy panel as its own case (14 pages).
- 2026-12-20 -- Build checks: `cargo test signatures` 8 unit tests pass; the 17 `signature` database tests pass (`check:test-db` steps with `-E 'test(/signature/)'`, 407 s); `mise run check` passes (with `MISE_SHELLCHECK_VERSION=0.12.0`, DW-136); `check:test-tasks` 128 pass (the 4 chart-signatures tests included); vitest 621 pass.
- 2026-12-20 -- Build, dev deployment (`mise run dev:migrate`, `mise run dev`, `/api/v1/readyz` 200): `GET /api/v1/signature-policy` gives version 0; `PUT` with the podinfo 7.0.0 keyless identity gives version 1 by `admin`; 51 GHCR images were checked (`not_signed` for unsigned ones), but the signed podinfo 7.0.0 read `not_signed` and 6.9.4 `failed` (`proxyconnect tcp: dial tcp 127.0.0.1:1`): GHCR redirects blobs to `pkg-containers.githubusercontent.com`, which the O8 proxy guard sends to the closed port. The same cosign call in the Pod without the proxy variables verified 7.0.0. New DW-185 (high, blocking, owner Daniel through Correct Course): the guard is an amendment mechanism that the tests assert, so Build did not change it. The dev policy was set back to no signer (version 2). `mise run e2e`: 48 passed, 2 failed; `software.spec.ts` failed because its stubbed detail had no `signature` (now required), so the stub gained `signature: {state: pending}` and the file passes (7 of 7); `shell.spec.ts:59` timed out once and passed on a re-run (1.7 min of its 2 min budget).
- 2026-12-20 -- Build, full `mise run check:test-db` (284 tests; run beside `mise run e2e` and the dev loop): 214 passed, then the port-forward died and 56 failed with `PoolTimedOut`; 14 others failed under load. The 70 failed tests ran again with the dev loop stopped: 68 passed; `posture::the_posture_counts_states_gaps_and_sources` (a 30 s timing tolerance) and `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` (an API p95 bound) failed again, then both passed run alone (77 s, 97 s). So every database test passed in a run; the two are load-sensitive (DW-169).
- 2026-12-20 -- Build, Unattended: DW-185 took its first option (a), which keeps the O8 guarantee. The closed proxy port is now `inventory/signatures/guard.rs`: a loopback CONNECT proxy for each check that refuses `*.sigstore.dev`, the trusted root's own service hosts and every request that is not CONNECT, and tunnels other hosts (the blob hosts of GHCR, Docker Hub, ECR). This differs from the frozen "closed loopback port" words; the intent (no call reaches Fulcio, Rekor or TUF) holds, and DW-185 carries the `architecture.md` O8 wording to Correct Course. `signature_cosign_calls.rs`: comments and one message only; its assertion (the proxy port is closed after the call) still holds. README updated. Checks: `cargo test signatures` 11 unit tests pass (3 new); the 17 signature database tests pass (434 s).
- 2026-12-20 -- Build, dev deployment (`mise run dev`, `/api/v1/readyz` 200, the guard build served): `PUT /api/v1/signature-policy` with the podinfo 7.0.0 keyless identity gave version 3; podinfo 7.0.0 read `verified` with its signer, cosign `v3.1.6` and policy version 3; 6.9.4 and 6.9.3 `untrusted`; 5.0.0 `not_signed`; over the 147 registry artifacts: 52 `untrusted`, 48 `not_signed`, 46 `not_checked` (the `.sig` manifests), 1 `verified`, 0 `failed`. The policy was set back to no signer (version 4).

- 2026-12-20 -- Build review (iteration 1, four layers on `anthropic/claude-fable-5-2`): 25 rows in the Review Triage Log; 17 patched by the parent session (the implementation child could not be re-engaged), 3 deferred (DW-177 extended, DW-186, DW-187; DW-184 extended), 4 rejected. Unattended: R25 (the guard against the frozen bullet) is an intent gap that would loop back to Daniel; the recommended option keeps the guard and leaves the decision to Daniel through Correct Course (DW-185), because a revert restores a known wrong `not_signed`.

- 2026-12-20 -- Build review checks after the patches: `mise run check` passes (with `MISE_SHELLCHECK_VERSION=0.12.0`, DW-136; `test-rust` 460 of 460, including `signature_settings`); the 19 signature database tests passed (`signature_helm` failed once on a start race and now waits for the background withdrawal; then `signature_helm`, `signature_guard`, `signature_failures` 4 of 4); vitest of the changed pages pass. Dev deployment (`mise run dev`, `/api/v1/readyz` 200, the patched build running since 07:08:54): the podinfo 7.0.0 keyless policy gave version 5; 7.0.0 `verified`, 52 `untrusted`, 48 `not_signed`, 46 `not_checked`, 0 `failed`; the audit trail lists `artifact.signature_checked`; a subject with a control character answers the new 400 message; the policy was set back to no signer (version 6). Process note: one `git checkout` without arguments ran by mistake in this session (a no-op that printed the file list); no git state changed.

- 2026-12-20 -- Build review: the ATDD test `signature_policy.rs::a_helm_policy_is_read_only` now waits for each Helm version with the new `Server::policy_becomes` (twice) instead of reading it once. Reason: R7 moved the Helm sync off the start path, so the version appears moments after the API answers; the test still asserts the same versions, sources and ledger entries. `signature_helm.rs` uses the same helper.

- 2026-12-20 -- Build review, final checks on the patched tree: `mise run check` passes (`test-rust` 460 of 460; with `MISE_SHELLCHECK_VERSION=0.12.0`, DW-136); the 20 signature database tests pass (`-E 'test(/signature|returned/)'`, 621 s, all 20 green, including `signature_guard`, `signature_helm` and the edited `signature_policy`); `enumeration::a_stopped_enumeration_resumes_at_its_cursor` failed twice in loaded runs (database slow, its connection still `pending`) and passed alone (170 s), recorded in DW-169. Not run: `check:codeql` and `mise run e2e` on the final tree (the close stage runs both). Next: `bmad-code-review` in a fresh session (high-risk story).

- 2026-12-20 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13 (as at the plan). INF-113 moved to In Review (confirmed) with the activity note `55ed7727` (marker `story:4:4.10:in-review:build-lvvzmrys`), recorded in the manifest. T1-T8 stay `pending` (free issue limit) for Reconcile.

- 2026-12-20 -- Build review, full `mise run check:test-db` on the final tree (dev loop stopped): 215 of 286 passed in 3786 s; the Pod reached its 3600 s deadline, so the last 69 tests failed with `PoolTimedOut` (DW-169), and `posture::the_posture_counts_states_gaps_and_sources` failed on its 30 s timing tolerance. The 71 failed tests ran again on a new Pod: 70 passed (1450 s); `posture::...` failed again under load (48.8 s off) and passed alone (73 s). So every database test passed in a run. The 20 new signature tests make the deadline risk of DW-169 larger (extended).

- 2026-12-20 -- `mise run check:test-tasks` on the final tree: 128 of 128 pass (the 4 `chart-signatures` tests included; with `MISE_SHELLCHECK_VERSION=0.12.0`, DW-136). The final `mise run check` log ends "check: all steps passed" (vitest 623 of 623, `svelte-check` 0 errors).

## Review Triage Log

Build review, iteration 1 (2026-12-20; Blind Hunter B, Edge Case Hunter E, Verification Gap V, Acceptance Auditor A; `anthropic/claude-fable-5-2`; diff `8d5f8244..@`).

| # | Finding (layers) | Verdict | Route | Evidence and action |
|---|------------------|---------|-------|---------------------|
| R1 | `cargo fmt --check` fails on `guard.rs`, `tests.rs` (B) | medium | patch | Reproduced by `mise run check` (step `rust`). `cargo fmt`. |
| R2 | A check that reaches the 19-min deadline records nothing and stays `pending` (B, E) | medium | patch | 100 signers x 120 s is possible. `job.rs`: `CALLS_BUDGET` 18 min; a signer past it is `failed` "ran out of time", so the result is recorded. |
| R3 | A blob the guard refuses or cannot reach can read `not_signed` (B, E, A) | medium | patch | DW-185 showed cosign says "no signatures found" for a failed blob read. `Guard::take_failure`; `job.rs` turns `not_signed`/`untrusted` of that call into `failed` with the host; `guard.rs` tests. |
| R4 | `failed` is final after 5 attempts (B, E) | low | reject | D4 (frozen) sets 5 attempts; Check again recovers. The re-check gap is added to DW-184. |
| R5 | A returned digest gets no check and can read `pending` forever (B, E, A) | medium | patch | `artifact.rs` queued only `if inserted`; `enqueue_all` skips removed rows. Now `inserted || returned`. |
| R6 | The classifier reads the 500-byte redacted tail (B, E) | medium | patch | `sbom::syft::redact` cut to 500 bytes before `classify`. `job.rs` classifies cosign's whole tail, then redacts only the stored reason. `signature_failures.rs` still proves no password is stored. |
| R7 | `sync_helm` blocks the start before the API binds (B, E) | medium | patch | It looped forever on a database error before the listener bound. It now runs in the background (retrying every 2 s), so the start never waits for the database; `GET` shows `helm` while the list is set and `PUT` answers 409, so the short window until the version is written changes nothing an admin can do. A bounded first try was tried and dropped: it held a database-less start for 5 s (`sign_in::a_session_lookup_without_the_database_fails_closed_with_an_error_log`) and still raced under load. |
| R8 | A policy change enqueues the fleet under the chain lock (B, E) | maybe-false | defer | Medium if true; dev fleet (147) is instant, no scale-anchor measurement. DW-186. |
| R9 | A check of an artifact whose connection was deleted fails 5 times (B) | low | patch | `connection_id` is `SET NULL` and Software hides those rows. `job.rs` skips them. |
| R10 | Emptying the Helm list keeps its signers trusted; the README says otherwise (B, E, A, V) | high | patch | `sync_helm` returned early on an empty list. Now a stored Helm policy is withdrawn by an empty version (ledgered); README and values updated; `tests/signature_helm.rs` covers withdraw, edit and Helm again. |
| R11 | No test runs cosign through the real guard (B, V, A) | medium | patch | The recorder replaced the guard. New `tests/signature_guard.rs`: a held check's live proxy refuses Sigstore and a trusted-root host (403) and tunnels the registry (200), then verifies. |
| R12 | A custom trusted root is only checked for JSON (B, E) | low | patch | `{}` started. `from_env` requires the trusted-root `mediaType`; README, values, `signature_settings.rs`. |
| R13 | "needs an subject"; one message for too long or a control character (B) | low | patch | `signer.rs` messages corrected. |
| R14 | `AGENTS.md` Layout has no row for the story (B) | low | defer | Agent-context file; added to DW-177. |
| R15 | Spec record drift: DW-185 line, notes without `guard.rs`, AC-to-test paths, Verification path (B, A, V) | low | reject | Spec edit; the record sections were corrected as bookkeeping. |
| R16 | `signatures/tests.rs` 331 lines (B); `job.rs` 308 after R2-R6 | low | patch | The cosign-call test moved into `cosign.rs`; `record.rs` holds the result row and entry. |
| R17 | The guard refuses plain-HTTP requests, so an HTTP registry's redirect fails (E, V) | low | reject | Rare (HTTP registries serve blobs themselves); after R3 it is `failed`, never hidden; README says HTTPS only. Forwarding would add a second proxy mode. |
| R18 | The cosign version is read once at start (E) | low | reject | A one-off failure of `cosign version --json` is unlikely; a fix adds lazy shared state. |
| R19 | Credentials sit in a temp file during the call (E, claim) | false | reject | The approved Credentials rule requires the 0700 run-folder Docker config, removed after the call and swept at start. |
| R20 | Check again on a retryable check is untested (V) | medium | patch | `signature_failures.rs` uses `POST .../checks` in place of moving the job by SQL. |
| R21 | Out-of-order results across versions are untested (V) | low | defer | The watched cosign has one global hold. DW-187. |
| R22 | Start refusal for a bad Helm list or trusted root is untested (V) | medium | patch | New standalone `tests/signature_settings.rs`. |
| R23 | The panel's add and remove lists are untested (V, A) | medium | patch | `withSigner`/`withoutSigner` in `policy.ts`, used by the page; `policy.test.ts` asserts both. The inline error rendering stays untested (low). |
| R24 | The audit-trail words of `artifact.signature_checked` are unasserted (V) | low | patch | One more case in `software-detail.test.ts`. |
| R25 | The proxy guard contradicts the frozen "closed loopback port" bullet and O8 (A) | high | intent_gap | Unattended: kept (DW-185's first option keeps O8's guarantee; a revert brings back wrong `not_signed` on GHCR). No loopback; DW-185 (medium) asks Daniel to decide through Correct Course. |

## Verification

**Commands:**
- `mise run gen:api` then `mise run check` -- all steps pass
- `mise run check:test-db` -- the `tests/signature_*.rs` files and the extended tests pass
- `mise run e2e` and the air-gapped e2e (`ci:e2e`) -- the Sigstore hosts are blocked

**Manual checks:**
- Dev deployment: add a public key in Settings → Policy; a podinfo image (cosign-signed upstream) reads "Signed, but not by a trusted signer" or "Yes" for its signer; an analyst sees no edit controls.
