---
title: 'Story 4.5: Offline feed bundle format and creation'
type: 'feature'
created: '2026-12-12'
status: 'in-progress'
baseline_commit: 'eb2fee592a54d7efa6887ff2452f75d9467fff06'
route: 'dispatch'
risk: 'high'
review_loop_iteration: 0
code_review: 'passed'
test_review: 'changes-requested'
story_key: '4-5-offline-feed-bundle-format-and-creation'
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-4-context.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** An air-gapped Armoury has no vulnerability DB and no enrichment: nothing carries current intel across the air gap, and the bundle format (ARCH20) was an open gap.

**Approach:** Record the format in `architecture.md` ("Offline feed bundles", 2026-12-12). Add three `armoury bundle` commands: `scope` (in the air-gapped instance, from the database), `create` (on a connected machine, no database: download and validate every source, write the manifest, sign it with cosign, write one tar) and `verify` (offline, for the operator and for Story 4.6). Add the `signing` module and the pinned cosign to the image.

## Acceptance Criteria (from epics.md, Story 4.5)

**Given** the open enrichment-bundle format gap (ARCH20)
**When** this story is planned
**Then** the bundle format (manifest, contents, versioning, signature scheme) is recorded as an amendment to `architecture.md` and approved by the user before implementation.

**Given** a connected machine
**When** the operator runs the documented bundle command (`armoury bundle create`, shipped as part of the control-plane binary or image)
**Then** it produces one archive containing the Grype DB and the KEV, EPSS, OSV and CNA snapshots, with a manifest listing each component's source, version, retrieved_at and checksum (FR10, ARCH20)
**And** CVE List v5 is carried as daily deltas against the base version the manifest names (a full snapshot only when the target instance has no base), and OSV is carried in the instance's configured mode (fleet-scoped by default; full mirror if chosen), so a routine fleet-scoped bundle stays in the low hundreds of MB rather than ~3.5 GB (measured 2026-11-04: Grype DB 190 MB, CVE v5 full 621 MB / delta ~3 MB, OSV full 2.7 GB).

**Given** OSV must be fleet-scoped but the bundle is built on a separate connected machine
**When** the operator creates a bundle
**Then** in fleet-scoped mode they supply a scope manifest exported from the air-gapped instance (`armoury bundle scope`, listing CVE IDs and package coordinates only — no credentials or internal hostnames), and the bundle command uses it.

**Given** an operator signing key
**When** the bundle is created
**Then** the manifest is signed with cosign, and a matching offline verification command is printed (ARCH18)
**And** this story creates the `signing` module (key signing and verification, used for bundles here; Story 4.11 uses it for ledger checkpoints and Story 9.4 extends it to packs), and adds the pinned cosign binary to the control-plane image, verified against its published checksum.

**Given** a bundle
**When** it is tampered with (any byte of any component or the manifest)
**Then** verification fails — proven by a test.

## Boundaries & Constraints

**Always:**
- The format is `architecture.md` → Infrastructure & Deployment → "Offline feed bundles" (items 1-8): tar layout and entry order, `manifest.json` fields and `format_version` 1, component contents, the scope manifest, the cosign flags and the verification steps. Code follows it; a deviation is a Change Log line and an architecture edit.
- Commands (hand-parsed, as `main.rs` does today; no new CLI crate): `armoury bundle scope [--out <file>]` (stdout by default); `armoury bundle create --key <key> [--scope <file>] [--out <file>]`; `armoury bundle verify --key <public key> <bundle>`. Exit 0 on success; on failure a one-line reason on stderr and a non-zero exit.
- `create` refuses to run when `ARMOURY_AIR_GAPPED=true`, and needs `COSIGN_PASSWORD` set (empty for a key without a password); the password goes to cosign through its environment only.
- `create` stages files in a run folder next to the output file and writes `<out>.partial`, then renames it. Any source, validation or signing failure leaves no bundle and removes the staging folder.
- Sources and their test URLs are the ones the online updates use (`ARMOURY_TEST_GRYPE_DB_LISTING`, `ARMOURY_TEST_{KEV,EPSS,CVE_LIST,OSV_API,OSV_ALL}_URL`). Each document passes the online parser before it enters the bundle. The CVE List plan is `cve::next(scope.cve_list_base, today)`: deltas from the base until today, where a 404 on yesterday's delta ends the list and a 404 on an older one fails `create`; a baseline without a scope, with no base or with a base more than 30 days old.
- OSV fleet: querybatch for the scope's `packages` (follow `next_page_token`), then `GET /v1/vulns/{id}` (8 at a time) for each returned ID and each scope `vulnerability_ids` entry; a 404 is a miss, not a failure. The raw JSON of each record goes into a zip of `<id>.json` members in ID order; the version is the newest `modified`, or `created_at` when no record matched. OSV full: `all.zip`, validated record by record.
- `scope` reads with the application login: packages from `records::fleet_purls` turned into `osv::Query` JSON (`Query::json(None)`), aliases of in-scope findings (`IN_SCOPE`), `records::cve_version` and `ARMOURY_OSV_MODE`. In `full` mode the two lists are empty. A purl that `osv::query` cannot read is left out.
- `verify` streams the tar once: it keeps `manifest.json` and its signature, hashes each component entry, runs `cosign verify-blob` (architecture item 7), then checks the manifest rules, each file's size and checksum, and the exact entry set.
- cosign `3.1.6`: Dockerfile stage `cosign` downloads `cosign-linux-${TARGETARCH}` from `https://github.com/sigstore/cosign/releases/download/v3.1.6/`, checks SHA-256 (`amd64` `318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6`, `arm64` `bbb2ebc765f483cf9fac42da8763dddc2b55b350ee12ea0c44a520a6d6d52334`) and runs `cosign version`; copy it into the `dev` and final images. Pin `"github:sigstore/cosign" = "3.1.6"` in `mise.toml` (aqua fails on this workstation) for local runs and tests. Path: `tools::program_from_env("cosign", "ARMOURY_TEST_COSIGN")`.
- Decided (unattended, recommended): `risk: 'high'` (signing and tamper evidence); a bundle without a scope is complete (CVE baseline and full OSV); `create` prints the bundle path, its size, each component's name and version, and then `armoury bundle verify --key <key path with .key replaced by .pub> <bundle path>`; DW-150 is settled by architecture item 8 (no raw documents kept by the instance).

**Never:**
- No import, activation, ledger entry or database write (Story 4.6); `create` and `verify` never open the database.
- No transparency log, TUF, Fulcio or Rekor request; no password, key material or scope content in argv or logs.
- No credentials, connection names, registry hosts or purl qualifiers in a scope manifest.
- Armoury never reads the Grype SQLite schema; `create` does not run `grype db import`.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
| Fleet bundle | scope: base B (2 days old), fleet, packages and IDs | tar with 5 components; `cve_list` delta, base B, 2 files; `osv` fleet zip | N/A |
| Complete bundle | no `--scope` | `cve_list` baseline, `osv` full `all.zip` | N/A |
| Base current | scope base = today | `cve_list` delta, no file, version B | N/A |
| Source fails | KEV 500, bad EPSS, checksum mismatch, old delta 404 | no bundle, no `.partial`, no staging folder | exit non-zero with the source and reason |
| Bad scope | unknown field, purl with `?`, bad ID | refused before any download | exit non-zero |
| Air-gapped | `ARMOURY_AIR_GAPPED=true` | `create` refused, no request | exit non-zero |
| Tampered | one byte changed in any entry; an entry added, removed or repeated | `verify` fails | exit non-zero, names the entry |
| Wrong key | another public key | `verify` fails | exit non-zero |

</frozen-after-approval>

## Code Map

- `control-plane/src/main.rs:61-69` -- hand-written dispatch: add `Some("bundle")` and the usage text; keep logic in `feeds::bundle` (main.rs is 445 lines, 500 is the limit). Reuse the source builders near `main.rs:361-410` (`ARMOURY_TEST_*`) for `create`.
- `control-plane/src/feeds/{listing.rs:45 read_listing,:65 candidate,update.rs:129 download}` -- Grype DB listing, archive URL, streamed download with SHA-256 and 2 GiB cap; widen to `pub(crate)` as needed. Version `"{schema}_{built}"` (`listing.rs:83`).
- `control-plane/src/enrichment/update.rs:128 download,:151 download_file` -- the HTTP helpers (`pub(super)` today); `kev::parse` (`kev.rs:48`), `epss::{gunzip,parse}` (`epss.rs:42,58`), `cve::{next,baseline_url,delta_url,parse,unpack_baseline,records}` (`cve.rs:95-270`), `osv::{query,Query::json,parse,records}` (`osv.rs:77-295`), `osv/fleet.rs:23 listed,:64 fetch` (returns parsed records: keep the raw bytes too), `records.rs:73 cve_version,:99 fleet_purls, IN_SCOPE :23`.
- `control-plane/src/tools/mod.rs` -- `Invocation`/`run` (cleared env, timeout, stderr tail), `program_from_env`, `RunFolder`.
- `control-plane/src/instance/mod.rs:21` -- `air_gapped_from_env()`.
- New `control-plane/src/feeds/bundle/` -- `mod.rs` (commands, `Error`), `manifest.rs` (manifest and scope types, serde, validation), `create.rs` (+ per-source helpers as the file grows), `scope.rs`, `verify.rs`, `tests.rs`. New `control-plane/src/signing/{mod.rs,tests.rs}` -- `sign_blob`, `verify_blob` through `tools::run` (`HOME` set to the run folder), one `thiserror` enum.
- `control-plane/Dockerfile` (stages at :39 and :59 show the pattern; copies at :81-82, :90-91); `mise.toml:26-29`; the pin tests `src/inventory/sbom/tests.rs:231` and `src/scan/tests.rs:56` show the cosign pin test.
- Tests: `control-plane/tests/blackbox/{mod.rs:111-150 Settings,grype_listing.rs,enrichment_stub.rs,records_stub.rs,records_zip.rs,feed_archives.rs}`; declare new files in `tests/standalone.rs` or `tests/database.rs`.
- Docs: `charts/armoury/README.md:339` (air-gapped mode) and `AGENTS.md` layout (`src/signing/`, `feeds/bundle/`).

## Tasks & Acceptance

**Execution:**
- [x] T1 `control-plane/src/signing/{mod.rs,tests.rs}`, `control-plane/Dockerfile`, `mise.toml`, `mise.lock` -- cosign stage and pin, `sign_blob`/`verify_blob`, pin test.
- [x] T2 `control-plane/src/feeds/bundle/manifest.rs` -- manifest and scope types, strict parse (unknown field, version, name), caps, checksum format.
- [x] T3 `control-plane/src/feeds/bundle/create.rs` (+ helpers), visibility in `feeds/` and `enrichment/` -- download and validate the five sources, CVE plan, OSV fleet zip and full mirror, staging, manifest, signing, tar, printed command.
- [x] T4 `control-plane/src/feeds/bundle/scope.rs` -- scope from the database.
- [x] T5 `control-plane/src/feeds/bundle/verify.rs` -- streamed verification.
- [x] T6 `control-plane/src/main.rs` -- `bundle` dispatch and usage.
- [x] T7 tests in the AC-to-test table; stub modes as needed. The ATDD tests below exist and fail; Build adds the unit tests (`feeds/bundle/tests.rs`: CVE plan, manifest rules and caps).
- [x] T8 `charts/armoury/README.md` ("Offline feed bundles": key pair, scope, create with the binary or the image, verify), `AGENTS.md` layout.

**Acceptance Criteria:** as above (epics.md); the I/O matrix lists the edge cases.

**ATDD tests (2026-12-12, failing before the code; `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`):** black-box runs of the `armoury` binary with stubs of the five sources and the pinned cosign. Helpers: `control-plane/tests/blackbox/bundle/{mod.rs,sources.rs,archive.rs}`.
- `control-plane/tests/bundle_create.rs` (AC 2, AC 3): `a_fleet_bundle_holds_every_feed_with_its_manifest`, `without_a_scope_the_bundle_is_complete`, `a_current_base_carries_no_cve_list_file`, `fleet_osv_asks_only_for_the_scope`.
- `control-plane/tests/bundle_create_refusals.rs` (AC 2, AC 3, AC 4): `a_failed_source_leaves_no_bundle`; `air_gapped_refuses_to_create`, `a_bad_scope_is_refused_before_any_download` and `create_needs_the_key_password_in_the_environment` moved to `control-plane/tests/bundle_create_preconditions.rs` at the Code Review.
- `control-plane/tests/bundle_signing.rs` (AC 4): `the_manifest_is_signed_and_the_printed_command_verifies`, `the_key_password_reaches_cosign_only_through_its_environment`, `the_image_and_the_gate_pin_the_same_cosign`.
- `control-plane/tests/bundle_verify.rs` (AC 5): `any_changed_byte_fails_verification`, `another_key_fails`; `an_added_removed_or_repeated_entry_fails` moved to `control-plane/tests/bundle_verify_tar.rs` at the Build review.
- `control-plane/tests/bundle_scope.rs` (AC 3, `test-db` step): `the_scope_lists_only_vulnerability_ids_and_package_coordinates`.

### Review Findings

Code Review, 2026-12-13 (fresh session; range `735f8860`..`143ebdad`, the plan, ATDD and implementation changes; Blind Hunter, Edge Case Hunter, Verification Gap and Acceptance Auditor). The diff has 6,126 lines, so the hunters read it as a source group and a tests group. 1 decision, 19 patches, 4 deferred, 20 rejected. All patches are applied (change `zzmpwpqz`).

- [x] [Review][Decision] The scope manifest can name an internal host inside a package coordinate (AC 3 "no credentials or internal hostnames") — a private Go module path such as `pkg:golang/git.corp.internal/...` goes into `packages[]` and `create` sends it to `api.osv.dev`. AC 3 also says that the scope lists package coordinates, and the Build review decided this as finding 25. Options: keep the coordinates with the README warning (recommended, the Build decision), or leave such packages out through Correct Course. Unattended: the recommended option is taken; nothing changes. For Daniel in the decision report.
- [x] [Review][Patch] `verify` accepts any number of zero blocks after the end marker, so two different files verify as one bundle [control-plane/src/feeds/bundle/verify.rs:195]
- [x] [Review][Patch] The manifest rules do not check the `cve_list` version (a date, and not before the base of a delta) [control-plane/src/feeds/bundle/manifest.rs:126]
- [x] [Review][Patch] `scope.rs` has its data shapes after the code that uses them (AGENTS.md "Contracts at the top") [control-plane/src/feeds/bundle/scope.rs:28]
- [x] [Review][Patch] The whole-second time is written out at its third use [control-plane/src/feeds/bundle/create.rs:62]
- [x] [Review][Patch] Fleet OSV holds every record and the zip in memory with no `ponytail:` marker of the ceiling [control-plane/src/feeds/bundle/sources/records.rs:186]
- [x] [Review][Patch] The README tells the operator to set `ARMOURY_OSV_MODE` (the Pod has no shell), and says nothing about what a kill leaves or how long a complete bundle takes [charts/armoury/README.md:387]
- [x] [Review][Patch] Architecture items 2, 6 and 7 do not record rules that `verify` enforces: the exact tar header, padding and end, the entry and size limits, the compact signature file and the SHA-256 digest (AC 1) [_bmad-output/planning-artifacts/architecture.md:308]
- [x] [Review][Patch] `Run::reason_holds` matches the JSON log lines, so the reason checks of the EPSS-range and wrong-password cases always pass [control-plane/tests/blackbox/bundle/mod.rs:117]
- [x] [Review][Patch] `Run::refused` accepts any non-zero exit, so a panic on hostile tar bytes counts as a refusal [control-plane/tests/blackbox/bundle/mod.rs:112]
- [x] [Review][Patch] No test gives `verify` a manifest that the operator's key signed and that breaks a manifest rule [control-plane/tests/bundle_verify.rs:94]
- [x] [Review][Patch] The `created_at` and header-time check, the name of the first entry and a cut file have no test [control-plane/tests/bundle_verify_tar.rs:82]
- [x] [Review][Patch] The size cap of the signature entry has no test [control-plane/tests/bundle_verify_tar.rs:146]
- [x] [Review][Patch] Only SIGTERM is sent; the interruption test goes on when no download started and can leave the child running [control-plane/tests/bundle_operator.rs:76]
- [x] [Review][Patch] The OSV refusals of `create` (an unsafe ID, an ID listed twice) are never triggered [control-plane/tests/bundle_create_refusals.rs:126] — the "listed twice" case uses a full-mode scope, not a run without a scope: without one the stub's small baseline fails too and the two reasons race
- [x] [Review][Patch] AC 2 "a full snapshot only when the target instance has no base": no scope with a null base reaches `create` [control-plane/tests/bundle_create_plans.rs:18]
- [x] [Review][Patch] `bundle scope` leaving out a rule-breaking alias has no test, and a failed leak assertion prints the secret [control-plane/tests/bundle_scope.rs:118]
- [x] [Review][Patch] The image pin test passes on the `sha256sum -c` of the Syft and Grype stages [control-plane/tests/bundle_signing.rs:261]
- [x] [Review][Patch] `asked.dedup()` hides a repeated OSV fetch, and `assert_layout` sorts the component names before it compares them [control-plane/tests/bundle_create.rs:132]
- [x] [Review][Patch] Test setup repeated past its third use (the cosign-only environment, the signature entry name); `bundle_create_refusals.rs` is 336 lines [control-plane/tests/blackbox/bundle/mod.rs:228]
- [x] [Review][Defer] One missing older CVE List delta fails the whole scoped bundle [control-plane/src/feeds/bundle/sources/records.rs:52] — deferred: the frozen spec says so; the way out is a decision for Daniel (DW-160, Story 4.6)
- [x] [Review][Defer] `create` copies the online validation of the CVE List baseline and the OSV mirror [control-plane/src/feeds/bundle/sources/records.rs:83] — deferred: the Story 4.6 import is the third use (DW-161)
- [x] [Review][Defer] `verify` gives the import only the manifest, and each failure is text [control-plane/src/feeds/bundle/verify.rs:42] — deferred: the import's design (DW-162, Story 4.6)
- [x] [Review][Defer] No bundle command has run in a built image [control-plane/Dockerfile:77] — deferred: DW-158 (Story 4.6) has this review's progress: the built `dev` image holds the pinned cosign 3.1.6 by SHA-256

Rejected:

- SIGHUP (a dropped SSH session) leaves the staging folder (BH, EC): first applied as a patch, then measured and taken out. With a SIGHUP handler, `create` started with SIGHUP ignored (as `nohup` starts it) stopped with "interrupted" at a SIGHUP; a program without a handler runs on. A handler would end a long run that the operator protected with `nohup`. The README names `nohup`, `tmux` and `screen` and what a kill leaves; `bundle_operator.rs::a_hangup_that_the_caller_ignores_does_not_stop_create` pins it (it fails with the handler).
- A file that appears at `--out` during the run is replaced, and two runs share one `.partial` (EC, VG): low; needs two runs to one output name; the Build review rejected it as finding 10.
- `--out` that ends in `/` fails only after the downloads (EC): low; an unusual argument, and the fix is a new guard.
- `ctrl_c()` that cannot register reads as an interruption (EC): low; no such platform in use.
- An argument or `COSIGN_PASSWORD` that is not UTF-8 (EC, two findings): low; not met in normal use.
- A `--key` that is a FIFO is read by the probe (EC): low; not met in normal use.
- An OSV severity with `type: ""` is kept, and one without `score` refuses the record (EC): the whole real `all.zip` parsed with no refusal (Change Log), and the spec keeps the `score` rule.
- The Grype DB is checked by its listed SHA-256 only (EC claim check): the spec forbids `grype db import` in `create`, and architecture item 4 states the check.
- Three plan tests fail if the UTC date changes during the test (EC): low; a few seconds each day.
- `verify` reports each cosign failure as a signature that does not verify (BH): low; the text holds cosign's own reason. The typed error is in DW-162.
- The cosign version is not checked or recorded (BH): low; the Build review settled it as finding 9 (the README names 3.1.6), and `sign_blob` refuses output that is not the expected form.
- The scope cap message names no way out (BH): low; 250,000 packages is far above a real fleet.
- `create` prints nothing until the end (BH): the spec gives a failure one reason line on stderr; the README now gives the time.
- `verify` prints only "verifies" (BH): an addition, not a defect.
- A refused scope names the entry that broke the rule (AA): the reason goes to the operator who holds the file, on the connected machine; it is not a log of the scope.
- The "hidden" list in `bundle_scope.rs` copies fixture values (BH): low; no defect now.
- A signal between `spawn_blocking` and `File::create` can leave `.partial` (EC, VG): low; a window of microseconds, and the fix is a cancel protocol.
- `interrupted` repeats `main.rs::shutdown_signal` (BH): a second use, below the third-use rule.
- `ARMOURY_TEST_COSIGN` can name the verifier (BH): low; the existing pattern of every pinned tool, and who sets the environment controls the process. Noted in DW-162 for the import.

### Test Review Findings

TEA test review (fresh session, unattended, 2026-12-13, change `rkoxlqpw`) of the story's tests in the range `735f88605ef6` to `zzmpwpqz` (`885d059d2e0b`); report `_bmad-output/test-artifacts/test-reviews/test-review-4-5-offline-feed-bundle-format-and-creation.md` (79/100, C, Request Changes). Every test that the `## AC-to-test` table names exists under its exact name, the runner reaches it, and it exercises its AC. 37 of 60 product mutations of this session fail a test; no mutation run found a product defect. Four findings are open at medium, so Build fixes them as ordinary test changes. "Proven" means a mutation run in a copy of the repository: with the product change, every test of the story stays green (the report lists each run by its ID).

- [ ] [TestReview][Fix] TR1 (medium; AC 4 "verified against its published checksum") The image pin test does not hold that the checked file has the pinned sum, or that `cosign version` runs. Proven: `sha256sum /usr/local/bin/cosign >/tmp/cosign.sha256` in place of the `echo "$sum ..."` line (the binary is checked against its own sum), and the stage without `cosign version`, each keep the test green (A9, A9b). Fix: require these stage lines by equality of the trimmed line: `amd64) sum="$COSIGN_SHA256_AMD64" ;; \`, `arm64) sum="$COSIGN_SHA256_ARM64" ;; \`, `echo "$sum  /usr/local/bin/cosign" >/tmp/cosign.sha256; \`, `sha256sum -c /tmp/cosign.sha256; \`, `/usr/local/bin/cosign version` [control-plane/tests/bundle_signing.rs:252; control-plane/Dockerfile:91]
- [ ] [TestReview][Fix] TR2 (medium; AC 5, architecture item 2 "exactly two zero blocks end the file") No case changes a byte in the last zero block. Proven: `Ok(rest.len() == BLOCK)` keeps every test green (A7); `verify` then accepts any 512 bytes as the last block. Fix: one case in the table of `a_changed_header_padding_or_end_fails`: `("a byte in the last zero block", &|bytes| { let at = bytes.len() - 1; bytes[at] = 1; }, &["changed.tar: ", end])` [control-plane/tests/bundle_verify_tar.rs:145; control-plane/src/feeds/bundle/verify.rs:199]
- [ ] [TestReview][Fix] TR3 (medium; AC 2 "each component's source, version, retrieved_at and checksum") `retrieved_at` is only read as a time. Proven: `retrieved_at: now().min(published).to_string()` (each component records its published time) keeps every test green (A1). Fix: in `assert_layout`, assert for each component `created_at <= retrieved_at` and `retrieved_at <= now + 1 s` [control-plane/tests/blackbox/bundle/archive.rs:189; control-plane/src/feeds/bundle/sources/mod.rs:79]
- [ ] [TestReview][Fix] TR4 (medium; Always "writes `<out>.partial`, then renames it", matrix "no `.partial`") No test sees the `.partial` file or its guard: every failure and signal of the tests comes before the tar is written. Proven: `path: out.clone()` (the tar goes to the final name) and the inverted guard `if self.kept` each keep every test green (A3, A2). Fix: (a) a black-box case with a folder at `<out>.partial` before `create`: exit 1, a reason with the `--out` path and `writing the bundle failed`, and the output folder holds only that folder; (b) a unit test of the guard: `write_tar` with a listed path that the staging folder does not hold leaves neither `<out>` nor `<out>.partial` (move the guard, `write_tar` and the rename into one function if necessary) [control-plane/src/feeds/bundle/create.rs:137, :184]
- [ ] [TestReview][Fix] TR5 (low; AC 4, architecture item 6 "`bundle create` writes the compact form") The call of `compacted` in `sign_blob` is held only where the host's cosign writes spaces (linux-amd64; not darwin-arm64). Proven on the workstation: `let compact = read(signature)?;` keeps all 36 tests green (S11). Fix: a `create` run through a wrapper cosign that adds a space after each comma of the `--bundle` file; assert exit 0, a signature entry without a space, and that `verify` with the real cosign passes [control-plane/src/signing/mod.rs:70]
- [ ] [TestReview][Fix] TR6 (low; AC 4 "a matching offline verification command is printed") The `<public key>` branch for a key not named `*.key` has no test. Proven: a branch that prints the signing key keeps every test green (S5). Fix: in `relative_key_paths_sign_and_the_printed_command_verifies`, a second `create` with a copy of the key named `signing.pem`; assert the last line `armoury bundle verify --key <public key> <out>` and that stdout does not hold `signing.pem` [control-plane/src/feeds/bundle/create.rs:227]
- [ ] [TestReview][Fix] TR7 (low; Always "the version is the newest `modified`, or `created_at` when no record matched") No successful `create` has a fleet scope without a record, and the empty scope of a new instance never reaches `create`. Proven: `newest.unwrap_or(Timestamp::UNIX_EPOCH)` keeps every test green (G11). A probe in the copy showed the right behaviour (exit 0, an empty `fleet.zip`, version `created_at`, `verify` passes). Fix: a case in `bundle_create_plans.rs` with `packages: []` and `vulnerability_ids: [UNKNOWN_ID]`: exit 0, `osv.version == manifest.created_at`, a `fleet.zip` with no member, no querybatch request [control-plane/src/feeds/bundle/sources/records.rs:207]
- [ ] [TestReview][Fix] TR8 (low; architecture items 3 and 5 "a reader refuses an unknown field") Three of the seven strict structs have no case. Proven: without `deny_unknown_fields` on `PackageRef`, `File` and `ScopeUsed`, every test stays green (A4, A5, A6). Fix: three unit cases: `s["packages"][0]["package"]["host"]`, `m["components"][0]["files"][0]["extra"]`, `m["scope"]["extra"]` [control-plane/src/feeds/bundle/scope.rs:49; control-plane/src/feeds/bundle/manifest.rs:33, :61]
- [ ] [TestReview][Fix] TR9 (low) Manifest and scope rules without a failing case. Proven green: a path listed two times (M1), the scope checksum format (M2), one file for `osv` (A8), the `created_by` text (X2), the cap on packages (SC10), the size cap of the scope file (SC11), a scope `created_at` as a time (SC14). Fix: one unit case for each rule in the two `refused` tables, and the package cap beside the ID cap [control-plane/src/feeds/bundle/tests.rs:101, :208, :244]
- [ ] [TestReview][Fix] TR10 (low; Decided "`create` prints the bundle path, its size ...") The printed size is not asserted. Proven: a report with `0 bytes` keeps every test green (G14). Fix: assert that the first stdout line holds the size of the file in bytes [control-plane/tests/bundle_signing.rs:53]
- [ ] [TestReview][Fix] TR11 (low; registry H1) A fixed 2 s wait after SIGHUP, then an assertion that the process runs. It cannot fail at random (the stub answers after 120 s) and it fails with a SIGHUP handler (K9). Fix: a short stub delay and a poll under `WAIT` for exit 0 and the bundle; or accept [control-plane/tests/bundle_operator.rs:111]
- [ ] [TestReview][Fix] TR12 (low; registry H2) The stubs and the binary each read the UTC date from the live clock. When the day changes between the two, three tests fail by reading (`a_current_base_carries_no_cve_list_file`, `a_missing_delta_of_yesterday_ends_the_plan`, `without_todays_baseline_yesterdays_is_carried`): a false failure in a window of a few seconds each day. Fix: a guard in `Sources::published` that waits past a close UTC midnight, as `clear_of_month_change` does for months (DW-163 has the Story 4.4 tests) [control-plane/tests/blackbox/bundle/sources.rs:87]
- [ ] [TestReview][Fix] TR14 (low) The table leaves out five tests of the story: `feeds/bundle/tests.rs::each_command_takes_its_own_arguments`, `::a_scope_lists_at_most_250000_ids`, `signing/tests.rs::the_signature_as_cosign_wrote_it_passes`, `::the_hint_is_the_sha256_of_the_key_der`, `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept`. Fix: name them in rows 2 to 5, with the new tests of TR1 to TR10 [this spec, `## AC-to-test`]
- [x] [TestReview][Note] TR13 Registry structure rows, optional. M3: `bundle_scope.rs:70`, `bundle_create_refusals.rs:38`, `bundle_signing.rs:121` (each asserts three or more behaviours under a name that covers one). L6: `bundle_create.rs:61`, `bundle_operator.rs:111`, `src/signing/tests.rs:58`. L7: `.expect` in `bundle_signing.rs:216`.

Not a finding (the report's "Advisory Observations"): the entry type check, the safe-path check (`verify.rs:112`, `:115`) and `create`'s check of its own manifest (`create.rs:123`) can each be removed with every test green (V11, V12, C17); another check refuses the same bundles.

## AC-to-test

| AC | Planned test (`path::name`) | Level | Result |
| --- | --- | --- | --- |
| 1 Format recorded and approved | Manual: `architecture.md` "Offline feed bundles"; Change Log `Unattended: plan approved` | manual | Recorded (architecture items 1-8; items 4 and 7 amended at the Build review); the code follows them |
| 2 One archive, manifest, CVE deltas, OSV mode, size | `control-plane/tests/bundle_create.rs::a_fleet_bundle_holds_every_feed_with_its_manifest`, `::without_a_scope_the_bundle_is_complete`, `::a_current_base_carries_no_cve_list_file`; `control-plane/tests/bundle_create_plans.rs::a_base_over_thirty_days_old_gets_a_baseline`, `::a_scope_without_a_base_gets_a_baseline`, `::a_missing_delta_of_yesterday_ends_the_plan`, `::without_todays_baseline_yesterdays_is_carried`, `::a_full_mode_scope_carries_the_mirror_and_the_deltas`; `control-plane/tests/bundle_create_refusals.rs::a_failed_source_leaves_no_bundle` (also a second `create` to one `--out`); `control-plane/tests/bundle_create_preconditions.rs::air_gapped_refuses_to_create`; `control-plane/tests/bundle_operator.rs::a_signal_during_a_download_leaves_nothing` (SIGTERM and Ctrl-C), `::a_hangup_that_the_caller_ignores_does_not_stop_create`; unit: `control-plane/src/feeds/bundle/tests.rs::a_manifest_that_breaks_a_rule_is_refused`, `::a_delta_carries_at_most_forty_files` | blackbox (stubs, real cosign), unit | Green (`mise run check` at the Code Review, `test-rust` 391/391). Real sources: fleet bundle 225,560,576 bytes in 114 s on the workstation; in the dev Pod 225,561,600 bytes in 44 s with the Linux cosign; complete bundle 4.27 GB (Change Log) |
| 3 Scope manifest: IDs and coordinates only, used by create | `control-plane/tests/bundle_scope.rs::the_scope_lists_only_vulnerability_ids_and_package_coordinates` (also feeds the exported file to `create`); `bundle_create.rs::fleet_osv_asks_only_for_the_scope`; `bundle_create_preconditions.rs::a_bad_scope_is_refused_before_any_download`; unit: `feeds/bundle/tests.rs::a_scope_that_breaks_a_rule_is_refused`, `::a_scope_entry_is_the_query_that_the_fleet_mode_sends` | DB, blackbox, unit | Green (`check:test-db`, see Change Log); `bundle scope` in the dev Pod: 2,110 packages, 812 IDs, no `?`, `#` or secret, nothing on stderr |
| 4 Signed with cosign, command printed; `signing` module; pinned cosign | `control-plane/tests/bundle_signing.rs::the_manifest_is_signed_and_the_printed_command_verifies`, `::the_key_password_reaches_cosign_only_through_its_environment`, `::the_image_and_the_gate_pin_the_same_cosign`; `bundle_operator.rs::relative_key_paths_sign_and_the_printed_command_verifies`; `bundle_create_preconditions.rs::create_needs_the_key_password_in_the_environment`; unit: `control-plane/src/signing/tests.rs::a_spaced_signature_is_written_back_compact`, `::a_signature_of_another_key_type_is_refused_when_signing` | blackbox (real cosign), unit, file check | Green (`test-rust` 391/391 at the Code Review, pinned cosign 3.1.6 darwin-arm64); dev Pod: `create` and the printed `verify` pass with `cosign-linux-amd64` 3.1.6 (which writes `", "`); the image build itself is DW-158 |
| 5 Any tampered byte fails verification | `control-plane/tests/bundle_verify.rs::any_changed_byte_fails_verification` (each entry, the signature included), `::another_key_fails`, `::a_signed_manifest_that_breaks_a_rule_fails`; `control-plane/tests/bundle_verify_tar.rs::an_added_removed_or_repeated_entry_fails`, `::a_changed_header_padding_or_end_fails`, `::a_reordered_oversized_or_crowded_bundle_fails`; unit: `signing/tests.rs::a_byte_that_cosign_does_not_check_is_refused` | blackbox (real cosign), unit | Green (`test-rust` 391/391 at the Code Review); a real bundle with one changed header byte fails (`manifest.json: its tar header is not the one`) |

## Deferred work in scope

- DW-150 (owner Story 4.5): settled by architecture item 8; resolve at close.
- DW-152 (owner Story 4.5): run `bundle create` without a scope once on `mise run dev`, record the `all.zip` record count, time and memory; widen validation if a real record is refused.
- DW-141 (owner Story 4.6), DW-93 (`main.rs`): files touched; owners unchanged.

## Implementation Notes

- Linear (CHECKPOINT 1): story INF-54 moved to In Progress. Tasks T1-T8 are `pending` in the manifest (`task:story:4:4.5:t1`..`t8`): `save_issue` failed with the workspace free issue limit (HTTP 400, request a68e9a48efa00035); Reconcile retries.
- Linear (Build end, 2026-12-12): INF-54 moved to In Review (confirmed) with the activity note `story:4:4.5:in-review:nqllmqyx` (comment `17cd883b-675a-48ef-9f98-0463b04c8161`). The T1-T8 retry failed with the same free issue limit (HTTP 400, request a6908f727a2bb153); they stay `pending`.
- Status: `status: 'done'` means that Build is finished, not that the story is closed. For a high-risk story the loop then runs Code Review and the TEA test review (`.pi/extensions/bmad-flow/README.md:48`). Sprint status is `review`; INF-54 is In Review.

## Spec Change Log

- 2026-12-12 -- Epic 4 context recompiled (`architecture.md` was newer). Spec about 3,600 tokens, inside the 4,000 target.
- 2026-12-12 -- AC 1: the bundle format is recorded in `architecture.md` → Infrastructure & Deployment → "Offline feed bundles (ARCH20, decided 2026-12-12, Story 4.5)", items 1-8, and the minor-gap entry is closed. The cosign 3.1.6 sign and verify flags were tried on the workstation: both work with no network (proxy to a dead port) and a changed blob fails.
- 2026-12-12 -- Unattended: the intent gaps (complete bundle without a scope, the printed verify command, staging next to the output, DW-150) took the recommended option; recorded under Boundaries "Decided".
- 2026-12-12 -- Unattended: `risk: 'high'` (the recommended answer to the CHECKPOINT 1 risk question): the story adds cosign signing and the tamper check of bundles (story-lifecycle.md "High-risk stories": signing, tamper evidence). So Build stops after the plan; the next step is `bmad-testarch-atdd` with this spec.
- 2026-12-12 -- Unattended: plan approved (CHECKPOINT 1, "Approve and stop": high risk), including the `architecture.md` amendment of AC 1 (Daniel's standing approval, story-lifecycle.md "Unattended loop"). Status `ready-for-dev`.

- 2026-12-12 -- ATDD (`bmad-testarch-atdd`, change `qrozsntq`): 15 failing acceptance tests in five files (list under Tasks; checklist in `_bmad-output/test-artifacts/`). Red result: `test-rust` 368 run, 354 pass, 14 fail (the new tests, each on `unknown command "bundle"` or the missing cosign stage); the scope test fails the same way against an AGE Pod. The test files differ from the plan: `bundle_signing.rs` and `bundle_create_refusals.rs` are new, and the planned unit tests for the password, the image pin and a bad scope are black-box tests, because a unit test of a module that does not exist stops the build.
- 2026-12-12 -- ATDD: the `"github:sigstore/cosign" = "3.1.6"` pin of T1 is in `mise.toml` and `mise.lock` already (this change): the tests run the real cosign from `PATH`. The lock's `linux-x64` and `linux-arm64` sums equal the two sums of the Boundaries, so the image test compares the Dockerfile with the lock. The Dockerfile stage and the copies stay with T1.
- 2026-12-12 -- ATDD finding for T1 and T5: `cosign verify-blob` alone does not meet "a changed byte in any entry fails" for `manifest.json.sigstore.json`. Cosign 3.1.6 still verifies when the `publicKey.hint` changes, when `v0.3` in `mediaType` becomes `v0.2`, and when the unused bits of the last base64 character of the signature change (probe: each byte of a signature file changed in turn). `verify` needs its own strict check of that file: the exact `mediaType`, a hint equal to base64(SHA-256(DER of the public key)), and canonical base64. An ECDSA signature also has a second valid form (`s` and `n - s`) that no such check finds; the manifest and each component stay bound by the signature and the checksums.
- 2026-12-12 -- Unattended: Create mode (the first option). The tamper test includes the signature entry, with one changed byte in the hint and in the `mediaType` version (the frozen matrix says "any entry"; a test that avoids the known gap is a weaker test). If Build decides that the signature file is out of the rule, it changes architecture item 7 and the test with a Change Log line.
- 2026-12-12 -- Unattended: interfaces that the tests fix where the spec is silent. The scope manifest has a `format` field (`armoury-bundle-scope`), as the bundle manifest has. A `create` failure names the component by its manifest name (`grype_db`, `kev`, `epss`, `cve_list`, `osv`) and the reason on one stderr line; a `verify` failure names the entry path, and a signature failure names `manifest.json`. `bundle scope` writes only the manifest to stdout (no log line). The output folder holds only the bundle after a successful `create`. The Dockerfile uses `ARG COSIGN_VERSION`, `ARG COSIGN_SHA256_AMD64` and `ARG COSIGN_SHA256_ARM64`.
- 2026-12-12 -- ATDD dev environment: `/readyz` 200. In the control-plane Pod of `mise run dev`, `armoury bundle scope` answers `unknown command "bundle"` and no `cosign` is on `PATH`. The red state matches the tests.
- 2026-12-12 -- Build (T1-T8): `signing/` (cosign `sign-blob`/`verify-blob` through `tools::run`, `HOME` and `TMPDIR` in a run folder, the password only as `COSIGN_PASSWORD`, paths made absolute because cosign runs in its run folder) with the strict check of the ATDD finding: after `verify-blob`, the signature file must be byte for byte cosign's compact form with the exact `mediaType`, a hint equal to base64(SHA-256(key DER)), a digest equal to the manifest's SHA-256 and canonical base64. So architecture item 7 holds as written. `feeds/bundle/` is `mod.rs` (arguments, `Error`), `manifest.rs`, `scope.rs` (the scope types live with the export), `sources/{mod.rs,records.rs}` (documents; CVE List and OSV), `create.rs`, `verify.rs`, `tests.rs`. File names in the tar: `grype_db/db.tar.zst`, `kev/known_exploited_vulnerabilities.json`, `epss/epss_scores.csv.gz`, `cve_list/<asset name>`, `osv/fleet.zip` or `osv/all.zip`; the five sources download at once (`try_join!`). `create` refuses an existing `--out`. `verify` also refuses component entries out of the manifest's order. The bundle commands log to stderr. Visibility: `enrichment::{cve,epss,kev,osv,records,update}` and `osv::fleet` are `pub(crate)`; `fleet::fetch_raw` keeps each record's bytes; `records::fleet_aliases` is new.
- 2026-12-12 -- Build: the CVE plan unit tests named in T7 are not separate: the plan is `cve::next` (its own tests) driven by downloads, and the black-box tests cover each branch (2-day base, current base, no scope, a missing older delta). `feeds/bundle/tests.rs` covers the arguments, the manifest rules and file cap, the scope rules and ID cap, and the scope entry round trip.
- 2026-12-12 -- Build: ATDD test corrected. `bundle_signing.rs::the_key_password_reaches_cosign_only_through_its_environment` ran `verify` with the real cosign and then looked for its `verify-blob` call in the wrapper's log, which only `create` writes; it now runs `verify` with the wrapper as `ARMOURY_TEST_COSIGN`. The assertions are unchanged.
- 2026-12-12 -- Build, DW-152: a complete bundle on the workstation (a connected machine; the dev image has no cosign until it is rebuilt) failed on the real `all.zip`: `UBUNTU-CVE-2010-10005` has a `severity[]` entry without `type`, which the Story 4.4 parser refused, so the online full mode would also fail. `osv::parse` now drops a severity entry without `type` (no label to show; a missing `score` still refuses the record), with a unit test. The whole `all.zip` (3,352,366,229 bytes, 2,700,073 records, largest 19.8 MB, no repeated name) then parses with no refusal (13.7 min in a debug build). The complete bundle: 4,273,330,176 bytes, 46 min including about 25 min of downloads, 836 MB peak RSS (debug build); `verify` 42 s, 56 MB.
- 2026-12-12 -- Build, dev environment: `/readyz` 200; in the control-plane Pod, `armoury bundle scope` (fresh `cargo watch` build) wrote a fleet scope of 1,593 package queries and 554 IDs, base `2026-12-12`, with no registry host, `?` or secret, and nothing on stderr. On the workstation that scope gave a fleet bundle of 225,567,744 bytes in 111 s (123 MB RSS): Grype DB `v6.1.10_2026-12-12T06:22:59Z`, KEV `2026.12.11`, EPSS `2026-12-12`, CVE List `2026-12-12` (current base, no file), OSV `2026-12-12T07:05:02.55337Z` (980 records, 1.9 MB); the printed `verify` passed. Not run: `create` inside the Pod, which needs the image rebuilt with the cosign stage.
- 2026-12-12 -- Build gate: `pins`, `workflows`, `lob`, `secrets`, `rust`, `test-rust` (378/378), `web`, `chart`, `api` green; `check:test-db` 226/226 (before the DW-152 parser change, which no DB test reaches). `mise run check` stopped at `workflows` on this workstation because a global `shellcheck` mise shim has no version; with that shim off `PATH` the step passes. `main.rs` is 495 lines (the bundle wiring), close to the 500 limit.
- 2026-12-12 -- Unattended: the DW-152 change to Story 4.4's `osv::parse` (drop a severity entry without `type`, keep the record) is accepted. DW-152 in this spec says "widen validation if a real record is refused", and the alternative (store untyped severities) changes the issue details.
- 2026-12-12 -- Build review, iteration 1 (four layers on `anthropic/claude-fable-5-2`; 31 findings, Review Triage Log): 22 patched, 5 deferred (DW-155 KMS key environment, Story 10.2; DW-156 proxy for `create`, DW-157 OSV misses in a fleet bundle, DW-158 a bundle command in the built image, DW-159 `main.rs` room: Story 4.6), 4 rejected. No intent gap or spec defect, so no loopback. The original implementation subagent could not be continued, so a new worker applied the patch list.
- 2026-12-12 -- Build review fixes: `sign_blob` checks cosign's output (v0.3, `SHA2_256` digest of the blob, canonical base64; another key type is refused) and writes it back in compact form, because Go protojson adds `", "` by a hash of the binary (finding 1). `verify` reads the tar as 512-byte blocks: each header equals the one `create` writes (shared `create::header`, mtime = `created_at`), zero padding, only zero blocks to EOF (finding 2). `create` signs a probe before the downloads (7), stops cleanly on Ctrl-C or SIGTERM (11), prints `<public key>` for a key not named `*.key` (5) and names the folder in run-folder errors (27). `Manifest::check` ties the scope to the components (28). `fleet::fetch` drops each body in the stream (12). `bundle scope` warns with the counts of dropped entries (13). Architecture item 4 (measured sizes) and item 7 (the ECDSA `(r, n - s)` form) are amended (3, 23). New tests: `bundle_create_plans.rs`, `bundle_operator.rs`, `bundle_verify_tar.rs` (with `an_added_removed_or_repeated_entry_fails` moved there from `bundle_verify.rs`), more `failures` rows and the second `--out`, and unit tests in `signing/tests.rs` and `feeds/bundle/tests.rs`.
- 2026-12-12 -- Unattended: finding 25. AC 3 says "no internal hostnames", but a package coordinate can hold one (a private Go module path). The recommended option is taken: the scope keeps the coordinates that the online fleet mode sends, and README step 2 says that they reach `api.osv.dev` and that `ARMOURY_OSV_MODE=full` sends none. Credentials, connection names, registry hosts and qualifiers stay out.
- 2026-12-12 -- Build verification after the review fixes: `mise run check` all steps passed (`test-rust` 388/388), run with `MISE_SHELLCHECK_VERSION=0.12.0` so that the `workflows` step runs `shellcheck` (this workstation's global shim has no version; the step is not skipped). `check:test-db` 225/226: `bundle_scope`, `enrichment_osv` and `enrichment_osv_refetch` pass; `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` failed on load (p95 3.64 s, 210 of 226 tests slow) and passed alone on a new test Pod in 70 s (DW-129 progress).
- 2026-12-12 -- Build, dev environment after the fixes: `/readyz` 200; the Pod's source equals the workstation's (SHA-256 of `verify.rs` and `signing/mod.rs`) and its binary was built after the last edit. `armoury bundle scope` in the Pod: exit 0, 2,110 package queries, 812 IDs, base `2026-12-12`, no `?`, `#` or secret, empty stderr. The image is not rebuilt, so `cosign-linux-amd64` 3.1.6 was downloaded into the Pod's `/tmp` and checked against the pinned SHA-256: it writes the spaced form (`"...+json", "verificationMaterial"`), and with it `create --scope` in the Pod gave a 225,561,600-byte bundle in 44 s and the printed `verify` passed (logs on stderr only). On the workstation (darwin-arm64 cosign), the same scope gave 225,560,576 bytes in 114 s (124 MB RSS); `verify` passed, and one changed header byte failed with `manifest.json: its tar header is not the one`. The probe files were removed.

- 2026-12-13 -- Code Review (`bmad-code-review`, fresh session, change `zzmpwpqz`): range `735f8860`..`143ebdad` (plan, ATDD, implementation), four layers on the session model. 1 decision, 19 patches applied, 4 deferred (DW-160, DW-161, DW-162; DW-158 progress), 20 rejected: see "Review Findings". Verdict: `code_review: 'passed'`. The story stays in `review`; nothing is pushed, so there is no CI result.
- 2026-12-13 -- Unattended: the diff has 6,126 lines (limit about 3,000), so the first option was taken: the hunters read a source group (2,749 lines) and a tests group (2,502 lines) in this run; the Verification Gap and Acceptance layers got both.
- 2026-12-13 -- Unattended: the decision finding (an internal host inside a package coordinate, AC 3) keeps the Build decision of finding 25 (the recommended option). For Daniel in the decision report.
- 2026-12-13 -- Review fixes, product: `verify` requires exactly two zero blocks at the end; the manifest rules check the `cve_list` version (a date, not before the base of a delta); `scope.rs` has its types at the top; `manifest::now()` is the one whole-second time; a `ponytail:` note marks the fleet OSV memory ceiling. Architecture items 2, 6 and 7 now record the tar rules, the limits, the compact signature file and the strict signature check (AC 1; the code did not change for them). The README names the chart value for the OSV mode, the time of a complete bundle, `nohup` and what a kill leaves.
- 2026-12-13 -- Review fixes, tests: `Run::refused` is exit 1 only and `Run::reason_holds` reads the one `armoury bundle: ` line (two reason checks passed on log lines before); new cases for a manifest that the operator's key signed and that breaks a rule, the header time against `created_at`, the first entry's name, a cut file, the zero blocks at the end, the signature size cap, Ctrl-C, the OSV unsafe-ID and listed-twice refusals, a scope without a base, a dropped alias in `bundle scope` and the cosign stage's own lines. `bundle_create_preconditions.rs` is new (the refusals before any download). The "listed twice" case uses a full-mode scope: accepted, it runs the same `osv_full` path.
- 2026-12-13 -- Review finding taken back after a measurement: a SIGHUP handler was added and then removed. `create` started with SIGHUP ignored (as `nohup` starts it) stopped with "interrupted" at a SIGHUP when it had the handler; without it, it runs on. `bundle_operator.rs::a_hangup_that_the_caller_ignores_does_not_stop_create` fails with the handler and passes without it.
- 2026-12-13 -- Code Review verification: `mise run check` fails at `workflows` on this workstation (the `shellcheck` shim has no version, DW-136). With `MISE_SHELLCHECK_VERSION=0.12.0` (the step then runs `shellcheck`) all steps pass: `pins`, `workflows`, `lob`, `secrets`, `rust`, `test-rust` 391/391, `web`, `chart`, `api`. `check:test-db` ran before the SIGHUP handler was removed: 225/226; `bundle_scope` passed; `agent_reconnects::ten_clusters_reconnecting_at_once_keep_the_api_p95_below_1_s` failed (p95 4.61 s, DW-129) and was not run alone.
- 2026-12-13 -- Code Review, dev environment (`/readyz` 200; the Pod's `create.rs`, `verify.rs`, `manifest.rs` and `scope.rs` equal the workstation's by SHA-256, and its binary was built after the last edit). In the Pod: `bundle scope` exit 0, empty stderr, 2,110 packages, 812 IDs, base `2026-12-13`, no `?` or `#`. With `cosign-linux-amd64` 3.1.6 in `/tmp` (SHA-256 equal to the pin; the running Pod's image has no cosign): `create --scope` exit 0 in 44 s, 225,563,648 bytes, empty stderr; the printed `verify` passed; one more zero block, one zero block cut, one changed byte in the Grype DB and another public key each gave exit 1 with one reason line. The probe files were removed.
- 2026-12-13 -- Code Review, offline check on the workstation (darwin-arm64, cosign 3.1.6) under `sandbox-exec` with the network denied (control: `curl` failed to a name and to an IP address): `bundle verify` passed, and `bundle create` passed its signing probe and failed at the first download (`grype_db: the DB listing`), with nothing left. Not checked on Linux.
- 2026-12-13 -- Code Review, image: `okteto build control-plane-dev` built the `dev` target; in a Pod from that image, cosign has the pinned `amd64` SHA-256 and prints `v3.1.6`. No bundle command ran in a built image (DW-158).

- 2026-12-13 -- TEA test review (unattended run, BMAD loop stage `test-review`, fresh session) in the new change `rkoxlqpw` (`docs(story-4.5): record the TEA test review`). Reviewed tip `zzmpwpqz` (`885d059d2e0b`), 14 test and test-support files, 38 test functions. Six read-only reviewers on `anthropic/claude-fable-5-2`: four registry workers (determinism, isolation, maintainability, performance) and two AC auditors (AC 2 and 3; AC 4 and 5). Result: 79/100 (C, Request Changes), 0 registry CRITICAL, 2 HIGH, 3 MEDIUM, 4 LOW. The AC-to-test rows are true. 60 mutation runs in a copy of the repository: 37 fail a test, 23 keep every test green. Verdict `test_review: 'changes-requested'`, status `in-progress`: four medium findings are open (TR1 to TR4 in `### Test Review Findings`) and ten low ones go with them. No product defect was found. Report: `_bmad-output/test-artifacts/test-reviews/test-review-4-5-offline-feed-bundle-format-and-creation.md`.
- 2026-12-13 -- TEA test review, runs, all in the copy (`/tmp/armoury-mut45`, removed): the 36 standalone and unit tests of the story 36 of 36, then 180 of 180 in five repeat runs; the three `bundle_operator` tests 45 of 45 in 15 repeat runs; `bundle_scope` 1 of 1 with `--profile ci-db` against the session's own database Pod (`armoury-test-db-tea45-73805`, deleted by name). Not run: the full `mise run check` and `mise run check:test-db` (the Code Review's runs of record on this tree), `mise run check:codeql` and `mise run e2e` (close stage).
- 2026-12-13 -- TEA test review, dev (`/readyz` 200): the control-plane Pod holds the workstation's files (equal SHA-256 sums for `verify.rs`, `create.rs`, `manifest.rs`, `scope.rs` and `signing/mod.rs`; `armoury` started at 01:16:03 UTC, after the last product edit). In the Pod: `bundle scope --out` exit 0, empty stderr, 2,110 packages, 812 IDs, base `2026-12-13`, no `?`, `#`, database password, S3 secret key or master key. With `cosign-linux-amd64` 3.1.6 in `/tmp` (SHA-256 equal to the pin; the Pod's image has no cosign): `create --scope` exit 0 in 46 s, 225,567,232 bytes; the printed `verify` passed (exit 0). Nine changed bundles (one byte in the Grype DB, the manifest, the OSV zip, the KEV file, a header mode, the signature's hint and its `v0.3`; one appended byte; another public key) each printed one reason line; their exit codes were not captured. The session's probe files were removed. The Pod's `/tmp` still holds `scope.json` and `scope.err` of the Build session (2026-12-12 19:50 UTC; a scope manifest, no secret).
- 2026-12-13 -- Unattended: mode Create (the first option of the workflow menu); review scope: the test files of the story range. The two HIGH registry rows (H1 the fixed 2 s after SIGHUP, H2 the live UTC date) are triaged low for the team verdict (TR11, TR12): neither lets a broken rule pass, and the Code Review rejected the date finding as low. Daniel can reverse this. No finding needs a product decision, so no deferred entry for a decision; DW-163 (low) records the same date pattern in two Story 4.4 tests, and DW-158 has a progress line.
- 2026-12-13 -- Unattended: Build fixes TR1 to TR4, and the low items TR5 to TR10, TR12 and TR14 where the change is small, as ordinary test changes. A product change is allowed only where a new test shows a defect; then fix the code, never the expectation. Check each item off and record the runs. Then the test review runs again.
- 2026-12-13 -- Linear: drift gate `plan --check` exit 0; INF-54 moved from In Review to In Progress (open test findings, confirmed) with its activity note (comment `e145381d`, marker `in-progress:test-review-rkoxlqpw`), saved in the manifest. The T1-T8 task issues stay `pending` for Reconcile. Sprint status stays `review`. No push.

## Review Triage Log

Build review, iteration 1 (2026-12-12; Blind Hunter, Edge Case Hunter, Verification Gap, Acceptance Auditor on `anthropic/claude-fable-5-2`):

| # | Finding | Verdict | Evidence | Route |
| --- | --- | --- | --- | --- |
| 1 | `check_strictly` refuses cosign's protojson output with `", "` (BH, AA; detrand per binary hash) | high | `signing/mod.rs` compares with serde's compact form; the auditor reproduced the refusal with the official darwin-amd64 3.1.6 binary; Go protojson adds a space after commas by a hash of the binary, so the Linux binaries in the image and CI may write the spaced form | patch |
| 2 | `verify` ignores tar header fields, padding, PAX/LongLink records and bytes after the end marker (BH, EC, VG, AA) | medium | `verify.rs` reads `archive.entries()` and hashes data only; tar 0.4 stops at the first zero block; architecture item 7 says a changed byte in any entry fails | patch |
| 3 | ECDSA `(r, n-s)` signature still verifies (EC) | low | known at ATDD (Change Log); no signed content changes; the fix (DER parse, low-S, re-sign) is complex | patch: architecture item 7 states the exception |
| 4 | A P-384, P-521 or ed25519 key gives a bundle that `create` writes and `verify` refuses (EC) | low | `check_strictly` compares a SHA-256 digest only | patch (with 1: `sign_blob` checks its own output) |
| 5 | The printed verify command names the private key when `--key` does not end in `.key` (BH, EC, VG, AA) | low | `create.rs::report` keeps the key text unchanged | patch |
| 6 | A KMS URI cannot sign: `tools::run` clears the environment (BH, EC) | medium | architecture item 6 assigns KMS to Story 10.2 | defer (DW-155, Story 10.2) |
| 7 | A bad key, password or cosign fails only after every download (BH, EC) | medium | signing runs after `try_join!` in `create.rs` | patch |
| 8 | `create` ignores proxy settings (`.no_proxy()`) (BH, EC) | medium | `main.rs` `grype_db_source`, `enrichment_source`; right for the Pod, not documented for an operator machine | defer (DW-156) and README note |
| 9 | Any cosign on `PATH` is used with no version check (BH) | low | `program_from_env`; the flags and the strict check are 3.1.x | patch: README names 3.1.6 |
| 10 | `rename` can replace a file that appears during the run; `<out>.partial` can be truncated (BH, EC) | low | needs two runs to one output name; the fix adds a publish mechanism | reject |
| 11 | Ctrl-C or SIGTERM leaves the staging folder and `.partial` (BH, EC) | medium | cleanup only on drop; a 46-minute run is likely to be interrupted | patch |
| 12 | Online `fleet::fetch` now keeps every raw body until the batch ends (BH, EC) | low | `fetch` wraps `fetch_raw` and drops bytes after collection; runs in the Pod | patch |
| 13 | `bundle scope` drops entries with no signal (BH, EC, AA) | low | `filter_map(PackageQuery::of)`, `filter(is_id)` in `scope.rs` | patch: warn with counts on stderr |
| 14 | OSV IDs that OSV does not have are not carried (BH) | maybe-false | whether Story 4.6 needs the misses depends on its import rule | defer (DW-157, Story 4.6), medium unverified |
| 15 | CVE plan branches untested: base over 30 days, yesterday's delta missing, yesterday's baseline (VG, AA, EC claim) | medium | stubs always publish yesterday's delta and today's baseline | patch (tests) |
| 16 | A full-mode scope is never given to `create` (VG, AA) | medium | `bundle_scope.rs` feeds the fleet file only | patch (test) |
| 17 | Relative `--key` paths untested (VG) | medium | every test passes an absolute key; the README uses relative ones | patch (test) |
| 18 | Invalid CVE delta or baseline never reaches `create` in a test (VG) | medium | `failures` table has no `cve_list` parse case | patch (test) |
| 19 | The existing `--out` refusal has no test (VG) | low | `rg 'exists already'` finds code only | patch (test) |
| 20 | `verify` order check and caps untested (VG, BH) | low | no reordered, oversized-manifest or too-many-entries case | patch (tests) |
| 21 | No test shows that bundle commands log to stderr (VG) | medium | removing `.with_writer` keeps every test green | patch (test) |
| 22 | The image's cosign is checked as Dockerfile text only (VG, AA) | medium | the dev image is not rebuilt | defer (DW-158, Story 4.6) |
| 23 | README and architecture sizes contradict the measurement (BH, AA) | low | 3.5 GB stated, 4.27 GB measured; fleet 225.6 MB | patch |
| 24 | README step 3 lacks free space, the image route and a password prompt (BH) | low | doc only | patch |
| 25 | The scope names private package names and module hosts, and `create` sends them to `api.osv.dev` (BH, AA) | medium | `osv::query` keeps any purl path; AC 3 "no internal hostnames" holds for connection data only | patch: README; Unattended decision |
| 26 | `check:test-db` ran before the OSV parser change (BH, AA) | low | the fix is a new run and a spec line | reject (spec edit); the gate runs again |
| 27 | Staging-folder errors read "reading the tool's output failed" (BH) | low | `RunFolder::create` returns `tools::Error::Io` | patch |
| 28 | `Manifest::check` does not tie `scope` to the components (BH) | medium | a fleet scope with a full OSV component, or a delta without a scope, passes; Story 4.6 trusts the parser | patch |
| 29 | `main.rs` is 495 lines (BH) | low | Story 4.6 wiring will pass the 500-line limit | defer (DW-159, Story 4.6) |
| 30 | `tools/mod.rs` header names Syft and Grype only (BH) | low | doc comment | patch |
| 31 | AC-to-test row 2 names CVE plan unit tests that do not exist (AA) | low | spec edit | reject (spec edit); finding 15 adds the tests and the table follows |

## Design Notes

- One signature over the manifest, with every file bound by its SHA-256, keeps cosign's input small and lets `verify` stream multi-GB components. The verify command is Armoury's, because `cosign verify-blob` alone proves only the manifest.
- ponytail: fleet OSV fetches each record again for every bundle (no knowledge of the instance's copies); a `modified` list in the scope is the upgrade path if bundles get slow.

## Verification

**Commands:**
- `mise run check:test-rust` -- expected: bundle and signing tests pass with the pinned cosign.
- `mise run check:test-db` -- expected: the scope test passes.
- `mise run check` -- expected: green.

**Manual checks:**
- On `mise run dev` (after the image rebuild with cosign): `kubectl exec` into the control plane, run `armoury bundle scope`, generate a key pair, `armoury bundle create --scope` against the real sources, and the printed `verify` command; record sizes and versions in the Change Log. Then DW-152 (no scope).
