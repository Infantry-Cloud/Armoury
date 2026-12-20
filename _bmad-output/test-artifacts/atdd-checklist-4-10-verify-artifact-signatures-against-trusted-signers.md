---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-20'
storyId: '4.10'
storyKey: 4-10-verify-artifact-signatures-against-trusted-signers
storyFile: _bmad-output/implementation-artifacts/spec-4-10-verify-artifact-signatures-against-trusted-signers.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-4-10-verify-artifact-signatures-against-trusted-signers.md
change: qklqyztt (test(story-4.10): add acceptance tests; the tests, the registry stub push, the fixture, this checklist and the spec records)
detectedStack: fullstack (Rust control plane, PostgreSQL, Helm chart, SvelteKit)
generationMode: AI generation from the spec ACs, D1-D4, the I/O matrix and the architecture amendment "Artifact signature verification, Decided 2026-12-20" (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no #[ignore] and no test.skip; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/signature_policy.rs
  - control-plane/tests/signature_policy_refusals.rs
  - control-plane/tests/signature_checks.rs
  - control-plane/tests/signature_detail.rs
  - control-plane/tests/signature_refusals.rs
  - control-plane/tests/signature_failures.rs
  - control-plane/tests/signature_cosign_calls.rs
  - control-plane/tests/signature_trusted_root.rs
  - mise-tasks/check/chart-signatures.test.mjs
  - web/src/routes/(app)/settings/policy/policy.test.ts
  - web/src/routes/(app)/software/software-signature.test.ts
  - web/e2e/airgap.spec.ts (three more blocked hosts)
supportFiles:
  - control-plane/tests/blackbox/registry_push.rs (new; the registry stub takes a push, so the real `cosign sign` writes to it; tags by prefix, a tag on a served digest, a manifest by digest only)
  - control-plane/tests/blackbox/registry_stub.rs, registry_image.rs (the request body with the chunked coding and its content type; pushed manifests and blobs; `Image::raw` for a manifest with exact bytes; `authority`, `tags_of`)
  - control-plane/tests/blackbox/signatures/mod.rs (the policy calls, the detail's `signature`, the ledger entries, the check jobs, `assert_checked`)
  - control-plane/tests/blackbox/signatures/fleet.rs (`Fleet`, a control plane beside a registry stub with a fake Syft and Grype, its connection and its restart)
  - control-plane/tests/blackbox/signatures/signer.rs (`Signer`, a cosign key pair of the run and `cosign sign` in the bundle form or the `.sig` form; `copy_signatures`)
  - control-plane/tests/blackbox/signatures/keyless.rs and control-plane/tests/fixtures/signatures/podinfo-7.0.0/ (a real public keyless-signed image: the index, the bundle manifest and the Sigstore bundle, 13 kB)
  - control-plane/tests/blackbox/signatures/watch.rs (`WatchedCosign`, a cosign that writes down each call and can hold or refuse `verify`; `Recorder`, a proxy that records each request)
  - control-plane/tests/blackbox/mod.rs, tests/database.rs (new modules)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-10-verify-artifact-signatures-against-trusted-signers.md
  - _bmad-output/planning-artifacts/architecture.md ("Artifact signature verification", Decided 2026-12-20, O6-O10)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-4-11-signed-ledger-checkpoints.md (the earlier convention)
  - resources/knowledge test-quality.md, test-levels-framework.md (read); the other fragments of step 1 by outline only (Playwright patterns; this story adds no Playwright test body)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'The trust configuration, the result states and their names, the signature formats, the artifact types in scope and the delivery of the Sigstore trusted root are recorded as an amendment to architecture.md and approved before implementation' }
  - { id: AC-2, idSource: generated, text: 'In Settings → Policy (admin only) or Helm values an admin adds or removes public keys and keyless identities; the default is none, so a default install verifies nothing and says so; each change is a new policy version in the ledger; analysts and auditors see the policy read-only with no edit control' }
  - { id: AC-3, idSource: generated, text: 'At discovery and at each policy change the control plane runs the pinned cosign through tools, with the signatures of the same registry and the connection credentials never in argv, and records the result with the signer, the policy version, the cosign version and the check time in the ledger; a policy change does not rescan SBOMs' }
  - { id: AC-4, idSource: generated, text: 'In air-gapped mode a key verification makes no network call and a keyless verification uses only the offline trusted root; no call to public Fulcio, Rekor or the Sigstore TUF repository, proven by the Story 1.2 air-gap test' }
  - { id: AC-5, idSource: generated, text: 'In Software detail "Signed" reads "Yes" for a verified trusted signature and plain words for every other state, with the signer and the check time in the technical details; never hidden, never a severity colour; a type that is not checked says so, never "No"' }
  - { id: AC-6, idSource: generated, text: 'A tampered image, a signature by a removed key and a keyless identity that does not match are not "verified", proven by tests' }
  - { id: AC-7, idSource: generated, text: 'GET /api/v1/artifacts/{id} includes the signature result: state, signer, trust-policy version, cosign version and check time' }
---

# ATDD checklist: Story 4.10, verify artifact signatures against trusted signers

The Rust tests run the built `armoury` binary as a black box against a migrated test database, the
registry stub and the real pinned cosign (3.1.6). The real `cosign sign` makes each key signature
at run time and pushes it to the stub, so no private key and no hand-made signature is in the
repository. The keyless case is a committed copy of a real public signature. A unit test against
`inventory::signatures` stops the build before the module exists, so Build writes those. No test
uses `#[ignore]`, `test.skip` or a fixed sleep.

## Acceptance criteria and tests

| AC | Tests | Level |
| --- | --- | --- |
| AC-1 decisions recorded | Manual: `architecture.md` "Artifact signature verification", "Decided 2026-12-20" (O6-O10) and the closed FR32 gap; the spec Change Log has the approval. The tests below use those decisions as the contract. | manual |
| AC-2 none by default | `signature_policy.rs` `a_default_install_has_no_policy_and_checks_nothing` (version 0, source `settings`, no signer; an image with a real signature reads `no_policy`; no `cosign verify` call; no ledger entry). `chart-signatures.test.mjs` `no signer is trusted unless a value names one` (default and air-gapped). `policy.test.ts` `with no signer the panel says that nothing is checked, and an admin gets both add forms`. | DB, chart, component |
| AC-2 admin changes, versions in the ledger | `signature_policy.rs` `a_policy_change_is_a_ledgered_version_and_needs_admin` (every role reads; 401 without a session; 403 for analyst and auditor; version 1 with the fingerprint, `changed_at`, `changed_by`; one `signature.policy.changed` entry with the actor; 409 for a version that is not current; the same signers write nothing; a keyless signer is version 2; none is version 3; `inventory.signature_policies` keeps each version with its full list). `signature_policy_refusals.rs` `a_bad_signer_is_refused` (12 bodies: no PEM, Ed25519, P-384, a private key, no key, an empty issuer, an empty subject, no subject, an unknown kind, two duplicates, a bad signer beside a good one: each 400 `invalid_request`; nothing stored; no line of the private key in a table or the log; the control: the good signers are version 1). | DB |
| AC-2 Helm values | `signature_policy.rs` `a_helm_policy_is_read_only` (the list is version 1, source `helm`, in the ledger; an image signed by another key is `untrusted`; `PUT` is 409 for an admin and 403 for an analyst; a start with the same list is no new version; a changed list at a start is version 2 and the image is checked again: `verified`). `chart-signatures.test.mjs` `the trusted signers of the value reach the control plane as that list`, `the README documents both values and the hosts that a signature check never calls`. | DB, chart, file check |
| AC-2 read-only for analysts and auditors | `policy.test.ts`: `every role reads each signer: a key by its fingerprint, a keyless signer by subject and issuer`, `analysts and auditors get no add or remove control; an admin can remove each signer`, `a policy from the Helm values is read-only for an admin too, and names the value`, `a save sends the version that it replaces and the full signer list`, `a refused save throws the API reason, for the inline error`. | component |
| AC-3 discovery, result in the ledger | `signature_checks.rs` `discovery_checks_with_cosign_and_ledgers_the_result` (a Bearer registry; one image signed in the bundle form and one in the `.sig` form: `verified` with the key fingerprint, policy version 1, the pinned cosign version and a check time; one `artifact.signature_checked` entry each with `tool_versions.cosign`; an unsigned image and an unsigned Helm chart: `not_signed`, with an entry; the referrers index and the `.sig` manifest: `not_checked`, no entry; four entries in all; no password and no token in the log). | DB |
| AC-3 policy change, no SBOM | `signature_checks.rs` `a_policy_change_rechecks_without_an_sbom_job` (`no_policy` and no entry before a policy; versions 1 and 2 each check both images again; a package-feed version stays `not_checked` with no entry; the SBOM jobs, the scan jobs and the `sbom.generated`, `scan.completed` and `artifact.discovered` entries are the same as before the changes; a new enumeration of known digests checks nothing). | DB |
| AC-3 Check again (DW-184) | `signature_detail.rs` `check_again_checks_the_signature_again` (`not_signed`; signed after the discovery; `POST .../checks` as an analyst; `verified`; the ledger has both states). | DB |
| AC-3 credentials never in argv | `signature_cosign_calls.rs` `the_registry_password_reaches_cosign_only_in_its_docker_config` (a Basic registry that refuses a call without the password; the reference is `<authority>/<repo>@<digest>`; no password and no `--registry-*` flag in argv; the environment is exactly `DOCKER_CONFIG`, `HOME`, `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`, `TMPDIR`; the three folders are one folder below the server's `TMPDIR`; `config.json` has `auths.<authority>.auth` only; the folder is gone after the call; no table and no log line holds the password). | DB |
| AC-4 no call beyond the registry | `signature_cosign_calls.rs` `cosign_reaches_only_the_registry` (air-gapped mode; a key signer and a keyless signer; both images `verified`; each `verify` call has `--trusted-root`, proxies on a closed loopback port, `NO_PROXY` the registry authority, exact identity flags and no `-regexp` flag; the recording proxy, which stands in for the closed port, sees no request; the control: the same cosign without `--trusted-root` asks the proxy for `tuf-repo-cdn.sigstore.dev:443`). `web/e2e/airgap.spec.ts`: `fulcio.sigstore.dev:443`, `rekor.sigstore.dev:443` and `tuf-repo-cdn.sigstore.dev:443` are in `BLOCKED` (the Story 1.2 air-gap test; `ci:e2e` only). | DB, e2e |
| AC-4 trusted root (O8) | `signature_trusted_root.rs` `a_replaced_trusted_root_is_the_only_trust_anchor` (a root from the setting that trusts nobody: the right keyless identity is `untrusted`; the control: after a restart with the built-in root, Check again gives `verified`). `chart-signatures.test.mjs` `a trusted root of the value replaces the built-in one`. | DB, chart |
| AC-5 Signed row | `software-signature.test.ts`: `%s reads its plain words` (seven states, no severity colour class), `only a verified signature reads "Yes"`, `a type that is not checked says so, and never "No"`, `a verified signature names its signer, the check time, the policy version and the cosign version`, `a keyless signer reads as its subject and issuer`, `a failed check gives its reason; a signature that is missing or not trusted gives its check`, `a state without a check has no technical details`. | component |
| AC-5 a failure is never hidden (D4) | `signature_failures.rs`: `a_registry_failure_is_failed_with_its_reason_and_retried` (cosign's real "connection refused" text with the password in it: `failed` with the reason, no password in the reason, a table or the log; the job waits after attempt 1 of 5; after the fault the retry is `verified` and the reason is gone), `an_answer_that_is_no_verification_is_never_verified` (exit 0 without an answer, then exit 3 with an unknown text, for an image that the trusted key really signed: `failed` each time; no `verified` and no `not_signed` entry; the control: the real cosign gives `verified`). | DB |
| AC-6 tampered, removed key, keyless mismatch | `signature_refusals.rs`: `a_tampered_image_is_not_verified` (the signature of one digest served for another, in the bundle form and in the `.sig` form: `untrusted`; the signed digests: `verified`), `a_removed_key_is_not_verified` (`verified`; the policy drops the key: `untrusted`; the issue counts do not change; no signer: `no_policy`), `a_keyless_identity_that_does_not_match_is_not_verified` (another subject: `untrusted`; the exact identity: `verified` with `<subject> (<issuer>)`; another issuer, `.*`, a pattern in the subject and a key signer: each `untrusted`). | DB |
| AC-7 the detail | `signature_detail.rs` `the_detail_carries_the_signature_result` (`no_policy` with the state only; `pending` while cosign runs for the current version; `verified` with signer, policy version, cosign version and check time for auditor, analyst and admin; after a policy change `pending` again without the older result; then `verified` under version 2). | DB |

Not covered here, and why (Build writes them with the code):

- `inventory/signatures` unit tests: the D4 classifier on the cosign texts below, the argv and the
  Docker config of a call, the policy validation. The black-box tests cover each from outside.
- The inline error of a failed save in the panel, and a save at each add or remove: the component
  tests render on the server, so they see no click. `savePolicy` throws the API reason.
- The mode `0700` of the run folder, and `cosign version --json` one time at the start.
- An upload (`filesystem`): no such artifact row exists yet.
- The policy after the Helm list becomes empty again: the amendment does not say what it is.
- `mise run e2e` and the air-gapped e2e: the new hosts are data of an existing test; `ci:e2e` runs it.

## Red-phase evidence (2026-12-20, before any implementation)

- The database tests, by the steps of `check:test-db` (an AGE Pod of this run, a port-forward,
  `cargo nextest run --profile ci-db --locked -E 'test(/^signature_/)'`): 16 run, 16 fail. 13 fail
  at the first policy call with `/api/v1/signature-policy: {"error":{"code":"not_found",...}}`
  (404 where 200 was expected). `a_bad_signer_is_refused` fails with 404 where 400 was expected.
  `the_detail_carries_the_signature_result` and `a_policy_change_rechecks_without_an_sbom_job` got
  past the signing, the connection and the SBOM, and fail on `signature`: `null` where `no_policy`
  was expected. The Pod is deleted.
- `vitest run`: 621 run, 605 pass, 16 fail. `software-signature.test.ts`: 10 of 13 fail
  (`expected 'Not checked yet' to be 'Yes'` and so on; no technical details). `policy.test.ts`: 6 of
  6 fail (`./+page.svelte exists: expected [] to include './+page.svelte'`, the same for `./policy.ts`).
- `check:test-tasks`: 128 run, 124 pass, 4 fail. Three are the new chart tests (no
  `ARMOURY_SIGNATURES_TRUSTED_SIGNERS`, no `ARMOURY_SIGNATURES_TRUSTED_ROOT`, `README documents
  control-plane.signatures.trustedSigners`). The fourth is `workflows.test.mjs` on the stray
  `shellcheck` shim of this workstation (DW-136, open, not from this change); it passes with
  `MISE_SHELLCHECK_VERSION=0.12.0`.
- Tests that pass now and stay as guards: `pending reads its plain words` (today's words are the
  words of `pending`), `only a verified signature reads "Yes"`, `a state without a check has no
  technical details`, and the chart test `no signer is trusted unless a value names one`. The three
  hosts in `airgap.spec.ts` are blocked today too.
- Regression of the changed registry stub: 53 database tests that use it pass (`connections`,
  `enumeration`, `enumeration_failures`, `evidence_coverage`, `evidence_credentials`, `feed_findings`,
  `keyring_rotation`, `oci_artifacts`, `onboarding`, `onboarding_runs`, `sbom`, `sbom_failures`,
  `sbom_runs`, `scan`, `software_check`). `check:test-rust`: 448 pass.
- `check:rust` (rustfmt, clippy `-D warnings`, `cargo deny`), `check:lob`, `check:pins`,
  `check:secrets`, Prettier, ESLint and `svelte-check`: clean. `check:web` is red only at `vitest`.
- Dev deployment (`mise run dev`, `/readyz` and `/api/v1/readyz` 200): sign-in as the bootstrap
  admin 201; `GET /api/v1/signature-policy` answers 404 `not_found`; `GET /api/v1/artifacts/{id}`
  (one of 474 artifacts) has no `signature` field; `/settings/policy` serves the app (the empty
  panel). No browser looked at the Signed row: the component test reads the same markup.

## Checks that the tests can pass and can fail

- **The stub takes the real `cosign sign`.** A throwaway probe (never committed) ran the helpers
  against a Basic, a Bearer and an anonymous stub. cosign 3.1.6 pushed the bundle form (two blob
  uploads with a chunked `PATCH`, the bundle manifest by digest, then a referrers index under the
  tag `sha256-<hex>`, because the stub has no referrers API) and, with `--new-bundle-format=false`,
  the `sha256-<hex>.sig` tag. The real `cosign verify --key` verified both with the right key
  (exit 0, a JSON answer that names the digest) and refused another key.
- **The keyless fixture verifies offline.** `ghcr.io/stefanprodan/podinfo:7.0.0`
  (index `sha256:c65807f0...`, bundle manifest `sha256:ef73c4c4...`), served by the stub:
  `cosign verify --trusted-root <root> --certificate-identity <SUBJECT> --certificate-oidc-issuer
  <ISSUER>` exits 0 with the proxies on a closed port and with the recorder as the proxy (no
  request). The root was `targets/trusted_root.json` of `sigstore/root-signing` at commit
  `c9bda74ad2221f938f7d2e0295ca3aad2da710a8` (SHA-256 `6494e21ea73fa7ee769f85f57d5a3e6a08725eae1e38c755fc3517c9e6bc0b66`).
  `keyless.rs` refuses a fixture file whose digest changed.
- **A swapped signature fails.** `copy_signatures` made each form a signature of a third digest; the
  real cosign refused both.
- **The recorder sees a Sigstore call.** Without `--trusted-root` the same keyless command sent
  `CONNECT tuf-repo-cdn.sigstore.dev:443` to the recorder five times.
- **The watched cosign records what the tests read.** A direct call gave the arguments one per
  line, the six variables (the shell's own `PWD`, `OLDPWD`, `SHLVL` and `_` removed) and the text
  of `config.json`; `refuse(3, text)` gave exit 3 with that text and no stdout; `refuse(0, "")`
  gave exit 0 with nothing; `allow` ran the real cosign again.
- **The set-up runs on today's binary.** A second throwaway probe ran the shared start in
  air-gapped mode with a Bearer stub: the signed images, the swapped tags, the Helm chart and the
  podinfo fixture were enumerated (podinfo's index as `image`, each referrers index as
  `oci_artifact` `application/vnd.dev.sigstore.bundle.v0.3+json`, the `.sig` manifest as
  `oci_artifact` `application/vnd.dev.cosign.simplesigning.v1+json`); the package row made by SQL
  has a detail; a second enumeration, a restart and Check again (202) work.
- No prototype of the policy, the job or the read rule ran. Every assertion after the first policy
  call is unproven until Build.

## Notes for Build

- **Names that the tests define** (the spec gives none; change a name in the test and add a Change
  Log line when the code needs another one):
  - `ARMOURY_SIGNATURES_TRUSTED_SIGNERS`: the Helm list as JSON, with the Helm key names
    (`[{"kind":"key","publicKey":"<PEM>"},{"kind":"keyless","issuer":"...","subject":"..."}]`). The
    API uses `public_key`. An absent variable or `[]` is "no Helm policy".
  - `ARMOURY_SIGNATURES_TRUSTED_ROOT`: the trusted root document itself (JSON text); absent or empty
    is the built-in root. `ARMOURY_TEST_COSIGN` (Story 4.5) names the cosign of a test.
  - Ledger payloads: `artifact.signature_checked` has `state`, `signer` and `policy_version`, the
    subject `artifact:<id>` and `tool_versions.cosign`; `signature.policy.changed` has `version` and
    each key fingerprint, and the actor `user:<id>` for a change in the panel.
  - `changed_by` is the user name (`admin-user` in the tests). A bad signer is 400
    `invalid_request`. A 409 has an error envelope; its code is free.
  - The check is one River job for each artifact and trigger, with `artifact_id` in its arguments,
    `max_attempts` 5 and a kind other than `inventory.sbom` and `scan.artifact`.
  - `inventory.signature_policies(version, source, signers jsonb)`, one row for each version.
  - Web: `settings/policy/+page.svelte` reads the query `policyKey`; `settings/policy/policy.ts`
    exports `policyKey` and `savePolicy(body, fetch)`. The remove buttons start with "Remove". The
    Signed value is the `<dd>` after the `<dt>` "Signed"; the technical details are a `<details>`
    with the summary "Technical details" in that `<dd>`.
- **`policy.test.ts` loads the panel through `import.meta.glob`**, so `svelte-check` and the other
  tests stay green before the files exist. Build can change it to plain imports.
- **cosign 3.1.6 texts for the D4 classifier** (seen in the probes; stderr, last line without the
  `error during command execution: ` prefix):

  | Case | Exit | Text |
  | --- | --- | --- |
  | verified | 0 | stdout is a JSON array; `critical.image.docker-manifest-digest` is the digest |
  | no signature | 10 | `Error: no signatures found` |
  | another key, bundle form | 1 | `no matching attestations: failed to verify signature: could not verify envelope: accepted signatures do not match threshold, Found: 0, Expected 1` |
  | another key, `.sig` form | 12 | `no matching signatures: invalid signature when validating ASN.1 encoded signature` |
  | swapped, bundle form | 1 | `no matching attestations: failed to verify signature: provided artifact digest does not match any digest in statement` |
  | swapped, `.sig` form | 12 | `no matching signatures: invalid or missing digest in claim: sha256:...` |
  | keyless, another subject | 1 | `no matching attestations: failed to verify certificate identity: no matching CertificateIdentity found, last error: expected SAN value "...", got "..."` |
  | keyless, another issuer | 1 | the same, `expected issuer value "...", got "..."` |
  | key signer, keyless signature | 1 | `no matching attestations: expected key signature, not certificate` |
  | keyless signer, key signature (bundle) | 1 | `no matching attestations: failed to verify log inclusion: not enough verified log entries from transparency log: 0 < 1` |
  | keyless signer, key signature (`.sig`) | 12 | `no matching signatures: x509: unsupported public key type: <nil>` |
  | keyless, a root that trusts nobody | 1 | `no matching attestations: failed to verify log inclusion: not enough verified log entries from transparency log: 0 < 1` |
  | registry closed | 1 | `Error: Get "https://<authority>/v2/": dial tcp <authority>: connect: connection refused; Get "http://..."` |
  | registry refuses the credentials | 1 | `Error: GET http://<authority>/v2/<repo>/manifests/sha256-<hex>.sig: UNAUTHORIZED: UNAUTHORIZED` |
  | no `--trusted-root`, no Sigstore | 1 | `Error: setting trusted material: getting trusted root from TUF ...` |

  Exit 1 is both "not trusted" and "could not run", so the text decides. `a_replaced_trusted_root...`
  expects `untrusted` for the "not enough verified log entries" text.
- **One `cosign verify` call for each signer.** `--key` with `--insecure-ignore-tlog` also accepts
  `--trusted-root` (the probe passed both). `--allow-http-registry` is needed for the `http` stub.
- **The Docker config.** `{"auths":{"<authority>":{"auth":"<base64 user:password>"}}}` works for a
  Basic registry and `{"auths":{"<authority>":{"registrytoken":"<token>"}}}` for a Bearer one. The
  credentials test expects `auth` for the Basic stub.
- **Go never sends a loopback address to a proxy**, whatever `NO_PROXY` says. So the stub cannot
  show a missing `NO_PROXY`; the tests read it from the recorded environment.
- **Existing tests that Build must update**: `software-detail.test.ts` (`Info names a %s from a %s
  connection in words` expects `Signed Not checked yet`) and `software-fixtures.ts` `DETAIL` (the
  required `signature`).
- **File sizes**: `registry_stub.rs` is 450 lines (405 before). New stub routes belong in
  `registry_push.rs`. `oci_artifacts.rs` and `registry/media.rs` are unchanged, so DW-105 and DW-106
  stay as they are. DW-169: 16 more database tests, each about 70 to 90 s in a run of 16.
- **Dev deployment check for Build**: the spec's manual check (a public key in Settings → Policy and
  a podinfo image) uses the image of the fixture; its identity is in `keyless.rs`.
