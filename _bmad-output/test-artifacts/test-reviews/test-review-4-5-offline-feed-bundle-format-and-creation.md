---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-13'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md'
  - '_bmad-output/planning-artifacts/architecture.md (Offline feed bundles, items 1-8)'
  - 'project-context.md'
  - '_bmad/custom/story-lifecycle.md'
  - '_bmad/custom/jj-vcs.md'
  - '_bmad/custom/linear-workflow.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md'
---

# Test Quality Review: Story 4.5 (Offline feed bundle format and creation)

**Quality Score**: 79/100 (C - Acceptable; registry rows only, see "Recommendations (Should Fix)")
**Raw Deduction Score**: 90/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 90, 79) = 79.
**Review Date**: 2026-12-13
**Review Scope**: directory (the test files of the story range `735f88605ef6`..`zzmpwpqz` (`885d059d2e0b`))
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `rkoxlqpw`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: The tests of the story hold its main rules. Four rules of an acceptance criterion or of the Boundaries can break while every test stays green, so Build has test changes to make.

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`)
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (2 High). The team rule gives the same verdict for another reason: four medium findings of the AC audit are open (TR1 to TR4). The two HIGH registry rows are triaged low for the team verdict (see "Recommendations (Should Fix)").

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The story has 38 test functions: 25 black-box tests of the `armoury` binary with stub sources and the pinned cosign, 1 database test, and 12 unit tests. Every test that the `## AC-to-test` table names exists under its exact name, the runner reaches its file, and the test exercises its AC.

This session did not rely on the records of Build and Code Review. It made 60 product mutations in a copy of the repository. 37 of them fail a test of the story. 23 keep every test green: 6 belong to the four medium findings, 14 to the low findings, and 3 remove a check that another check repeats.

The mutation runs found no product defect. A probe test in the copy showed that `create` handles a scope with no packages and no IDs correctly, which no test of the story runs.

### Key Strengths

- The tamper tests change the bytes of a real bundle and run the real `verify`. Each of the ten checks of `verify.rs` and `signing::verify_blob` that this session removed, one at a time, fails a test (V1 to V10).
- Each tamper test starts with a control: the unchanged bundle verifies, and the entries put together again verify. A case can then fail only for its own change.
- `another_key_fails` signs the manifest again with the key of an attacker and shows that this key accepts the result. The refusal by the operator key is then a real refusal.
- `Run::refused` is exit 1 only, and `Run::reason_holds` reads the one `armoury bundle: ` line. A panic or a log line cannot pass as a refusal.
- The password test runs `create` through a wrapper that records the arguments and the names of the variables. The key is encrypted and stdin is closed, so a signature shows that cosign had the password.
- The refusal tests count the requests to the stubs, so "before any download" is an observation and not a claim.

### Key Weaknesses

- [H1] `control-plane/tests/bundle_operator.rs:111`: a fixed 2 s wait after SIGHUP, then an assertion that the process runs.
- [H2] `control-plane/tests/blackbox/bundle/sources.rs:87`: the stubs and the binary each read the UTC date from the live clock, with no guard for a change of the day.
- [M3] `control-plane/tests/bundle_scope.rs:70`: one test asserts five behaviours of two commands.
- [M3] `control-plane/tests/bundle_create_refusals.rs:38`: one test asserts four behaviours.
- [M3] `control-plane/tests/bundle_signing.rs:121`: one test asserts three behaviours.

### Advisory Observations

- `control-plane/src/feeds/bundle/verify.rs:112` and `:115` (the entry type check and the safe-path check) can each be removed with every test green (V11, V12). The bundle is still refused: the header comparison and `tar`'s `set_path` refuse the same entries. No fix is necessary.
- `control-plane/src/feeds/bundle/create.rs:123-125` (`create` checks its own manifest before it signs) can be removed with every test green (C17). It guards against a defect of `create` itself.
- `control-plane/tests/bundle_verify.rs:102`: for the signature entry the test expects `manifest.json` in the reason. The name of the signature entry also holds that text, so a reason that names the signature file passes too.
- `control-plane/tests/bundle_create_refusals.rs:112-116`: the fault "the baseline has fewer records than the minimum" is never turned off. No later case reads a baseline of today, so no result changes.
- `control-plane/tests/blackbox/bundle/mod.rs:166-176`: a failed `spawn` leaves two log files in the temp folder.
- `control-plane/tests/bundle_scope.rs:95-97` is the fourth inline copy of the `cve_list` snapshot `INSERT` in the test suite. `npm_query()` and the `page-2` token also exist two times.
- The dev Pod's `/tmp` holds `scope.json` and `scope.err` of 2026-12-12 19:50 UTC, from the Build session. They hold a scope manifest and no secret. This session did not create them and did not remove them.

### Summary

No test is disabled, focused, tautological or without an assertion, and no stub is asserted against itself. The registry found 0 CRITICAL, 2 HIGH, 3 MEDIUM and 4 LOW rows. The AC audit found 4 medium and 10 low findings. The team verdict is `changes-requested`.

## AC audit findings

"Proven" means a mutation run of this session: with the product change, every test of the story stays green. The run IDs are in "Mutation runs".

### Medium (open)

**TR1 (AC 4, "verified against its published checksum").** `bundle_signing.rs::the_image_and_the_gate_pin_the_same_cosign` (stage checks at lines 252-267) asserts that the cosign stage holds the download URL and the text `sha256sum -c /tmp/cosign.sha256`. It does not assert that the checked file holds the pinned sum. Proven: with `sha256sum /usr/local/bin/cosign >/tmp/cosign.sha256` in place of `echo "$sum  /usr/local/bin/cosign" >/tmp/cosign.sha256` (`control-plane/Dockerfile:91`), the file is checked against its own sum and the test passes (A9). An image build passes too. Also proven: without the `cosign version` line that the Boundaries require (`Dockerfile:94`), the test passes (A9b). Smallest fix: require these lines of the stage by equality of the trimmed line, not by `contains`: `amd64) sum="$COSIGN_SHA256_AMD64" ;; \`, `arm64) sum="$COSIGN_SHA256_ARM64" ;; \`, `echo "$sum  /usr/local/bin/cosign" >/tmp/cosign.sha256; \`, `sha256sum -c /tmp/cosign.sha256; \` and `/usr/local/bin/cosign version`.

**TR2 (AC 5; architecture item 2, "exactly two zero blocks end the file", "no byte of the file is free").** The four end cases of `bundle_verify_tar.rs::a_changed_header_padding_or_end_fails` (lines 145-164) change the length after the first zero block. No case keeps the length and changes a byte in the last block. Proven: `Ok(rest.len() == BLOCK)` at `control-plane/src/feeds/bundle/verify.rs:199` keeps every test green (A7); `verify` then accepts any 512 bytes as the last block. This is the second half of the Code Review patch "two different files verify as one bundle". Smallest fix: one case in the table: `("a byte in the last zero block", &|bytes| { let at = bytes.len() - 1; bytes[at] = 1; }, &["changed.tar: ", end])`.

**TR3 (AC 2, "a manifest listing each component's source, version, retrieved_at and checksum").** The tests assert the value of the source, the version and the checksum. For `retrieved_at` they assert only that it is a time (`control-plane/tests/blackbox/bundle/archive.rs:189`). Proven: `retrieved_at: now().min(published).to_string()` at `control-plane/src/feeds/bundle/sources/mod.rs:79` writes each component's published time as its retrieval time and keeps every test green (A1). No integrity check depends on the field; it is the provenance that AC 2 names. Smallest fix: in `assert_layout`, assert for each component `created_at <= retrieved_at` and `retrieved_at <= now + 1 s`. The stub documents are days old, so the mutation then fails.

**TR4 (Boundaries, Always: "`create` ... writes `<out>.partial`, then renames it. Any source, validation or signing failure leaves no bundle"; matrix "Source fails: no bundle, no `.partial`").** Every failure and every signal of the tests comes before `create.rs:136`, where the `.partial` guard starts. No test sees the file during the write. Proven: `path: out.clone()` at `control-plane/src/feeds/bundle/create.rs:137` (the tar goes straight to the final name) keeps every test green (A3), and so does the inverted guard `if self.kept` at `create.rs:184` (A2). Smallest fix, two parts. (a) A black-box case: make a folder at `<out>.partial` before `create`; assert exit 1, a reason with the `--out` path and `writing the bundle failed`, and that the output folder holds only that folder. With A3 `create` exits 0. (b) A unit test of the guard: give `write_tar` a listed path that the staging folder does not hold (move the guard, `write_tar` and the rename into one function if necessary); assert an error and that neither `<out>` nor `<out>.partial` exists.

### Low (open; fix them with the medium items where the change is small)

**TR5 (AC 4; architecture item 6, "`bundle create` writes the compact form").** `signing/tests.rs::a_spaced_signature_is_written_back_compact` tests the function `compacted`, not that `sign_blob` writes its result. Proven on this workstation: `let compact = read(signature)?;` at `control-plane/src/signing/mod.rs:70` keeps all 36 tests green (S11), because the darwin-arm64 cosign 3.1.6 writes the compact form already. The linux-amd64 cosign writes `", "` (seen again in the dev Pod in this session), so the Linux CI run holds the rule through every create-then-verify test. The rule then depends on a property of one cosign build. Fix: a `create` run through a wrapper cosign that adds a space after each comma of the `--bundle` file; assert exit 0, a signature entry without a space, and that `verify` with the real cosign passes.

**TR6 (AC 4, "a matching offline verification command is printed").** Every test signs with a key named `*.key`. Proven: `.map_or_else(|| key.to_owned(), ...)` at `create.rs:227` (the printed command names the signing key for another name) keeps every test green (S5). Fix: in `relative_key_paths_sign_and_the_printed_command_verifies`, a second `create` with a copy of the key named `signing.pem`; assert the last line `armoury bundle verify --key <public key> <out>` and that stdout does not hold `signing.pem`.

**TR7 (Boundaries: fleet OSV "version is the newest `modified`, or `created_at` when no record matched").** No successful `create` of the tests has a fleet scope without a record. Proven: `newest.unwrap_or(Timestamp::UNIX_EPOCH)` at `control-plane/src/feeds/bundle/sources/records.rs:207-208` keeps every test green (G11). `bundle scope` writes such a scope for a new instance (`bundle_scope.rs:84-90`), and no test gives it to `create`. A probe in the copy showed the right behaviour: exit 0, an empty `fleet.zip`, the version equal to `created_at`, no OSV request, and `verify` passes. Fix: a case in `bundle_create_plans.rs` with `packages: []` and `vulnerability_ids: [UNKNOWN_ID]`; assert exit 0, `osv.version == manifest.created_at`, a `fleet.zip` with no member and no querybatch request.

**TR8 (architecture items 3 and 5: a reader refuses an unknown field).** The refusal is held for `Scope`, `PackageQuery`, `Manifest` and `Component`. Proven: without `deny_unknown_fields` on `PackageRef` (`scope.rs:49`, A4), on `File` (`manifest.rs:61`, A5) and on `ScopeUsed` (`manifest.rs:33`, A6), every test stays green. An accepted field of a `package` object does not reach OSV, because `create` builds each query again from the typed fields. Fix: three unit cases: `s["packages"][0]["package"]["host"]`, `m["components"][0]["files"][0]["extra"]` and `m["scope"]["extra"]`.

**TR9 (manifest and scope rules without a failing case).** Proven green: a path listed two times (`manifest.rs:104`, M1); the format of the scope checksum (`manifest.rs:90`, M2); one file for `osv` (`manifest.rs:152`, A8); the `created_by` text (`manifest.rs:88`, X2); the cap on packages (`scope.rs:179`, SC10); the size cap of the scope file (`create.rs:164`, SC11); `created_at` of a scope as a time (`scope.rs:176`, SC14). Only a manifest that the operator key signed reaches the manifest rules. Fix: one unit case for each rule in the two `refused` tables, and the package cap beside the ID cap.

**TR10 (Boundaries, Decided: "`create` prints the bundle path, its size ...").** The size is not asserted. Proven: a report with `0 bytes` keeps every test green (`create.rs:221`, G14). Fix: in `the_manifest_is_signed_and_the_printed_command_verifies`, assert that the first line holds the size of the file in bytes.

**TR11 (registry H1, triaged low).** `bundle_operator.rs:111` waits a fixed 2 s after SIGHUP and then asserts that the process runs. The test cannot fail at random, because the stub answers after 120 s. It can fail for its rule: with a SIGHUP handler it fails (K9). A process that stops later than 2 s after SIGHUP passes. Fix: a short stub delay, then a poll under `WAIT` for exit 0 and the bundle; or accept.

**TR12 (registry H2, triaged low).** `blackbox/bundle/sources.rs:87` reads `today` from the live clock and the binary reads its own date (`create.rs:98`). When the UTC day changes between the two, three tests fail by reading: `a_current_base_carries_no_cve_list_file`, `a_missing_delta_of_yesterday_ends_the_plan` and `without_todays_baseline_yesterdays_is_carried`. The window is the time from the fixture to the start of the binary, a few seconds in each day. The result is a false failure, never a false pass. The Code Review rejected it as low. Fix: a guard in `Sources::published` that waits past a UTC midnight that is closer than the longest run, as `clear_of_month_change` (`tests/blackbox/evidence.rs:129`) does for months.

**TR13 (registry M3, L6, L7; structure).** The three M3 tests of "Key Weaknesses"; the bare values `bundle_create.rs:61` (a copy of `sources.rs:91`), `bundle_operator.rs:111` and `signing/tests.rs:58`; and `.expect` in `bundle_signing.rs:216`, where its two siblings return `TestResult`. Optional.

**TR14 (the `## AC-to-test` table).** The table is true. It leaves out five tests of the story: `feeds/bundle/tests.rs::each_command_takes_its_own_arguments` and `::a_scope_lists_at_most_250000_ids`, `signing/tests.rs::the_signature_as_cosign_wrote_it_passes` and `::the_hint_is_the_sha256_of_the_key_der`, and `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept` (DW-152). Fix: name them in rows 2 to 5, and add the new tests of TR1 to TR10.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | no `#[ignore]` in the story's files |
| Explicit assertions (C3, C4, C6, H10) | PASS | 0 | the unit tables assert `is_err()`; each case has one fault |
| Stub asserted against itself (C5) | PASS | 0 | each stub is read after a run of the real binary |
| Hard waits (H1) | FAIL | 1 | `bundle_operator.rs:111`; the three 20 ms sleeps are polls with a deadline |
| Wall-clock fixture (H2) | FAIL | 1 | `blackbox/bundle/sources.rs:87` |
| Conditional assertions (H3) | PASS | 0 | `bundle_create_refusals.rs:176` and `bundle_verify.rs:101` read a column of the case table (standing ruling of the Story 2.1 review) |
| Shared state (H4) | PASS | 0 | each test has its own workspace, key pair, stubs on port 0 and a cleared child environment |
| File size (H5) | PASS | 0 | largest file 296 lines (`blackbox/bundle/mod.rs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates |
| Repeated payload (M2) | PASS | 0 | payloads come from `scope`, `cve_record`, `osv_record`, `entry_like` |
| Test checks unrelated things (M3) | WARN | 3 | `bundle_scope.rs:70`, `bundle_create_refusals.rs:38`, `bundle_signing.rs:121` |
| No grouping (M4) | PASS | 0 | each file is a Rust module, so a failure prints with its module path |
| Unawaited async (M6) | PASS | 0 | one async test; each async call is awaited |
| Unexplained values (L6) | WARN | 3 | see TR13 |
| Assertion style (L7) | WARN | 1 | Convention: assertionStyle (8 of 8 sampled); `bundle_signing.rs:216` |
| BDD naming (L5) | PASS | 0 | Convention: bddNaming (8 of 8 sampled); all names state behaviour |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repository uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the packages are not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 85 Rust test files outside the review set in `control-plane/tests/`, the closest 40 scanned, 8 read (`agent_connection_states.rs`, `agent_long_poll_refusals.rs`, `agent_reconnects.rs`, `agent_transports.rs`, `enrichment_catch_up.rs`, `enrichment_record_issues.rs`, `evidence_coverage.rs`, `evidence_owner_guards.rs`).

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -2 × 5 = -10
Medium Violations:       -3 × 2 = -6
Low Violations:          -4 × 1 = -4

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +5
  All Test IDs:          +0
                         --------
Total Bonus:             +10

Raw Deduction Score:     90/100
Score Cap:               79
Effective Score:         79/100
Grade:                   C
```

Dimension scores of the workers (information only): determinism 80, isolation 100, maintainability 77, performance 100.

## Critical Issues (Must Fix)

No registry CRITICAL row fired. For the team verdict, Build fixes TR1 to TR4 (medium) as ordinary test changes.

## Recommendations (Should Fix)

The registry rows of this run, each at its registry severity. For the team verdict the two HIGH rows are triaged low; that triage is an unattended decision, and Daniel can reverse it. It changes no count and no score.

### 1. [H1] A fixed wait after SIGHUP

`control-plane/tests/bundle_operator.rs:111`: `std::thread::sleep(Duration::from_secs(2))`, then `assert!(running.0.try_wait()?.is_none())`. The wait cannot make the test fail at random (the stub answers after 120 s), and the test fails for its rule (K9). A process that stops later than 2 s after SIGHUP passes. Fix: give the stub a short delay, send SIGHUP during the download, then poll under `WAIT` for exit 0 and the bundle in the output folder. Reference: `test-quality.md` (no hard waits), `timing-debugging.md` Example 3. Team triage: low (TR11).

### 2. [H2] The UTC date from the live clock on both sides

`control-plane/tests/blackbox/bundle/sources.rs:87`: `today: Offset::UTC.to_datetime(Timestamp::now()).date()`; the binary reads its own date (`control-plane/src/feeds/bundle/create.rs:98`). A change of the UTC day between the two gives a false failure of three tests, by reading. Fix: a guard in `Sources::published` that waits past a UTC midnight closer than the longest run, as `tests/blackbox/evidence.rs:129` (`clear_of_month_change`) does for months. Reference: `timing-debugging.md` Example 4. Team triage: low (TR12); `enrichment_catch_up.rs:27` and `enrichment_records.rs:54` (Story 4.4, not in the review set) read the date in the same way (DW-163).

### 3. [M3] Three tests that assert three or more behaviours

- `control-plane/tests/bundle_scope.rs:70`: the empty scope, the fleet scope with its hidden list, `--out`, full mode, then the `create` round trip. Fix: move the `create` round trip (from line 174) into its own `#[sqlx::test]`.
- `control-plane/tests/bundle_create_refusals.rs:38`: the source failures, a wrong password at `sign`, the password not in the output, and an existing `--out`. Fix: move the existing `--out` part (lines 209-216) into its own test.
- `control-plane/tests/bundle_signing.rs:121`: the `sign-blob` flags, the password channel, the `verify-blob` flags. Fix: three tests over one wrapper helper.

Reference: `test-quality.md` (one concern, counted by subject).

### 4. [L6] Three bare values

`control-plane/tests/bundle_create.rs:61` (the KEV release time, a copy of `blackbox/bundle/sources.rs:91`), `control-plane/tests/bundle_operator.rs:111` (the 2 s), `control-plane/src/signing/tests.rs:58` (`91`, the DER length of a P-256 public key). Fix: a named constant or a one-line comment for each.

### 5. [L7] One test in another assertion style

`control-plane/tests/bundle_signing.rs:216`: `.expect(...)` in a test that returns `()`; its two siblings return `TestResult`. Convention: assertionStyle (8 of 8 sampled). Fix: return `TestResult` and use `.ok_or(...)?`.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut45`, with a clone of the build folder; removed after the runs), so the dev deployment never saw a mutated file. Each run changed one product file, ran the tests and restored the file from the workstation tree. A last `diff -r` of `control-plane/src`, `control-plane/tests` and the Dockerfile showed no difference.

Each standalone run had the 36 tests of the story that need no database (25 black-box, 11 unit). Each E run had `bundle_scope` against the session's own database Pod (`armoury-test-db-tea45-73805`, deleted by name).

Baselines of the copy: 36 of 36 (11.5 s of test time); `bundle_scope` 1 of 1.

Paths are under `control-plane/src/`. "fb" is `feeds/bundle`.

| ID | Mutation | Result |
| --- | --- | --- |
| V1 | `fb/verify.rs:212` no checksum comparison of a file | fails `any_changed_byte_fails_verification` |
| V2 | `signing/mod.rs` `verify_blob` without the strict check | fails `any_changed_byte_fails_verification` |
| V3 | `signing/mod.rs` `verify_blob` without `cosign verify-blob` | fails `any_changed_byte_fails_verification` and `the_key_password_reaches_cosign_only_through_its_environment` |
| V4 | `fb/verify.rs:149` no header comparison | fails `a_changed_header_padding_or_end_fails` |
| V5 | `fb/verify.rs:175` non-zero padding accepted | fails `a_changed_header_padding_or_end_fails` |
| V6 | `fb/verify.rs:199` any number of zero blocks at the end | fails `a_changed_header_padding_or_end_fails` |
| V7 | `fb/verify.rs:66` no header time against `created_at` | fails `a_changed_header_padding_or_end_fails` |
| V8 | `fb/verify.rs` an entry that the manifest does not list is accepted | fails `an_added_removed_or_repeated_entry_fails` |
| V9 | `fb/verify.rs` no order check | fails `a_reordered_oversized_or_crowded_bundle_fails` |
| V10 | `fb/verify.rs:118` a repeated entry is accepted | fails `an_added_removed_or_repeated_entry_fails` |
| V11 | `fb/verify.rs:112` no entry type check | **36 of 36 pass** (another check refuses; advisory) |
| V12 | `fb/verify.rs:115` no safe-path check | **36 of 36 pass** (another check refuses; advisory) |
| A10 | `fb/verify.rs:131` the second entry need not be the signature | fails `an_added_removed_or_repeated_entry_fails` |
| X3 | `fb/verify.rs:170` no "cut short" check | fails `a_changed_header_padding_or_end_fails` |
| A7 | `fb/verify.rs:199` any bytes in the last block | **36 of 36 pass** (TR2) |
| K6 | `fb/verify.rs:64` the manifest is read without its rules | fails `a_signed_manifest_that_breaks_a_rule_fails` |
| X1 | `fb/create.rs` the tar headers carry mode 0600 | fails `a_changed_header_padding_or_end_fails` |
| S5 | `fb/create.rs:227` the printed command names the signing key when it is not `*.key` | **36 of 36 pass** (TR6) |
| S8 | `fb/create.rs` no signing probe before the downloads | fails `a_failed_source_leaves_no_bundle` and the password test |
| S9 | `signing/mod.rs` a relative key file is not resolved | fails `relative_key_paths_sign_and_the_printed_command_verifies` |
| S11 | `signing/mod.rs:70` the signature file stays as cosign wrote it | **36 of 36 pass** on darwin-arm64 (TR5) |
| K4 | `signing/mod.rs:63` `sign-blob` without `--tlog-upload=false` | fails 24 tests |
| K5 | `fb/create.rs:60` a missing `COSIGN_PASSWORD` is an empty password | fails `create_needs_the_key_password_in_the_environment` |
| A9 | `Dockerfile:91` the cosign binary is checked against its own sum | **36 of 36 pass** (TR1) |
| A9b | `Dockerfile:94` no `cosign version` | **36 of 36 pass** (TR1) |
| C4 | `fb/sources/records.rs:51` a missing older delta ends the plan | fails `a_failed_source_leaves_no_bundle` |
| C5 | `fb/sources/records.rs` no baseline of yesterday | fails `without_todays_baseline_yesterdays_is_carried` |
| C7 | `fb/sources/records.rs` a delta enters without the online parser | fails `a_failed_source_leaves_no_bundle` |
| K11 | `fb/sources/records.rs` a baseline below the minimum is carried | fails `a_failed_source_leaves_no_bundle` |
| K7 | `fb/sources/records.rs:154` a full-mode scope gets fleet OSV | fails `a_full_mode_scope_carries_the_mirror_and_the_deltas` and `a_failed_source_leaves_no_bundle` |
| C38 | `fb/sources/records.rs:178` the scope's IDs are not used | fails `a_fleet_bundle_holds_every_feed_with_its_manifest`, `fleet_osv_asks_only_for_the_scope`, `a_failed_source_leaves_no_bundle` |
| G11 | `fb/sources/records.rs:207` fleet OSV without a record gets the Unix epoch | **36 of 36 pass** (TR7) |
| A1 | `fb/sources/mod.rs:79` `retrieved_at` is the published time | **36 of 36 pass** (TR3) |
| A2 | `fb/create.rs:184` the `.partial` guard is inverted | **36 of 36 pass** (TR4) |
| A3 | `fb/create.rs:137` the tar goes to the final name | **36 of 36 pass** (TR4) |
| C17 | `fb/create.rs:123` `create` does not check its own manifest | **36 of 36 pass** (advisory) |
| G14 | `fb/create.rs:221` the report prints `0 bytes` | **36 of 36 pass** (TR10) |
| K1 | `fb/create.rs:57` `create` runs when air-gapped | fails `air_gapped_refuses_to_create` |
| K2 | `fb/create.rs:46` no signal handling | fails both signal tests |
| K3 | `fb/create.rs:77` the staging folder is in the temp folder | fails both signal tests |
| K9 | `fb/create.rs` a SIGHUP handler | fails `a_hangup_that_the_caller_ignores_does_not_stop_create` |
| K10 | `fb/create.rs:70` an existing `--out` is replaced | fails `a_failed_source_leaves_no_bundle` |
| K12 | `fb/create.rs:169` the manifest records another scope checksum | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| SC3 | `fb/scope.rs` an ID that is no safe ID is accepted | fails `a_bad_scope_is_refused_before_any_download` and the unit test |
| SC10 | `fb/scope.rs:179` no cap on packages | **36 of 36 pass** (TR9) |
| SC11 | `fb/create.rs:164` no size cap on the scope file | **36 of 36 pass** (TR9) |
| SC14 | `fb/scope.rs:176` `created_at` of a scope is not read as a time | **36 of 36 pass** (TR9) |
| A4 | `fb/scope.rs:49` an unknown field in a `package` object is accepted | **36 of 36 pass** (TR8) |
| A5 | `fb/manifest.rs:61` an unknown field in a file entry is accepted | **36 of 36 pass** (TR8) |
| A6 | `fb/manifest.rs:33` an unknown field in the manifest scope is accepted | **36 of 36 pass** (TR8) |
| A8 | `fb/manifest.rs:152` `osv` may list any number of files | **36 of 36 pass** (TR9) |
| M1 | `fb/manifest.rs:104` a path may be listed two times | **36 of 36 pass** (TR9) |
| M2 | `fb/manifest.rs:90` the scope checksum format is not read | **36 of 36 pass** (TR9) |
| X2 | `fb/manifest.rs:88` `created_by` is not checked | **36 of 36 pass** (TR9) |
| E1 | `fb/scope.rs` the export keeps an alias that is no safe ID | fails `bundle_scope` |
| E3 | `enrichment/records.rs:113` the export lists the aliases of a removed artifact | fails `bundle_scope` |
| E4 | `fb/scope.rs` no warning for dropped entries | fails `bundle_scope` |
| E5 | `fb/scope.rs` the export writes no CVE List base | fails `bundle_scope` |
| E6 | `enrichment/records.rs:103` the export lists the packages of a removed artifact | fails `bundle_scope` |
| E7 | `fb/scope.rs:66` full mode lists packages and IDs | fails `bundle_scope` |

Totals: 60 mutations; 37 fail a test; 23 keep every test green.

Repeat runs: the three `bundle_operator` tests (signals, real time) passed 45 of 45 with `--stress-count 15`. The 36 tests passed 180 of 180 with `--stress-count 5`.

## Best Practices Found

### 1. A control before each tamper table

`control-plane/tests/blackbox/bundle/archive.rs:211` (`verified`) runs `verify` on the bundle as created before any change, and `bundle_verify_tar.rs:25` verifies the same entries put together again. A failure of a tamper case is then the change, not the test's own tar code.

### 2. A refusal is exit 1 and one reason line

`control-plane/tests/blackbox/bundle/mod.rs:121-138`: `refused` is exit 1 (not a panic, not a signal), and `reason_holds` requires exactly one `armoury bundle: ` line that holds every part. The Code Review added both after two reason checks passed on log lines.

### 3. The attacker's success as the control

`control-plane/tests/bundle_verify.rs:137`: the bundle that the attacker signed again verifies with the attacker's key. The refusal by the operator key at line 138 is then the key check and not a broken bundle.

## Test File Analysis

### Reviewed Files

`control-plane/tests/`: `bundle_create.rs` (244 lines, 4 tests), `bundle_create_plans.rs` (146, 5), `bundle_create_preconditions.rs` (166, 3), `bundle_create_refusals.rs` (218, 1), `bundle_operator.rs` (202, 3), `bundle_scope.rs` (207, 1), `bundle_signing.rs` (273, 3), `bundle_verify.rs` (195, 3), `bundle_verify_tar.rs` (238, 3); helpers `blackbox/bundle/mod.rs` (296), `sources.rs` (156), `archive.rs` (256). `control-plane/src/`: `feeds/bundle/tests.rs` (267, 6 tests), `signing/tests.rs` (85, 5 tests).

Read as context, not scored: `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept` (the DW-152 parser change) and the stub changes in `blackbox/records_stub.rs` and `blackbox/enrichment_stub.rs`.

### Assertions Analysis

Std `assert!` and `assert_eq!` with a message, `TestResult` and `?`. No assertion is conditional or unreachable. Loops run over fixed tables, and a count guards each loop that could be empty (`bundle_verify.rs:110`, `bundle_signing.rs:155`).

### Test levels

The black-box level is right for the commands, the tar bytes and cosign. The unit level holds the manifest and scope rules and the strict signature check. The findings TR4 (b), TR8 and TR9 belong at the unit level.

## Context and Integration

### What the Context Said

The spec's five ACs, the Always and Never lists, the I/O matrix and the `## AC-to-test` table, and architecture "Offline feed bundles", items 1 to 8. Each table row is true: the 33 named tests each exist as a `fn`, and `tests/standalone.rs:5-12`, `tests/database.rs:23` and the two `mod tests;` lines declare their files. Row 1 is a manual check of the architecture document, which holds the format.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`

### Excluded From Review Set

None. `control-plane/tests/standalone.rs` and `database.rs` (new `mod` lines) hold no test.

### Test runs of this session

All on the tree of `zzmpwpqz` (`885d059d2e0b`), in the copy; the review change `rkoxlqpw` holds documents only.

- The 36 standalone and unit tests of the story: 36 of 36 (`cargo nextest run -p armoury --locked --no-fail-fast -E 'test(/^bundle_/) | test(/feeds::bundle::tests|signing::tests/)'`), then 180 of 180 with `--stress-count 5` (0 failed).
- The three `bundle_operator` tests: 45 of 45 with `--stress-count 15` (0 failed).
- `bundle_scope` against the session's database Pod: 1 of 1 (`--profile ci-db -E 'test(bundle_scope)'`, `DATABASE_URL` to a port-forward of the Pod).
- A probe test that existed only in the copy (a fleet scope with no package and no ID, then one with a single unknown ID): passed; its output is the basis of TR7. Its first build failed on a name that shadowed a helper (a defect of the probe, not of the product).
- The 60 mutation runs above.
- Not run here: the full `mise run check` and `mise run check:test-db` (the Code Review's runs of record on this tree: all steps pass with `MISE_SHELLCHECK_VERSION=0.12.0`; `check:test-db` 225 of 226 with the DW-129 load failure), `mise run check:codeql` and `mise run e2e` (close stage).

### Dev environment

`localhost:8080/readyz` answered 200. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `feeds/bundle/verify.rs`, `create.rs`, `manifest.rs`, `scope.rs` and `signing/mod.rs`; `armoury` started at 01:16:03 UTC, after the last product edit (01:13:15 UTC).

In the Pod (x86_64, `ARMOURY_OSV_MODE=fleet`, not air-gapped):

- `armoury bundle scope --out`: exit 0, nothing on stderr; the seven fields; `fleet`, base `2026-12-13`, 2,110 packages, 812 IDs; no `?`, no `#`, and none of the database password, the S3 secret key or the master key.
- The Pod's image has no cosign, so `cosign-linux-amd64` 3.1.6 went into the Pod's `/tmp` and matched the pinned SHA-256. `armoury bundle create --key operator.key --scope scope.json --out fleet.tar` against the real sources: exit 0 in 46 s, 225,567,232 bytes, six entries (current base, no CVE List file), one WARN line on stderr for the test-only cosign path. The printed `armoury bundle verify --key operator.pub fleet.tar` printed `fleet.tar verifies`, exit 0.
- One changed byte in each of the Grype DB data, the manifest, the last byte of the OSV zip, the first byte of the KEV file, the mode field of the EPSS header, the signature's hint and the `3` of `v0.3`; one appended byte; another public key. Each run printed one reason line that names the entry or the file. The exit codes of these nine runs were not captured (the command ended in a pipe); the black-box tests hold exit 1.
- The probe files of this session were removed.

## Knowledge Base References

`criteria-registry.md`, `test-quality.md`, `test-levels-framework.md`, `timing-debugging.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Build fixes TR1 to TR4 as test changes, and TR5 to TR10 and TR14 where the change is small. A product change is allowed only where a new test shows a defect; then fix the code, never the expectation.
2. Run `mise run check` and `mise run check:test-db`, then run the test review again.

### Optional

1. TR11 to TR13 (the registry rows).
2. The advisory observations.

## Decision

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`: four medium findings are open).

The tests of the tamper rule, the signature, the scope export and the refusals are strong: each main rule that this session removed fails a test. The four open items are narrow. Each one is a rule that the story states and that no test can see: the pinned sum inside the image's checksum check, the content of the last tar block, the value of `retrieved_at`, and the `.partial` file.

Model note: the four registry workers and the two AC auditors ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session read every file, ran the mutations, the test runs and the dev checks, and confirmed each auditor claim by a run before it became a finding.
