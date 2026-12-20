---
title: 'Story 4.10: Verify artifact signatures against trusted signers'
type: 'feature'
created: '2026-12-20'
status: 'ready-for-dev'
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
- [ ] T1 `control-plane/migrations/0030_signatures.sql`, `src/postgres/migrate.rs` -- `inventory.signature_policies(version, source, signers jsonb, changed_at, changed_by)`, `inventory.signature_checks(artifact_id PK, state, signer, policy_version, cosign_version, checked_at, reason)` + history, grants -- AC 2, 3
- [ ] T2 `control-plane/src/inventory/signatures/{mod.rs,policy.rs,tests.rs}` -- policy store, validation, versions, Helm sync at start, ledger entry and re-check queueing in one transaction -- AC 2, 3
- [ ] T3 `control-plane/src/inventory/signatures/{cosign.rs,outcome.rs,job.rs}`, `assets/trusted_root.json` (pinned commit + SHA-256) -- invocation (env, Docker config, proxy guard), D4 classifier, River job and result row + ledger -- AC 3, 4, 6
- [ ] T4 `enumerate/record/artifact.rs`, `software/check.rs`, `software/signature.rs` + `detail.rs`, `src/main.rs` -- triggers, D2 read rule, wiring -- AC 3, 7
- [ ] T5 `api/openapi.yaml` + `mise run gen:api`, handlers in `inventory/signatures/api.rs` -- D1, D2 -- AC 2, 7
- [ ] T6 chart values, deployment env, README, chart test -- AC 2, 4
- [ ] T7 web `settings/policy/`, `SoftwareInfo.svelte`, messages, tests -- D3 -- AC 2, 5
- [ ] T8 `control-plane/tests/signatures.rs` (+ blackbox fixtures), `web/e2e/airgap.spec.ts` -- the matrix rows, the no-egress proof -- AC 3, 4, 6

**Open deferred work this story owns or touches:** DW-105 and DW-106 (only if `oci_artifacts.rs` or `media.rs` change), DW-169 (new database tests add to the full `check:test-db` run), DW-158 (the air-gap spec gains cosign checks; not settled here), DW-59 (shared test helpers: reuse `bundle/mod.rs` cosign helpers). New: DW-183 trusted-root refresh, DW-184 re-check after a later signature.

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
| 2 | `tests/signatures.rs::a_policy_change_is_a_ledgered_version_and_needs_admin`; `::a_helm_policy_is_read_only`; `signatures/tests.rs` (validation); `settings/policy/policy.test.ts` (no controls for analyst, auditor; empty words) | database + unit + component | |
| 3 | `tests/signatures.rs::discovery_checks_with_cosign_and_ledgers_the_result`; `::a_policy_change_rechecks_without_an_sbom_job`; `cosign.rs` tests (no secret in argv; `DOCKER_CONFIG` auth) | database + unit | |
| 4 | `tests/signatures.rs::cosign_reaches_only_the_registry` (recording proxy, key and keyless); `web/e2e/airgap.spec.ts` Sigstore hosts blocked | database + e2e | |
| 5 | `web/src/routes/(app)/software/software-detail.test.ts` (each state's words, technical details, no colour class, `not_checked`) | component | |
| 6 | `tests/signatures.rs::a_tampered_image_is_not_verified`; `::a_removed_key_is_not_verified`; `::a_keyless_identity_that_does_not_match_is_not_verified`; `outcome.rs` tests | database + unit | |
| 7 | `tests/signatures.rs::the_detail_carries_the_signature_result` | database | |

## Implementation Notes

## Spec Change Log

- 2026-12-20 -- Unattended: one goal at the step-1 scope check (signature results against trusted signers; policy, check and display are layers of it). The Epic 4 context was stale (`architecture.md` newer), so a subagent compiled it again.
- 2026-12-20 -- Unattended: the AC 1 decisions took the recommended options and are recorded as the `architecture.md` amendment "Artifact signature verification → Decided 2026-12-20" (O6–O10, credentials, triggers), approved with the plan under Daniel's standing approval. Checked first: cosign 3.1.6 `verify --help` has `--trusted-root` but no `--offline` and no credential env variable, so credentials go through a per-call `DOCKER_CONFIG`. D1-D4 (API, read rule, copy for O7, outcome rule) also took the recommended options. New deferred entries DW-183 (trusted-root refresh) and DW-184 (re-check after a later signature).
- 2026-12-20 -- Unattended: risk `high`. The story verifies cryptographic signatures and signer identity, which the high-risk rule covers (`flow.json` does not list 4.10, so the rule's question at CHECKPOINT 1 took the recommended answer). Build stops after the plan; next: `bmad-testarch-atdd` with this spec. Spec about 2,800 tokens, inside the 4,000 target. Advisor (initial): on track; the architecture diff and the two DW entries were checked (`jj diff`).
- 2026-12-20 -- Unattended: plan approved (CHECKPOINT 1, "Approve and continue", limited by the high-risk rule to stop after the plan). Status `ready-for-dev`.
- 2026-12-20 -- Linear: drift gate `plan --check` reports only `no-baseline` for stories 4.12 and 4.13. INF-113 moved to In Progress (confirmed). Creating task T1 failed with the free issue limit (HTTP 400, request `a6cb7d32b9ca71db`), so T1-T8 are `pending` in the manifest for Reconcile.

## Review Triage Log

## Verification

**Commands:**
- `mise run gen:api` then `mise run check` -- all steps pass
- `mise run check:test-db` -- `tests/signatures.rs` and the extended tests pass
- `mise run e2e` and the air-gapped e2e (`ci:e2e`) -- the Sigstore hosts are blocked

**Manual checks:**
- Dev deployment: add a public key in Settings → Policy; a podinfo image (cosign-signed upstream) reads "Signed, but not by a trusted signer" or "Yes" for its signer; an analyst sees no edit controls.
