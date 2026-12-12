---
stepsCompleted:
  - step-01-preflight-and-context
  - step-02-generation-mode
  - step-03-test-strategy
  - step-04-generate-tests
  - step-04c-aggregate
  - step-05-validate-and-complete
lastStep: step-05-validate-and-complete
lastSaved: '2026-12-12'
storyId: '4.5'
storyKey: 4-5-offline-feed-bundle-format-and-creation
storyFile: _bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md
atddChecklistPath: _bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md
change: qrozsntq (test(story-4.5): add acceptance tests; the tests, the cosign pin, this checklist and the spec records)
detectedStack: fullstack (Rust control plane, PostgreSQL, Helm chart, SvelteKit); this story is backend only
generationMode: AI generation from the spec ACs, the I/O matrix and architecture "Offline feed bundles" (unattended)
executionMode: sequential (one writer; no subagent)
tddPhase: RED (real failing tests, no #[ignore]; team override in _bmad/custom/bmad-testarch-atdd.toml)
generatedTestFiles:
  - control-plane/tests/bundle_create.rs
  - control-plane/tests/bundle_create_refusals.rs
  - control-plane/tests/bundle_signing.rs
  - control-plane/tests/bundle_verify.rs
  - control-plane/tests/bundle_scope.rs
supportFiles:
  - control-plane/tests/blackbox/bundle/mod.rs (the pinned cosign, key pairs, `armoury bundle` runs with stdout and stderr apart, `Operator`, `Fleet`)
  - control-plane/tests/blackbox/bundle/sources.rs (the five sources as stubs with what each publishes, a fleet scope manifest)
  - control-plane/tests/blackbox/bundle/archive.rs (tar entries with their offsets, the manifest, the layout checks of every bundle, zip members)
  - control-plane/tests/blackbox/mod.rs, tests/standalone.rs, tests/database.rs (new modules)
  - control-plane/tests/enrichment_osv.rs (`fleet` and `REMOVED_ALIAS` are `pub(crate)`; no test changed)
  - mise.toml, mise.lock (`"github:sigstore/cosign" = "3.1.6"`: the tests run the real cosign from `PATH`)
inputDocuments:
  - _bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md
  - _bmad-output/planning-artifacts/architecture.md ("Offline feed bundles", items 1 to 8)
  - project-context.md, _bmad/custom/story-lifecycle.md, _bmad/custom/jj-vcs.md, _bmad/custom/linear-workflow.md
  - _bmad-output/test-artifacts/atdd-checklist-3-4-https-long-poll-fallback-for-locked-down-networks.md (the earlier convention)
acceptanceCriteria:
  - { id: AC-1, idSource: generated, text: 'The bundle format (manifest, contents, versioning, signature scheme) is recorded as an amendment to architecture.md and approved by the user before implementation' }
  - { id: AC-2, idSource: generated, text: '`armoury bundle create` on a connected machine produces one archive with the Grype DB and the KEV, EPSS, OSV and CNA snapshots, and a manifest with each component source, version, retrieved_at and checksum; CVE List as daily deltas against the named base (a full snapshot only without a base); OSV in the configured mode' }
  - { id: AC-3, idSource: generated, text: 'In fleet-scoped mode the operator supplies a scope manifest from `armoury bundle scope` (CVE IDs and package coordinates only, no credentials or internal hostnames), and the bundle command uses it' }
  - { id: AC-4, idSource: generated, text: 'The manifest is signed with cosign and a matching offline verification command is printed; the `signing` module exists; the pinned cosign is in the control-plane image, verified against its published checksum' }
  - { id: AC-5, idSource: generated, text: 'A bundle that is tampered with (any byte of any component or the manifest) fails verification, proven by a test' }
---

# ATDD checklist: Story 4.5, offline feed bundle format and creation

The tests run the built `armoury` binary as a black box. A unit test against `signing` or
`feeds::bundle` stops the build before the modules exist, so Build writes those. The sources are the
stubs of Stories 4.1, 4.3 and 4.4, and cosign is the real pinned binary (key pairs are made at run
time; no key is in the repository). `create` and `verify` get no database and no object store setting.
No test uses `#[ignore]` or a fixed sleep.

## Acceptance criteria and tests

| AC | Tests | Level |
| --- | --- | --- |
| AC-1 format recorded | Manual: `architecture.md` "Offline feed bundles"; the spec Change Log has the approval. The tests below use items 2 to 7 as the contract. | manual |
| AC-2 one archive and its manifest | `bundle_create.rs`: `a_fleet_bundle_holds_every_feed_with_its_manifest` (entry order, regular files, the manifest fields, five components with source, version, times and files; each listed size and SHA-256 equals its entry; `scope` with the scope file's checksum; the bytes of each source), `without_a_scope_the_bundle_is_complete` (no `--scope`, no `--out`: the default file name from `created_at`, `scope` null, the baseline with the published checksum, `all.zip` with every record, no fleet call), `a_current_base_carries_no_cve_list_file` (the matrix row "Base current") | binary, stubs |
| AC-2 CVE deltas and OSV mode | The fleet test: `kind: delta`, `base`, the version of today, the two delta files in day order; OSV `mode: fleet`, a zip of `<id>.json` in ID order with the served bytes, the version of the newest `modified` | binary, stubs |
| AC-2 failures | `bundle_create_refusals.rs`: `a_failed_source_leaves_no_bundle` (HTTP 500, an EPSS score out of range, a Grype DB checksum mismatch, a missing older delta, a bad OSV `modified`, a wrong key password: exit not 0, the component and the reason on one stderr line, an empty output folder; then the control), `air_gapped_refuses_to_create` (no request at all; then the control) | binary, stubs |
| AC-3 scope manifest | `bundle_scope.rs` `the_scope_lists_only_vulnerability_ids_and_package_coordinates` (`test-db`; the application login, `ARMOURY_AIR_GAPPED=true`): stdout is the manifest only; exactly seven fields; purls without qualifiers and subpath, Alpine by release; the aliases of findings in scope; no registry host, qualifier, removed artifact or credential in the manifest or on stderr; `--out`; `full` mode with empty lists; then `create` takes the exported file and asks OSV for exactly its packages | database, binary |
| AC-3 used by create | `bundle_create.rs` `fleet_osv_asks_only_for_the_scope` (the two packages and one second page; one GET for each listed record and each scope ID, one of them a 404; no `all.zip`, no baseline; a record of a package outside the scope is not in the bundle); `bundle_create_refusals.rs` `a_bad_scope_is_refused_before_any_download` (12 bad scopes and a missing file: no request; then the control) | binary, stubs |
| AC-4 signature and printed command | `bundle_signing.rs`: `the_manifest_is_signed_and_the_printed_command_verifies` (stdout: the bundle, each component with its version, the last line `armoury bundle verify --key <.pub> <bundle>`, which runs with exit 0; `cosign verify-blob` with the item 7 flags verifies the manifest behind a dead proxy and refuses a changed manifest; a v0.3 Sigstore bundle with a key hint, no certificate, no log entry), `the_key_password_reaches_cosign_only_through_its_environment` (a recording cosign: the item 6 and 7 flags, no password in the arguments or the output, no control-plane variable in cosign's environment); `bundle_create_refusals.rs` `create_needs_the_key_password_in_the_environment` (unset: refused before any request; empty: a key without a password signs) | binary, real cosign |
| AC-4 image | `bundle_signing.rs` `the_image_and_the_gate_pin_the_same_cosign` (the Dockerfile version and both sums equal `mise.toml` and `mise.lock`; `sha256sum -c`; the dev and final images copy it) | file check |
| AC-5 tamper | `bundle_verify.rs`: `any_changed_byte_fails_verification` (the first, middle and last byte of each of the 8 entries, and one byte of each signature field: 28 or more changed bundles; each run names the entry), `an_added_removed_or_repeated_entry_fails` (a component file removed, the signature removed, a file repeated, an unlisted file, a link, a `..` path, an absolute path), `another_key_fails` (another public key; a manifest that an attacker signed again with a key of their own) | binary, real cosign |

Not covered here, and why (Build writes them with the code):

- `feeds/bundle/tests.rs`: the CVE plan cases that need a clock or a missing delta of yesterday (a 404 on
  yesterday's delta ends the list; a base more than 30 days old takes a baseline), the manifest rules
  on a signed manifest (unknown `format`, `format_version`, component name or field), the scope caps.
- `signing/tests.rs`: the error cases of `sign_blob` and `verify_blob` (a timeout, a missing cosign).
- The bundle size of a real fleet bundle ("low hundreds of MB"): the manual check on `mise run dev` in
  the spec, and DW-152 for the bundle without a scope.
- The image build: `the_image_and_the_gate_pin_the_same_cosign` reads the Dockerfile; CI builds it.
- The size that `create` prints: the spec gives no format for it.

## Red-phase evidence (2026-12-12, before any implementation)

- `cargo nextest run --profile ci --workspace --locked` (the `test-rust` step): 368 run, 354 pass,
  14 fail. The 14 are the new tests. 13 fail on `Error: unknown command "bundle"; use ...`; the image
  test fails on `the control-plane image installs cosign 3.1.6`. Each test got past its setup: the
  stubs started and cosign made the key pairs.
- `bundle_scope.rs` (the steps of `check:test-db` by hand: an AGE Pod of this run, a port-forward,
  `--profile ci-db` with a filter): 3 run, 1 fail, 2 pass. The new test fails on the first
  `armoury bundle scope` (`unknown command "bundle"`). The two `enrichment_osv` tests, whose helper
  is now `pub(crate)`, pass. The Pod is deleted. This run was before the last edit of the test (the
  comparison of `vulnerability_ids`, below the failing line); the edited file compiles and clippy is
  clean.
- `check:rust` (rustfmt, clippy `-D warnings`, `cargo deny`), `check:pins`, `check:lob` and
  `check:secrets`: clean. `check:test-tasks`: 112 pass with `MISE_SHELLCHECK_VERSION=0.12.0`; without
  it one test fails on the stray `shellcheck` shim of this workstation (DW-136, open, not from this
  change).
- Dev deployment (`/readyz` 200): in the control-plane Pod, `armoury bundle scope` answers
  `unknown command "bundle"`, and `cosign` is not on `PATH`.

## Checks that the tests can pass and can fail

- cosign 3.1.6 flags, tried with a cleared environment and a proxy on a closed port:
  `generate-key-pair --output-key-prefix` (also with an empty `COSIGN_PASSWORD`), `sign-blob --key
  --use-signing-config=false --tlog-upload=false --bundle` and `verify-blob --key --bundle
  --insecure-ignore-tlog=true`. All work with no network; cosign writes nothing to `HOME`.
- A throwaway probe (never committed) made a tar file with `tar::Builder` and ran the helpers of
  `bundle_verify.rs` on it. The entry offsets point at the data. The raw parts, put together again,
  equal the file. Each made entry (an unlisted file, a link, a `..` path, an absolute path, a replaced
  signature) parses as its case says. The signature positions were 0, 53, 128, 191, 246, 332 and 382
  of 383 bytes.
- The same probe ran `cosign verify-blob` for each changed position. Cosign still verified the
  changes at 53 (`v0.3` to `v0.2`) and 128 (the hint). An earlier loop over all 383 bytes found the
  same two regions and the last base64 character of the signature. So `any_changed_byte_fails_verification`
  cannot pass with cosign alone (see "Notes for Build").
- The scope test seeds the database with the `fleet` helper of `enrichment_osv.rs`. The passing test
  `osv_fleet_scope_asks_for_sbom_packages_and_finding_aliases` shows that this seed gives the three
  queries and the two aliases that the scope test expects.
- Each refusal has a control on the same stubs, keys and folders: the same command without the fault
  ends with exit 0. Before the code, a refusal assertion can pass for the wrong reason (`unknown
  command` is also a failure); the reason line or the control then fails the test.
- No prototype of `create`, `scope` or `verify` ran. The expected values come from the stub code and
  the online parsers; they are unproven until Build.

## Notes for Build

- **The signature file needs a strict check (T1, T5).** `cosign verify-blob` does not compare
  `verificationMaterial.publicKey.hint` with the key, accepts `v0.2` for `v0.3` in `mediaType`, and
  ignores the unused bits of the last base64 character. The tamper test changes one byte in the hint
  and in the version, so `verify` must refuse them itself: the exact `mediaType`, a hint equal to
  base64(SHA-256(DER of the public key)) and canonical base64 (decode, encode, compare). An ECDSA
  signature has a second valid form (`s` and `n - s`), which no check finds; do not claim more than
  the manifest and component binding for an attacker. If the signature file leaves the rule, change
  architecture item 7 and the test, with a Change Log line.
- The tests fix these interfaces. Correct a test with a Change Log reason.
  - `create` and `verify` run with no `ARMOURY_DB_*` and no `ARMOURY_S3_*` variable. `create` gets the
    `ARMOURY_TEST_*` URLs, `ARMOURY_TEST_COSIGN` and `COSIGN_PASSWORD`; `verify` gets
    `ARMOURY_TEST_COSIGN` only.
  - `bundle scope` writes the manifest and nothing else to stdout. `main.rs` logs to stdout today, so
    the bundle commands need their log on stderr or off.
  - The scope manifest has exactly `format` (`armoury-bundle-scope`), `format_version`, `created_at`,
    `osv_mode`, `cve_list_base`, `packages` and `vulnerability_ids`. A package is the `Query::json(None)`
    value. `create` refuses an unknown field in a package too, a purl with `?` or `#` or without a
    version, an empty ID and an ID with `/`.
  - The manifest has exactly `format`, `format_version`, `created_at`, `created_by`, `scope` and
    `components`. `created_at`, `published` and `retrieved_at` are RFC 3339 times. `created_by` holds
    the crate version. Each file path starts with `components/<name>/`. The tar entries after the two
    manifest entries are the listed files in manifest order.
  - `source`: the Grype archive URL, the KEV URL, the dated EPSS URL after the redirect, the baseline
    URL, the `all.zip` URL. For CVE List deltas and fleet OSV the test asks only for the configured
    URL as a prefix.
  - Fleet OSV: member names `<id>.json` in byte order of the ID; a member holds the bytes that
    `GET /v1/vulns/{id}` answered. A base equal to today gives `kind: delta`, `files: []` and no CVE
    List request.
  - A `create` failure has the component's manifest name and the reason on one stderr line (`kev` or
    `epss` with `500`, `grype_db` with `checksum`, `cve_list` with the day of the missing delta, `osv`
    with `modified`, a line with `sign` for a wrong password, `scope` for a bad scope,
    `COSIGN_PASSWORD` when it is unset, `air-gapped` or `ARMOURY_AIR_GAPPED`). The output folder is
    empty after a failure and holds only the bundle after a success.
  - stdout of `create`: the bundle path, a line for each component with its name and version, and the
    verify command as the last line, with the paths as given.
  - A `verify` failure names the entry path on one stderr line; a signature failure names
    `manifest.json`. A removed signature names `manifest.json.sigstore.json`.
  - Dockerfile: `ARG COSIGN_VERSION=3.1.6`, `ARG COSIGN_SHA256_AMD64`, `ARG COSIGN_SHA256_ARM64`,
    `cosign-linux-${TARGETARCH}`, and `COPY --from=cosign /usr/local/bin/cosign /usr/local/bin/cosign`
    two times.
- `mise.toml` and `mise.lock` have the cosign pin already; the lock's Linux sums equal the sums of the
  spec. T1 keeps the Dockerfile stage.
- `the_key_password_reaches_cosign_only_through_its_environment` puts a shell script in
  `ARMOURY_TEST_COSIGN` that calls `/usr/bin/env` and `/usr/bin/cut`.
- The tests compute today (UTC) one time. A run across midnight UTC can fail, as the Story 4.4
  catch-up tests can.
- T8: the AGENTS.md layout needs `src/signing/` and `feeds/bundle/` only, as the spec says. It lists
  no test folder of the control plane.
- File sizes: `bundle_create_refusals.rs` 284 lines, `blackbox/bundle/mod.rs` 276, `bundle_signing.rs`
  256, `bundle_verify.rs` 250, `bundle_create.rs` 244, `blackbox/mod.rs` 491 (DW-80).
- Linear: INF-54 is In Progress and the manifest has no ATDD item for Story 4.5, so this stage made no
  Linear write. The drift gate (`plan --check`) answered exit 0. Tasks T1 to T8 stay `pending` (the
  free issue limit; Reconcile retries).
