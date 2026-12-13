---
workflowType: 'testarch-test-review'
stepsCompleted: ['step-01-load-context', 'step-02-discover-tests', 'step-03-quality-evaluation', 'step-03f-aggregate-scores', 'step-04-generate-report']
lastStep: 'step-04-generate-report'
lastSaved: '2026-12-13'
inputDocuments:
  - '_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md'
  - '_bmad-output/planning-artifacts/architecture.md (Offline feed bundles, items 1-8)'
  - '_bmad-output/implementation-artifacts/deferred-work.md (DW-163, the decision line)'
  - 'project-context.md'
  - '_bmad/custom/story-lifecycle.md'
  - '_bmad/custom/jj-vcs.md'
  - '_bmad/custom/linear-workflow.md'
  - '.agents/skills/bmad-testarch-test-review/steps-c/criteria-registry.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-quality.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/data-factories.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/selective-testing.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-healing-patterns.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md'
---

# Test Quality Review: Story 4.5 (Offline feed bundle format and creation)

**Quality Score**: 79/100 (C - Acceptable; registry rows only, see "Recommendations (Should Fix)")
**Raw Deduction Score**: 94/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 94, 79) = 79.
**Review Date**: 2026-12-13 (fifth run; the first four runs each gave 79/100, C, Request Changes)
**Review Scope**: directory (the story's 19 test and test-support files at `lqzlvuvt`, `8565bd6bd76f`); the fifth run checked the fix change `lqzlvuvt` (`test(story-4.5): address the fourth TEA test review`) against each finding of the fourth run, and looked for new gaps
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `tulpqony`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Build fixed TR32 to TR39 of the fourth run, and each fix can fail for its rule. The product is right in every check on the dev deployment. The AC audit of this run found no high or medium finding. It found six low items; each has an owner in the deferred-work ledger.

**Recommendation**: Request Changes (the registry rule only: one HIGH row, H2, which DW-163 owns). Team verdict: `test_review: 'passed'`.
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (1 High). The team rule decides the verdict of the spec: no high or medium finding is open. The one HIGH row is the live UTC date of the stubs. Daniel decided on 2026-12-13 that DW-163 owns it and that it is not an open finding of this story. The three MEDIUM rows are M3 structure rows; they count as low for the team verdict, as in Stories 3.2 and 3.4.

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The story has 45 test functions: 28 black-box tests of the `armoury` binary with stub sources and the pinned cosign, 1 database test, and 16 unit tests. The `## AC-to-test` table names all 45, and the Story 4.4 parser test of DW-152. Each name exists in the named file, and a runner reaches each file.

The fix change `lqzlvuvt` holds test code, test-support code and documents only. No product file changed. No assertion was weakened or removed. Two `starts_with` checks of `source` became `assert_eq!` (TR35), and the `^= 1` change of the signature value became a change to another base64 character (TR32). The three changes after `lqzlvuvt` hold documents only.

This session did not rely on the records of Build. It made 38 product mutations in a copy of the repository. 32 fail a test. 6 keep every test green. All ten mutations that kept the tests green in the fourth run now fail a test. All 21 mutations that this session chose itself fail a test. The 6 green ones came from the two AC auditors, and each was confirmed by a run before it became a finding.

No product defect was found.

### Key Strengths

- The proof that `verify` needs the verdict of cosign is dependable now. With `verify_blob` ignoring the result of `cosign verify-blob`, `another_key_fails` and `any_changed_byte_fails_verification` failed in 10 of 10 repeat runs. In the fourth run the full run was green.
- A gap inside the CVE List delta list has its own row, with a fault that restores the stub and a guard that the saved delta was published (`bundle_create_refusals.rs:47-67`, `:148-156`).
- The byte comparisons are pinned against the stub's own form. The KEV bytes must differ from a pretty re-write, and the OSV member must differ from the compact record (`bundle_create.rs:107-115`, `:172-181`).
- The image pin test reads the `dev` stage and the last stage apart, so a final image without cosign fails it (`bundle_signing.rs:306-327`).
- The repeat runs are stable: 225 of 225 for the 45 tests without a database, and 165 of 165 for the operator, verify, tar, names and signature-form tests.

### Key Weaknesses

- [H2] `control-plane/tests/blackbox/bundle/sources.rs:91`: the stubs and the binary each read the UTC date from the live clock (owned by DW-163).
- [M3] `control-plane/tests/bundle_scope.rs:70`: one test asserts five subjects of two commands.
- [M3] `control-plane/tests/bundle_create_refusals.rs:38`: the table of failed sources is followed by three other subjects.
- [M3] `control-plane/tests/bundle_signing.rs:126`: one test asserts the password channel, the cosign flags and the run folders.
- [L6] `control-plane/tests/bundle_create.rs:103`: the KEV release time is a bare copy of a fixture value.

### Advisory Observations

- `control-plane/tests/blackbox/bundle/mod.rs:29`: `Workspace::create` names its folder from the label and the clock only, with `create_dir_all`. The 28 labels are unique today. DW-80 and DW-166 have this site.
- `control-plane/tests/blackbox/bundle/mod.rs:82`, `bundle_signing.rs:48`, `bundle_verify.rs:40`: three direct cosign calls have no time limit, and `.config/nextest.toml` sets none. The calls are offline (DW-166).
- `control-plane/tests/bundle_operator.rs:122`: the signal test keeps the stub's answer away with a 120 s delay. `hold(true)`, which the SIGHUP test uses at line 135, gives the same order by a condition.
- `control-plane/tests/bundle_create_refusals.rs:167-172`: the fault "the baseline has fewer records than the minimum" is never turned off. No later row reads that baseline.
- `control-plane/tests/bundle_operator.rs:29-32`: `Running::stderr` reads the stderr pipe only after the child exited. A child that writes more than the pipe buffer would block until `WAIT` ends the test with an error.
- `control-plane/tests/bundle_scope.rs:99`, `:107`: the `enrichment.snapshots` insert is written two times here and in three files outside the review set. A shared helper is due (AGENTS.md, third use).

### Summary

No test is disabled, focused, tautological or without an assertion, and no stub is asserted against itself. The registry found 0 CRITICAL, 1 HIGH, 3 MEDIUM and 5 LOW rows (fourth run: 0, 2, 3, 4). The H1 row of the fourth run does not fire now. The AC audit found 0 high, 0 medium and 6 low findings. The team verdict is `passed`.

## Fourth run findings: status

Each line gives the fix and the mutation run of this session that now fails a test. The run IDs are in "Mutation runs".

| Finding | Fixed | Where | Runs that now fail a test |
| --- | --- | --- | --- |
| TR32 the verdict of `cosign verify-blob` (medium) | yes | `tests/bundle_verify.rs:56-70`, `:95-98`, `:177-194` | D1a (2 tests, 10 of 10 repeat runs) |
| TR33 a missing delta after the first one (medium) | yes | `tests/bundle_create_refusals.rs:47-67`, `:148-156` | D11 |
| TR34 the name of a KEV failure | yes, for the parse path | `tests/bundle_create_refusals.rs:104-116` | D12 (the download path: TR43) |
| TR35 the `source` by equality | yes | `tests/bundle_create.rs:138`, `:168` | D13, D13b |
| TR36 cosign in the `dev` stage and in the final image | yes | `tests/bundle_signing.rs:306-327` | D1b, D1b2 |
| TR37 forms that no serialiser writes | yes | `tests/blackbox/enrichment_stub.rs:96-98`; `tests/blackbox/records_stub.rs:110-116`; `tests/bundle_create.rs:107-115`, `:172-181` | X1, X6 |
| TR38 `created_at` and a covered ID in the export | yes | `tests/bundle_scope.rs:82`, `:105-123`, `:141` | D22, D21 (database runs) |
| TR39 the midnight guard | yes | `tests/blackbox/bundle/sources.rs:166-184` | not applicable (registry H1 does not fire) |
| TR40 (optional) | not done | see TR48 | not applicable |

Earlier runs: TR1 to TR12, TR14, TR15 to TR21 and TR23 to TR30 were fixed and confirmed in the second, third and fourth runs. TR13, TR22 and TR31 are optional and were not done.

TR32 in detail. The attacker's signature with the operator's hint passes the hint check, the digest check and the base64 check of `check_strictly`, so only cosign refuses it. The changed middle character of the signature value is `B` or `C`, so the text stays canonical base64, and only cosign refuses it. Neither result depends on the key pair or the signature of the run.

## AC audit findings of the fifth run

"Proven" means a mutation run of this session: with the product change, all 45 standalone and unit tests stay green (for TR41 and TR42: the database test stays green).

Triage for the team verdict, as in the fourth run. Medium: an AC or a row of the I/O matrix names the rule, and with the break the operator gets a wrong result without a failure (a bundle that verifies when it must not, a bundle that is written when it must not be, or a bundle with missing data). Low: the result stays right and a text or a cost is wrong, or only the Always text or the architecture names the rule.

### High and medium (open)

None.

### Low (open; each has a ledger entry, because no Build session follows a passed review)

**TR41 (AC 2 "a full snapshot only when the target instance has no base"; architecture item 5).** The one full-mode run of `bundle scope` asserts `osv_mode`, `packages` and `vulnerability_ids`, not `cve_list_base` (`control-plane/tests/bundle_scope.rs:196-202`). Proven: `.filter(|_| osv_mode == OsvMode::Fleet)` on the base in `scope::export` (`control-plane/src/feeds/bundle/scope.rs:62`, C1). A full-mode instance then exports no base, and `create` carries the CVE List baseline in place of the deltas, with exit 0.

This is the item of this run that is nearest to medium, because AC 2 names the rule. It is low for these reasons. The bundle stays valid and complete. The instance has the same CVE List after an import. The cost is about 620 MB in a bundle that holds the 2.7 GB mirror, and the size aim of AC 2 is for the fleet-scoped bundle. The fleet-mode export asserts the base (`bundle_scope.rs:125`), and `a_full_mode_scope_carries_the_mirror_and_the_deltas` holds the `create` side. Fix: `assert_eq!(mirror["cve_list_base"], base);` after line 202. Owner: DW-165 (Story 4.12).

**TR42 (Always "aliases of in-scope findings (`IN_SCOPE`)"; architecture item 5).** Proven: `WHERE ({IN_SCOPE}) OR a.connection_id IS NULL` in `records::fleet_aliases` (`control-plane/src/enrichment/records.rs:113`, C3). The export then lists the IDs of software whose connection was deleted. The fixture has both artifacts on one connection, so the only case out of scope is the removed artifact. AC 3 does not forbid more CVE IDs. Fix: a third artifact with one finding alias and a null connection, and that alias in the `hidden` list (`bundle_scope.rs:151`). Owner: DW-165 (Story 4.12).

**TR43 (matrix "KEV 500 ... exit non-zero with the source and reason").** Proven: `failed("epss", error)` on the KEV download (`control-plane/src/feeds/bundle/sources/mod.rs:128`, C2). The HTTP 500 row fails KEV and EPSS together and takes either name (`bundle_create_refusals.rs:96`); the row of TR34 holds the parse path. The exit code stays right, and no bundle is written. The Build review of the fourth test review fixes rejected this item as low (Review Triage Log, row 12). Fix: a fault for one path of the enrichment stub and two rows. Owner: DW-166 (Story 4.6).

**TR44 (Always "Commands").** Proven: `("verify", [bundle, ..], Some(key))` in `bundle::parse` (`control-plane/src/feeds/bundle/mod.rs:118`, L1). `verify` with two bundles then checks only the first one and exits 0. The product gives a usage error today. Fix: `"verify --key k.pub a.tar b.tar"` in the refused list (`control-plane/src/feeds/bundle/tests/mod.rs:43`). Owner: DW-166.

**TR45 (Never "no password ... in argv or logs").** Proven: a `tracing::debug!(?env, ...)` line before the cosign call (`control-plane/src/signing/mod.rs:122`, L2). Each test runs the binary with a cleared environment, so the log level is `info` and a debug line is never written. Fix: `RUST_LOG=trace` in the environment of `the_key_password_reaches_cosign_only_through_its_environment` (`bundle_signing.rs:141`), after a check that the test is green with it today. Owner: DW-166.

**TR46 (AC 4 "a matching offline verification command is printed"; the class of TR6).** Proven: `key.replace(".key", ".pub")` in `report` (`control-plane/src/feeds/bundle/create.rs:241`, L3). A key at `.keys/operator.key` then prints another folder. The printed command fails visibly. Fix: a third `create` in `relative_key_paths_sign_and_the_printed_command_verifies` with the key at `.keys/operator.key`. Owner: DW-166.

**TR47 (this spec; done).** Row 4 of the `## AC-to-test` table did not name `bundle_create_refusals.rs::a_failed_source_leaves_no_bundle`, whose wrong-password row (`:261`) and password assertions (`:298`) are AC 4. This session added the name to row 4.

**TR48 (registry rows; optional).** See "Recommendations (Should Fix)". H2 is owned by DW-163. The M3, L6 and L7 rows are in DW-166. TR22, TR31 and TR40 are unchanged.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | no `#[ignore]`; each file is declared to a runner |
| Explicit assertions (C3, C4, C6, H10) | PASS | 0 | the `is_err()` tables assert accept against refuse, each with a control |
| Stub asserted against itself (C5) | PASS | 0 | each stub or wrapper is read after a run of the real binary |
| Hard waits (H1) | PASS | 0 | four sleeps, each a poll on a condition with a deadline (`sources.rs:182`, `blackbox/bundle/mod.rs:187`, `bundle_operator.rs:188`, `:219`) |
| Wall-clock fixture (H2) | FAIL | 1 | `blackbox/bundle/sources.rs:91` (DW-163) |
| Conditional assertions (H3) | PASS | 0 | `bundle_create_refusals.rs:277` and `bundle_verify.rs:134` read a constant of the case table |
| Shared state (H4) | PASS | 0 | each test has its own workspace, key pair, stubs on port 0 and a cleared child environment |
| File size (H5) | PASS | 0 | largest file 347 lines (`bundle_create.rs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates |
| Repeated payload (M2) | PASS | 0 | no shape is built three times in one file |
| Test checks unrelated things (M3) | WARN | 3 | `bundle_scope.rs:70`, `bundle_create_refusals.rs:38`, `bundle_signing.rs:126` |
| No grouping (M4) | PASS | 0 | each file is a Rust module, so a failure prints with its module path |
| Unawaited async (M6) | PASS | 0 | two async tests; each future is awaited |
| Unexplained values (L6) | WARN | 4 | `bundle_create.rs:103`, `bundle_scope.rs:157`, `tests/tar.rs:32`, `signing/tests.rs:58` |
| Assertion style (L7) | WARN | 1 | Convention: assertionStyle (8 of 8 sampled); `bundle_signing.rs:240` |
| BDD naming (L5) | PASS | 0 | Convention: bddNaming (8 of 8 sampled); all 45 names state behaviour |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repository uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the packages are not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline (measured again in this session): 85 Rust test files outside the review set in `control-plane/tests/`, the closest 40 scanned, 8 read (`agent_connection_states.rs`, `agent_long_poll_refusals.rs`, `agent_reconnects.rs`, `agent_transports.rs`, `enrichment_catch_up.rs`, `enrichment_record_issues.rs`, `evidence_coverage.rs`, `evidence_owner_guards.rs`). priorityMarkers 0 of 8, testIds 0 of 8, networkFirst 0 of 8, playwrightUtils 0 of 8, bddNaming 8 of 8, dataFactories 8 of 8, fixtures 8 of 8, assertionStyle 8 of 8.

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -1 × 5 = -5
Medium Violations:       -3 × 2 = -6
Low Violations:          -5 × 1 = -5

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +5
  All Test IDs:          +0
                         --------
Total Bonus:             +10

Raw Deduction Score:     94/100
Score Cap:               79
Effective Score:         79/100
Grade:                   C
```

Dimension scores of the workers (information only): determinism 90, isolation 100, maintainability 75, performance 100.

## Critical Issues (Must Fix)

No registry CRITICAL row fired. The AC audit found no high or medium finding. No fix is necessary before the close stage.

## Recommendations (Should Fix)

The registry rows of this run, each at its registry severity. None lets a broken rule pass.

### 1. [H2] The UTC date from the live clock on both sides

`control-plane/tests/blackbox/bundle/sources.rs:91`: `today: Offset::UTC.to_datetime(Timestamp::now()).date()`; the binary reads its own date (`control-plane/src/feeds/bundle/create.rs:62`, `:98`). The value sets the day boundary of the CVE List. The guard `clear_of_day_change` (`:166-184`) returns only when 300 s or more are left to a UTC midnight, so a false failure needs a test that runs for more than 300 s; the longest test of the story takes 13 s. Fix: the pinned date `ARMOURY_TEST_TODAY`. Daniel decided it on 2026-12-13 as one separate change after this story closes (DW-163, decision line). Reference: `timing-debugging.md`. Not an open finding of this story.

### 2. [M3] One test that asserts five subjects of two commands

`control-plane/tests/bundle_scope.rs:70`: the `bundle scope` document of an empty and of a filled instance, the `--out` file and the failed `--out`, the full mode, and a `bundle create` run. Fix: keep the document under the present name and move the other subjects into their own tests; share the seed data, not the assertions. Reference: `test-quality.md` (one concern, counted by subject). Owner: DW-166.

### 3. [M3] A failure table with three more subjects

`control-plane/tests/bundle_create_refusals.rs:38`: after the table of 18 failures, the test also holds the password check, the folder at `<out>.partial` and the second `create` to one `--out`. Fix: move the last two into their own tests. Owner: DW-166.

### 4. [M3] The password test also holds the cosign flags and the run folders

`control-plane/tests/bundle_signing.rs:126`: the password channel, the flags of the `sign-blob` and `verify-blob` calls, and the life of cosign's folders. Fix: the wrapper as a helper of the file, and one test for each subject. Owner: DW-166.

### 5. [L6] Four bare values

`control-plane/tests/bundle_create.rs:103` (the KEV release time, a copy of `blackbox/bundle/sources.rs:95`), `control-plane/tests/bundle_scope.rs:157` (`"%zz"` and `"gone"`, markers of the fixture in `enrichment_osv.rs`), `control-plane/src/feeds/bundle/tests/tar.rs:32` (the ustar field offsets and the octal time) and `control-plane/src/signing/tests.rs:58` (`91`, the DER length of a P-256 public key). Fix: a named constant or a one-line comment for each. Owner: DW-166.

### 6. [L7] One test in another assertion style

`control-plane/tests/bundle_signing.rs:240`: `.expect(...)` in a test that returns `()`. Convention: assertionStyle (8 of 8 sampled). Fix: return `TestResult` and use `.ok_or(...)?`. Owner: DW-166.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut45e`, with a clone of the build folder; removed after the runs), so the dev deployment never saw a mutated file. Each run changed one product file (D1b, D1b2: `control-plane/Dockerfile`), ran the 45 tests that need no database (28 black-box, 16 unit, and the DW-152 parser test) and wrote the file back from the workstation tree. A script checked that each mutation changed its file exactly one time, and each one compiled. A last `diff -rq` of `control-plane` showed no difference. The five database runs used the same copy and a database Pod of this session.

Baseline of the copy: 45 of 45 (18 s of test time); `bundle_scope` 1 of 1.

Paths are under `control-plane/src/`. "fb" is `feeds/bundle`.

| ID | Mutation | Result |
| --- | --- | --- |
| D1a | `signing/mod.rs:91` `verify_blob` ignores the result of `cosign verify-blob` | fails `another_key_fails`, `any_changed_byte_fails_verification`; both in 10 of 10 repeat runs |
| D11 | `fb/sources/records.rs:51` a missing delta after the first one ends the list | fails `a_failed_source_leaves_no_bundle` |
| D12 | `fb/sources/mod.rs:127` a KEV parse failure has the name `epss` | fails `a_failed_source_leaves_no_bundle` |
| D13 | `fb/sources/records.rs:206` the fleet OSV `source` is the API URL with `v1/querybatch` | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| D13b | `fb/sources/records.rs:72` the delta `source` is the releases URL with the base date | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| D1b | `Dockerfile:102` a second cosign copy in the `dev` stage | fails `the_image_and_the_gate_pin_the_same_cosign` |
| D1b2 | `Dockerfile:112` no cosign copy in the final image | fails `the_image_and_the_gate_pin_the_same_cosign` |
| X1 | `fb/sources/records.rs:200` each fleet OSV record written again as compact JSON | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| X6 | `fb/sources/mod.rs:137` the KEV document written again by `manifest::written` | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| D22 | `fb/scope.rs:90` the export's `created_at` is the Unix epoch | fails `the_scope_lists_only_vulnerability_ids_and_package_coordinates` (database run) |
| D21 | `fb/scope.rs:72` the export uses `records::uncovered_aliases` | fails the same test (database run) |
| N-V1 | `fb/verify.rs:66` no check of the header time against `created_at` | fails `a_changed_header_padding_or_end_fails` |
| N-V2 | `fb/verify.rs:222` a listed file is compared by its size only | fails `any_changed_byte_fails_verification` |
| N-V3 | `fb/verify.rs:121` a repeated entry is accepted | fails `an_added_removed_or_repeated_entry_fails` |
| N-V4 | `fb/verify.rs:241` no check of the entry order | fails `a_reordered_oversized_or_crowded_bundle_fails` |
| N-V5 | `fb/verify.rs:231` an entry that the manifest does not list is accepted | fails `an_added_removed_or_repeated_entry_fails` |
| N-S1 | `signing/mod.rs:185` no check of the compact form | fails `a_byte_that_cosign_does_not_check_is_refused`, `a_spaced_signature_is_written_back_compact` |
| N-S2 | `signing/mod.rs:189` no check of the public-key hint | fails `any_changed_byte_fails_verification`, `a_byte_that_cosign_does_not_check_is_refused` |
| N-S3 | `signing/mod.rs:210` no check of the media type | fails 3 tests |
| N-C1 | `fb/create.rs:70` an existing `--out` is replaced | fails `a_failed_source_leaves_no_bundle` |
| N-C2 | `fb/create.rs:87` no signing probe before the downloads | fails `a_failed_source_leaves_no_bundle`, `the_key_password_reaches_cosign_only_through_its_environment` |
| N-C9 | `fb/create.rs:263` no Ctrl-C handler | fails `a_signal_during_a_download_leaves_nothing` |
| N-C10 | `fb/create.rs:77` the staging folder is in the temporary folder | fails the two signal tests |
| N-R5 | `fb/sources/records.rs:61` a delta is not read before it is staged | fails `a_failed_source_leaves_no_bundle` |
| N-R6 | `fb/sources/records.rs:122` a baseline of one record is accepted | fails `a_failed_source_leaves_no_bundle` |
| N-R8 | `fb/sources/records.rs:180` a listed ID is not checked | fails `a_failed_source_leaves_no_bundle` |
| N-R8b | `fb/sources/records.rs:194` a record's own ID is not checked | fails `a_failed_source_leaves_no_bundle` |
| N-R9 | `fb/sources/records.rs:260` an ID listed twice in the mirror is accepted | fails `a_failed_source_leaves_no_bundle` |
| N-R14 | `fb/sources/records.rs:178` the scope's IDs are not fetched | fails 4 tests |
| N-R15 | `fb/sources/records.rs:179` the records that the packages list are not fetched | fails 3 tests |
| N-R17 | `fb/sources/records.rs:92` no fallback to yesterday's baseline | fails `without_todays_baseline_yesterdays_is_carried` |
| E2 | `fb/scope.rs:74` an alias that is no safe ID stays in the export | fails `the_scope_lists_only_vulnerability_ids_and_package_coordinates` (database run) |
| C1 | `fb/scope.rs:62` a full-mode export has no `cve_list_base` | **`bundle_scope` passes**; 45 of 45 pass (TR41; database run) |
| C3 | `enrichment/records.rs:113` `fleet_aliases` also takes artifacts without a connection | **`bundle_scope` passes** (TR42; database run) |
| C2 | `fb/sources/mod.rs:128` a failed KEV download has the name `epss` | **45 of 45 pass** (TR43) |
| L1 | `fb/mod.rs:118` `verify` takes more than one bundle and checks the first | **45 of 45 pass** (TR44) |
| L2 | `signing/mod.rs:122` a debug log line with cosign's environment | **45 of 45 pass** (TR45) |
| L3 | `fb/create.rs:241` the public key path by `replace(".key", ".pub")` | **45 of 45 pass** (TR46) |

Totals: 38 mutations; 32 fail a test; 6 keep every test green. D1a to D21 are the ten green mutations of the fourth run and one more form of D1b. The 21 runs N-V1 to E2 are this session's own, chosen on the rules that the ACs and the I/O matrix name; all fail a test. The two AC auditors named C1, C2, C3, L1, L2 and L3 by reading. Not run: a cosign call without `--tlog-upload=false` (it can write to the public transparency log; `bundle_signing.rs:165` asserts the flag).

The counts of green mutations by run: 23 of 60, 19 of 59, 23 of 50, 9 of 48 (and one random result), and 6 of 38 in this run. This run has no green mutation at medium, and none among the mutations that the session chose itself.

Repeat runs on the unchanged tree: the 45 tests passed 225 of 225 with `--stress-count 5`. The `bundle_operator`, `bundle_verify`, `bundle_verify_tar`, `bundle_verify_names` and `bundle_signature_form` tests passed 165 of 165 with `--stress-count 15`.

## Best Practices Found

### 1. A case that only the external tool can refuse

`control-plane/tests/bundle_verify.rs:177-194`: the attacker's signature gets the operator's hint, so each local check passes, and the test requires cosign's own reason (`: cosign: the tool exited with status`). The control before it shows that the same bundle verifies with the attacker's key.

### 2. A fault that proves its own setup

`control-plane/tests/bundle_create_refusals.rs:47-67`: the gap fault saves the delta that it withdraws, asserts that the saved delta is not empty, and puts it back. A wrong setup fails the test; it cannot pass as the fault.

### 3. A guard against the test's own fixture

`control-plane/tests/bundle_create.rs:109-115`, `:177-181`: beside the equality with the served bytes, the test requires that those bytes differ from what a serialiser writes. A later change of the stub to a plain form fails the test.

## Test File Analysis

### Reviewed Files

`control-plane/tests/`: `bundle_create.rs` (347 lines, 4 tests), `bundle_create_plans.rs` (196, 6), `bundle_create_preconditions.rs` (166, 3), `bundle_create_refusals.rs` (342, 1), `bundle_operator.rs` (233, 3), `bundle_scope.rs` (237, 1), `bundle_signature_form.rs` (67, 1), `bundle_signing.rs` (328, 3), `bundle_verify.rs` (254, 3), `bundle_verify_names.rs` (83, 1), `bundle_verify_tar.rs` (284, 3); helpers `blackbox/bundle/mod.rs` (296), `sources.rs` (184), `archive.rs` (263). `control-plane/src/`: `feeds/bundle/tests/mod.rs` (93, 2 tests), `tests/manifest.rs` (204, 2), `tests/scope.rs` (141, 4), `tests/tar.rs` (96, 2), `signing/tests.rs` (110, 6).

Read as context, not scored: the product files of the story, `control-plane/Dockerfile`, `control-plane/tests/blackbox/mod.rs`, `blackbox/enrichment_stub.rs`, `blackbox/records_stub.rs`, `control-plane/src/enrichment/records.rs`, and `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept`.

### Assertions Analysis

Std `assert!` and `assert_eq!` with a message, `TestResult` and `?` in the black-box files; `.unwrap()` in the five unit files, each uniform. No assertion is conditional or unreachable. Loops run over fixed tables, and a count guards each loop that could be empty.

### Test levels

The black-box level is right for the commands, the tar bytes and cosign. The unit level holds the manifest and scope rules, the `.partial` guard, the tar bytes and the strict signature check. The fixes of the six low items are at the level of the test that each one names; TR44 is a unit case.

## Context and Integration

### What the Context Said

The spec's five ACs, the Always and Never lists, the I/O matrix, the `## AC-to-test` table and the findings TR1 to TR40; architecture "Offline feed bundles", items 1 to 8; the decision line of DW-163. Each table row is true: all 45 tests of the story and the DW-152 parser test are named, each exists as a `fn` in the named file, and `tests/standalone.rs:5-14`, `tests/database.rs:23`, `feeds/bundle/mod.rs:126-127`, `feeds/bundle/tests/mod.rs:4-6` and `signing/mod.rs:250-251` declare their files. Row 1 is a manual check of the architecture document. Row 4 now also names the wrong-password row (TR47).

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`
- Ledger: `_bmad-output/implementation-artifacts/deferred-work.md` (DW-163, DW-165, DW-166)

### Excluded From Review Set

None. `control-plane/tests/standalone.rs` and `database.rs` hold no test.

### Test runs of this session

All on the tree of `lqzlvuvt` (`8565bd6bd76f`), in the copy; the review change `tulpqony` holds documents only.

- The 45 tests without a database: 45 of 45 (`cargo nextest run -p armoury --locked --no-fail-fast -E 'test(/^bundle_/) | test(/feeds::bundle::tests|signing::tests/) | test(/a_severity_without_a_type/)'`), then 225 of 225 with `--stress-count 5` (0 failed).
- `bundle_operator`, `bundle_verify`, `bundle_verify_tar`, `bundle_verify_names` and `bundle_signature_form`: 165 of 165 with `--stress-count 15` (0 failed).
- `bundle_scope`: 1 of 1 with `--profile ci-db` against the database Pod of this session (`armoury-test-db-tea45e-1797190150`, deleted by name after the runs).
- The 38 mutation runs above, and 10 repeat runs of D1a.
- Not run here: the full `mise run check` and `mise run check:test-db` (Build's runs of record on this tree: all steps passed, `test-rust` 399 of 399; `check:test-db` 225 of 226 with the DW-129 timing test red), `mise run check:codeql` and `mise run e2e` (close stage).

### Dev environment

`localhost:8080/readyz` answered 200 before and after the checks. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `feeds/bundle/mod.rs`, `create.rs`, `verify.rs`, `manifest.rs`, `scope.rs`, `sources/mod.rs`, `sources/records.rs`, `signing/mod.rs`, `enrichment/osv/fleet.rs` and `main.rs`. Its `armoury` binary was built at 16:22:20 UTC, and no source file in the Pod is newer. The image has `/usr/local/bin/cosign` with the pinned `amd64` SHA-256, and no `ARMOURY_TEST_COSIGN` was set.

In the Pod (x86_64, `ARMOURY_OSV_MODE=fleet`, not air-gapped):

- `armoury bundle scope --out`: exit 0, nothing on stdout or stderr; `fleet`, base `2026-12-13`, 2,110 packages; no `?`, no `#`, no database password, no master key and no S3 secret key in the file. To a folder that is not there: exit 1, an empty stdout, the one line `armoury bundle: missing/scope.json: No such file or directory (os error 2)`, and no new folder.
- `create --scope` against the real sources: exit 0 in 42 s, `Created out/fleet.tar (227460608 bytes)`, the size of the file, nothing on stderr, the password not in the output. The printed `armoury bundle verify --key keys/operator.pub out/fleet.tar` printed `out/fleet.tar verifies`, exit 0.
- Six bundles with one changed byte each gave exit 1, an empty stdout, exactly one reason line and no byte outside printable ASCII on stderr. A data byte of the manifest and the last byte of the signature: `manifest.json: its signature does not verify with keys/operator.pub: cosign: the tool exited with status 1 ...`. A data byte of the KEV file: `components/kev/known_exploited_vulnerabilities.json: its size or SHA-256 is not the manifest's`. The last byte of the file: `exactly two zero blocks must end it, after its last entry`. Byte 1 of the first zero block: `entry 6: its path is empty or holds a byte outside ASCII 0x21 to 0x7E`. A header byte of the manifest: `manifest.json: its tar header is not the one ...`.
- TR32 on the product: another public key gave exit 1. A signature of the manifest by another key gave exit 1 with the attacker's hint and also with the operator's hint, each time with cosign's own reason. The control: the attacker's bundle verified with the attacker's key. The unchanged bundle verified again after the changes.
- A wrong `COSIGN_PASSWORD` gave exit 1 with one `sign:` reason line and no new file in the output folder.
- No `armoury-bundle-verify-` or `armoury-signing-` folder stayed in the Pod's `/tmp`. The probe folder of this session was removed.

## Knowledge Base References

`criteria-registry.md`, `test-quality.md`, `data-factories.md`, `test-levels-framework.md`, `selective-testing.md`, `test-healing-patterns.md`, `timing-debugging.md`.

## Next Steps

### Immediate Actions (Before Merge)

None from this review. The loop runs the close stage next: `mise run check:codeql`, `mise run e2e`, the push of `develop` and the `ci-gate` result.

### Follow-up Actions

1. DW-163: the pinned test date `ARMOURY_TEST_TODAY`, as one separate change after this story closes (Daniel's decision). It removes the H2 row and the midnight guard.
2. DW-165 (Story 4.12): TR41 and TR42, two small changes of `bundle_scope.rs`.
3. DW-166 (Story 4.6): TR43 to TR46, and the registry structure rows.

### For Daniel

- This is the fifth run. It is the first run without a medium finding. Each fix of the fourth run holds its rule against its mutation.
- One call is yours to reverse: TR41 is low in this review. AC 2 names its rule, so a strict reading gives medium. The break makes a full-mode bundle about 620 MB larger and changes no data on the instance. The fix is one assertion line (DW-165).
- The registry still gives Request Changes, because the H2 row stays until the change of DW-163. That is your decision of 2026-12-13, and this report follows it.
- The three M3 rows have been open since the first run as optional items. They are now in the ledger (DW-166), so they have an owner.

## Decision

**Recommendation**: Request Changes (the registry rule only: one HIGH row, H2, which DW-163 owns). Team verdict: `test_review: 'passed'`.

The fixes of the fourth run are complete, and each one holds its rule against a mutation. The product is right in every check of this session. No high or medium finding of the AC audit is open. Six low items and the registry rows have owners in the ledger (DW-163, DW-165, DW-166). The spec records `test_review: 'passed'`; its status stays `done` (Build complete), and the close stage runs next.

Model note: the four registry workers and the two AC auditors ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session read the product and test files, ran the mutations, the repeat runs and the dev checks, and confirmed each auditor claim by a run before it became a finding.
