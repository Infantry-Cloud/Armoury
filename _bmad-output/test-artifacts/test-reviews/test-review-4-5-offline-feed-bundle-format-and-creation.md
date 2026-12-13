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
**Raw Deduction Score**: 93/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 93, 79) = 79.
**Review Date**: 2026-12-13 (second run; the first run gave 79/100, C, Request Changes)
**Review Scope**: directory (the story's 17 test and test-support files at `ourokrwq`, `e96243eea069`); the second run checked the fix change `ourokrwq` (`test(story-4.5): address the TEA test review findings`) against each finding of the first run, and looked for new gaps
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `snyuwnrm`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Build fixed every finding of the first run, and each fix can fail for its rule. The second run found one product defect in `bundle verify` that no test sees, and one rule of the tamper check that can break while every test stays green.

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`)
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (2 High). The team rule gives the same verdict for another reason: two medium findings of the AC audit are open (TR15, TR16). The two HIGH registry rows are triaged low for the team verdict (see "Recommendations (Should Fix)").

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The story has 41 test functions: 27 black-box tests of the `armoury` binary with stub sources and the pinned cosign, 1 database test, and 13 unit tests. The `## AC-to-test` table names all 41, and the Story 4.4 parser test of DW-152. Each name exists in the named file, and a runner reaches each file.

The fix change `ourokrwq` holds test code and one product change without a change in behaviour (`create::publish` owns the `.partial` guard, the write and the rename). No assertion of the first run was weakened or removed without an equal replacement.

This session did not rely on the records of Build. It made 59 product mutations in a copy of the repository. 40 fail a test of the story, and 19 keep every test green. All 21 mutations that the first run listed against TR1 to TR11 now fail a test (21 of 21).

The dev deployment showed one product defect. `armoury bundle verify` prints the entry name of a tar header in its reason line without a check. A changed bundle can put a new line and terminal control sequences on the operator's terminal, for example the line `out/fleet.tar verifies`. The exit code stays 1.

### Key Strengths

- Each fix of the first run is a real assertion. The 21 mutations of TR1 to TR11 each fail the test that the fix added or changed.
- The image pin test requires the six lines of the cosign stage by equality and in order. The stage without `set -eu`, with a failed check that does not stop the build, or with cosign run before its check fails the test (P2, N1, P3).
- The `.partial` guard has a unit test through `create::publish`, the function that `create` calls. A guard that is set before the write fails the test (P1).
- The signature-form test runs `create` through a cosign wrapper that writes the spaced form. It passes with the darwin form and the Linux form of cosign, and fails without the `compacted` call (S11).
- The SIGHUP test has no fixed wait before its assertion. It asserts that the process runs after the signal, then that it exits with 0 and leaves only the bundle.
- The strict signature check holds piece by piece. Without the hint check, the compact-form check, the media type check or the canonical base64 check, a test fails (N6 to N9).

### Key Weaknesses

- [H2] `control-plane/tests/blackbox/bundle/sources.rs:91`: the stubs and the binary each read the UTC date from the live clock. The new guard makes a false failure unlikely, but the date is not pinned.
- [H1] `control-plane/tests/bundle_operator.rs:134`: a 3 s delay of the stub keeps `create` running until the SIGHUP arrives.
- [M3] `control-plane/tests/bundle_scope.rs:70`: one test asserts five behaviours of two commands.
- [M2] `control-plane/tests/bundle_scope.rs:177`: the test builds by hand what `Operator::ready` and `Operator::create` give.
- [L7] `control-plane/tests/bundle_signing.rs:221`: `.expect` in a test that returns `()`; its two siblings return `TestResult`.

### Advisory Observations

- `control-plane/tests/bundle_create_refusals.rs:171`: the wrong-password case counts the requests of stubs that ten failed runs used before it. A failed run exits while other downloads are in flight, so a late request can land in the second count. The risk is a rare false failure under load. A new `Operator` for that case removes it.
- `control-plane/tests/bundle_create_refusals.rs:112-116`: the fault "the baseline has fewer records than the minimum" is never turned off (also in the first run). No later case reads a baseline of today.
- `control-plane/tests/bundle_verify.rs:106` and `:140`: the expected text `manifest.json` is also in the name of the signature entry. Use `manifest.json: `, as line 191 does (also in the first run).
- `control-plane/src/feeds/bundle/tests/manifest.rs:143` and `tests/scope.rs:70`: the refusal tables assert `is_err()` only. The mutation runs show that each case of TR8 and TR9 is refused by its own rule today. A part of the reason in each case keeps that true.
- `control-plane/tests/bundle_operator.rs:120-128`: the three assertions of `a_signal_during_a_download_leaves_nothing` are in the helper `stopped_clean`, which only this test calls.
- `control-plane/tests/blackbox/bundle/sources.rs:173`: a test that starts in the last 5 minutes of a UTC day waits up to 301 s. `.config/nextest.toml` has no timeout, so the test is slow and does not fail.
- The dev Pod's `/tmp` still holds `scope.json` and `scope.err` of the Build session (2026-12-12 19:50 UTC; a scope manifest, no secret). This session did not create them and did not remove them.

### Summary

No test is disabled, focused, tautological or without an assertion, and no stub is asserted against itself. The registry found 0 CRITICAL, 2 HIGH, 2 MEDIUM and 3 LOW rows. The AC audit found 2 medium and 6 low findings. The team verdict is `changes-requested`.

## First run findings: status

Each line gives the fix and the mutation run of this session that now fails a test. The run IDs are in "Mutation runs".

| Finding | Fixed | Where | Runs that now fail a test |
| --- | --- | --- | --- |
| TR1 image pin (medium) | yes | `bundle_signing.rs:264-286` | A9, A9b, P2, P3, N1 |
| TR2 last zero block (medium) | yes | `bundle_verify_tar.rs:160-167` | A7 |
| TR3 `retrieved_at` (medium) | yes | `blackbox/bundle/archive.rs:171-198` | A1 |
| TR4 `.partial` (medium) | yes | `bundle_create_refusals.rs:204-216`; `feeds/bundle/tests/mod.rs:61-92` | A2, A3, P1 |
| TR5 compact signature | yes | `bundle_signature_form.rs:16` | S11 |
| TR6 `<public key>` | yes | `bundle_operator.rs:94-115` | S5, N2 |
| TR7 fleet scope without a record | yes | `bundle_create_plans.rs:148-180` | G11, N3 |
| TR8 unknown fields | yes | `tests/scope.rs:41-43`; `tests/manifest.rs:60-65` | A4, A5, A6 |
| TR9 rule cases | yes | `tests/manifest.rs:66-83`; `tests/scope.rs:44-46`, `:75-100` | A8, M1, M2, X2, SC10, SC11, SC14 |
| TR10 printed size | yes | `bundle_signing.rs:60-65` | G14 |
| TR11 fixed 2 s wait | yes | `bundle_operator.rs:131-145` | K9 |
| TR12 UTC day | yes, as the first run asked | `blackbox/bundle/sources.rs:84`, `:162-176` | no product mutation applies |
| TR14 table | yes | the spec's `## AC-to-test` table | not applicable |
| TR13 structure (optional) | not done | see "Recommendations (Should Fix)" | not applicable |

TR12: the registry worker still fires H2 for the date (see Recommendation 1). The guard is the fix that the first run named. It leaves a false failure only for a test that runs longer than 5 minutes.

## AC audit findings of the second run

"Proven" means a mutation run of this session: with the product change, all 40 standalone and unit tests of the story stay green.

### Medium (open)

**TR15 (AC 5; matrix "Tampered: `verify` fails, exit non-zero, names the entry"). `verify` prints an entry name from a tar header without a check: a product defect.** `control-plane/src/feeds/bundle/verify.rs:108-111` reads the path of each header and puts it into every reason of that entry. `safe` (`verify.rs:242`) refuses only `/`, `.`, `..` and a backslash. `main.rs:74` prints the reason with `eprintln!`. Seen on the dev deployment: a tar file whose first entry has the name `x\nout/fleet.tar verifies\x1b[2K` gave exit 1, an empty stdout, and these bytes on stderr: `armoury bundle: manifest.json: it is missing: the first entry is x`, a new line, `out/fleet.tar verifies`, and the escape sequence `ESC [ 2 K`. A cursor-up sequence in the name can also remove the reason line from the screen. The operator who reads the terminal then sees the success text of `verify` for a changed bundle. No test gives `verify` an entry name with a control character. Smallest fix, test first: in `bundle_verify_tar.rs::an_added_removed_or_repeated_entry_fails`, add a first entry made with `entry_like(&entries[0], b"x\nfleet.tar verifies\x1b[2K", regular, ...)`; assert exit 1, an empty stdout, that stderr holds no control character other than the line ends, and that each stderr line is a JSON log line or starts with `armoury bundle: `. Then the product: in `read_entries`, refuse a path that holds a control character before any reason uses it, and name the entry by its index.

**TR16 (AC 5; matrix "one byte changed in any entry"; architecture item 2, "no byte of the file is free ... exactly two zero blocks end the file").** The tamper cases change entry data, the mode, time and name fields of a header (each with a new header checksum), the first padding byte and the last byte of the file. No case changes another header field, a later padding byte or the first zero block. Proven, each run alone:

- `verify.rs:149` compares only the name, mode, size, time and type fields of a header: every test green (R1b2). The owner fields, the checksum and bytes 157 to 511 of each header are then free. `[..156]` in place of the whole block also stays green (R1b).
- `verify.rs:92` `if block[0] == 0 {`: every test green (R1a). 511 bytes of the first zero block are then free.
- `verify.rs:175` checks only the first padding byte: every test green (R1c).

The product is right today: on the dev deployment, one changed byte in the owner field, the magic, the user name and the last byte of a header, in the last padding byte, and in bytes 0 and 1 of the first zero block each gave exit 1 with one reason line. This is the class of TR2. Smallest fix: four cases in the table of `a_changed_header_padding_or_end_fails`: a byte of the owner field (`kev.header_at + 108`), a byte after the type flag (`kev.header_at + 265`), the last padding byte of `padded`, and byte 1 of the first zero block (`bytes.len() - 2 * BLOCK + 1`). Assert the refusal, and for the first three the entry path. A stronger form at the unit level: make a small tar with `write_tar`, change each byte that is not entry data in turn, and assert that `read_entries` refuses each one.

### Low (open; fix them with the medium items where the change is small)

**TR17 (architecture item 3, "Each component has ... `published`").** Only the KEV value and the empty fleet zip are compared. Proven green: EPSS `published` is the Unix epoch (`sources/mod.rs:157`, Q1a); the Grype DB the same (`sources/mod.rs:111`, Q1b); full OSV is `created_at` (`sources/records.rs:277`, Q1c); a CVE List delta is the midnight of its base (`sources/records.rs:69`, Q1d). AC 2 does not name the field, so the finding is low. Fix: in `a_fleet_bundle_holds_every_feed_with_its_manifest`, assert `published` of the Grype DB (`DB_BUILT`), EPSS (the EPSS date), the CVE List (today's midnight) and OSV (`SCOPE_NEWEST`); in `without_a_scope_the_bundle_is_complete`, the baseline and the OSV mirror.

**TR18 (architecture item 2, "the ustar header that `bundle create` writes (mode 0644 ...)").** `create` and `verify` share `create::header`, so both change together. Proven green: mode `0o640` (`create.rs:227`, Q2a) and a GNU header (`create.rs:224`, Q2b). Format version 1 can then change with no failing test, and a later build refuses the bundles of this one. Fix: one unit test that compares `create::header("manifest.json", 3, <a fixed time>)` with 512 golden bytes; or assert ustar, mode 0644 and owner 0 for each entry in `assert_layout`.

**TR19 (Never: "no password, key material or scope content in argv or logs").** Two parts. (a) `bundle_create_refusals.rs:198` looks for `operator.keys.password` in the output of each failed run. In the wrong-password row the process has another password, so the assertion cannot fail for that row, the only row where cosign fails. Proven green: a failed cosign run that prints its password (`signing/mod.rs:132`, R2). On the dev deployment a wrong password gave exit 1 and the password was not in the output. Fix: also assert that the output does not hold the `COSIGN_PASSWORD` value of `failure.env`. (b) No test reads the stderr of a successful `create` for scope content. Proven green: a log line with the scope's IDs (`sources/records.rs:178`, Q4). Fix: in `a_fleet_bundle_holds_every_feed_with_its_manifest`, assert that `fleet.run.stderr` holds none of the scope's IDs and package names.

**TR20 (manifest and scope rules without a failing case; the class of TR9).** Proven green: `source` is not checked as text (`manifest.rs:125`, Q5a); a component with no file (`manifest.rs:136`, Q5b); a full-mode scope with IDs only (`scope.rs:185`, Q5c); a date in another form such as `20261212` (`manifest.rs:225`, Q5d). Fix: one unit case for each in the two `refused` tables.

**TR21 (registry H1, triaged low).** `bundle_operator.rs:134` gives the stub a 3 s delay (`BRIEF`), and only that delay keeps `create` running until the SIGHUP. The test cannot pass falsely: line 137 asserts that the process runs after the signal. It fails falsely when the test thread stalls for more than 3 s between the first request and the signal. 60 of 60 repeat runs passed. Fix: a hold on the enrichment stub that the test releases after the signal (`hold()` and `release()` beside `delay`, `blackbox/enrichment_stub.rs:153`).

**TR22 (three rules that only an added or changed line outside the tests' reach breaks).** Proven green: 64 OSV requests at a time in place of 8 (`enrichment/osv/fleet.rs:15`, Q3; Boundaries "8 at a time"); a second download after the checksum check in the cosign stage (`Dockerfile:93`, R4); another program name than `cosign` on `PATH` (`main.rs:94`, R5; every test sets `ARMOURY_TEST_COSIGN`). Fix or accept: compare the whole `RUN` block of the cosign stage by equality; one `verify` run with `PATH` set to the folder of cosign and no `ARMOURY_TEST_COSIGN`. DW-158 (a bundle command in the built image) also settles R5.

**Registry structure rows (optional, as TR13 of the first run):** M3 and M2 in `bundle_scope.rs`, L7 in `bundle_signing.rs:221`, L6 in `bundle_create.rs:61` and `signing/tests.rs:58`.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | no `#[ignore]`; each file is declared to a runner |
| Explicit assertions (C3, C4, C6, H10) | PASS | 0 | the assertions inside the `publish` closure reach the test through the join error |
| Stub asserted against itself (C5) | PASS | 0 | each stub or wrapper is read after a run of the real binary |
| Hard waits (H1) | FAIL | 1 | `bundle_operator.rs:134`; the 20 ms sleeps are polls with a deadline |
| Wall-clock fixture (H2) | FAIL | 1 | `blackbox/bundle/sources.rs:91`, behind the new guard |
| Conditional assertions (H3) | PASS | 0 | `bundle_create_refusals.rs:176` and `bundle_verify.rs:101` read a column of the case table |
| Shared state (H4) | PASS | 0 | each test has its own workspace, key pair, stubs on port 0 and a cleared child environment |
| File size (H5) | PASS | 0 | largest file 296 lines (`blackbox/bundle/mod.rs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates |
| Repeated payload (M2) | WARN | 1 | `bundle_scope.rs:177` |
| Test checks unrelated things (M3) | WARN | 1 | `bundle_scope.rs:70` |
| No grouping (M4) | PASS | 0 | each file is a Rust module, so a failure prints with its module path |
| Unawaited async (M6) | PASS | 0 | two async tests; each future is awaited |
| Unexplained values (L6) | WARN | 2 | `bundle_create.rs:61`, `signing/tests.rs:58` |
| Assertion style (L7) | WARN | 1 | Convention: assertionStyle (8 of 8 sampled); `bundle_signing.rs:221` |
| BDD naming (L5) | PASS | 0 | Convention: bddNaming (8 of 8 sampled); all 41 names state behaviour |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repository uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the packages are not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 85 Rust test files outside the review set in `control-plane/tests/`, the closest 40 scanned, 8 read (`agent_connection_states.rs`, `agent_long_poll_refusals.rs`, `agent_reconnects.rs`, `agent_transports.rs`, `enrichment_catch_up.rs`, `enrichment_record_issues.rs`, `evidence_coverage.rs`, `evidence_owner_guards.rs`).

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -2 × 5 = -10
Medium Violations:       -2 × 2 = -4
Low Violations:          -3 × 1 = -3

Bonus Points:
  Excellent BDD:         +5
  Comprehensive Fixtures: +0
  Data Factories:        +0
  Network-First:         +0
  Perfect Isolation:     +5
  All Test IDs:          +0
                         --------
Total Bonus:             +10

Raw Deduction Score:     93/100
Score Cap:               79
Effective Score:         79/100
Grade:                   C
```

Dimension scores of the workers (information only): determinism 80, isolation 100, maintainability 84, performance 100.

## Critical Issues (Must Fix)

No registry CRITICAL row fired. For the team verdict, Build fixes TR15 (a test, then the product) and TR16 (test cases).

## Recommendations (Should Fix)

The registry rows of this run, each at its registry severity. For the team verdict the two HIGH rows are triaged low, as in the first run: neither lets a broken rule pass. That triage is an unattended decision, and Daniel can reverse it. It changes no count and no score.

### 1. [H2] The UTC date from the live clock on both sides

`control-plane/tests/blackbox/bundle/sources.rs:91`: `today: Offset::UTC.to_datetime(Timestamp::now()).date()`; the binary reads its own date (`control-plane/src/feeds/bundle/create.rs:62`, `:98`). `clear_of_day_change` (`sources.rs:162-176`) waits past a UTC midnight closer than 5 minutes. A false failure is left only for a test that runs longer than 5 minutes; the slowest test of the story runs about 8 s. A fixed date needs a test-only date setting in the product (as the `ARMOURY_TEST_*` settings), which is a product decision: DW-163 has it. Reference: `timing-debugging.md` Example 4. Team triage: low.

### 2. [H1] A stub delay orders the SIGHUP before the end of the run

`control-plane/tests/bundle_operator.rs:134`: `downloading(&operator, true, BRIEF)` with `BRIEF` = 3 s (line 21). Fix: a hold on the enrichment stub that the test releases after the signal. Reference: `test-quality.md` (no hard waits). Team triage: low (TR21).

### 3. [M3] One test that asserts five behaviours

`control-plane/tests/bundle_scope.rs:70`: the `bundle scope` document for three instance states, the stderr log, the `--out` file, then the OSV requests and the manifest of a `bundle create` run. Fix: move lines 174-205 into a second `#[sqlx::test]`. Reference: `test-quality.md` (one concern, counted by subject).

### 4. [M2] Setup by hand where a helper exists

`control-plane/tests/bundle_scope.rs:177` (with lines 77-78 and 175-186): the workspace, the sources, the key pair, the output folder and the `create` arguments are the values of `Operator::ready` and `Operator::create` (`blackbox/bundle/mod.rs:206`, `:223`). Fix: use them.

### 5. [L7] One test in another assertion style

`control-plane/tests/bundle_signing.rs:221`: `.expect(...)` in a test that returns `()`. Convention: assertionStyle (8 of 8 sampled). Fix: return `TestResult` and use `.ok_or(...)?`.

### 6. [L6] Two bare values

`control-plane/tests/bundle_create.rs:61` (the KEV release time, a copy of `blackbox/bundle/sources.rs:95`) and `control-plane/src/signing/tests.rs:58` (`91`, the DER length of a P-256 public key). Fix: a named constant or a one-line comment for each.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut45b`, with a clone of the build folder; removed after the runs), so the dev deployment never saw a mutated file. Each run changed one product file, ran the 40 tests of the story that need no database (27 black-box, 13 unit) and restored the file from the workstation tree. A last `diff -rq` of `control-plane/src`, `control-plane/tests` and the Dockerfile showed no difference.

Baseline of the copy: 40 of 40 (17 s of test time).

Paths are under `control-plane/src/`. "fb" is `feeds/bundle`.

| ID | Mutation | Result |
| --- | --- | --- |
| A1 | `fb/sources/mod.rs:79` `retrieved_at` is the published time | fails 9 tests through `assert_layout` |
| A2 | `fb/create.rs:193` the `.partial` guard is inverted | fails `a_failed_tar_write_leaves_neither_the_bundle_nor_its_partial_file` |
| A3 | `fb/create.rs:172` the tar goes to the final name | fails `a_failed_source_leaves_no_bundle` and the unit test of A2 |
| A4 | `fb/scope.rs:49` an unknown field in a `package` object | fails `a_scope_that_breaks_a_rule_is_refused` |
| A5 | `fb/manifest.rs:61` an unknown field in a file entry | fails `a_manifest_that_breaks_a_rule_is_refused` |
| A6 | `fb/manifest.rs:33` an unknown field in the manifest scope | fails `a_manifest_that_breaks_a_rule_is_refused` |
| A7 | `fb/verify.rs:199` any bytes in the last block | fails `a_changed_header_padding_or_end_fails` |
| A8 | `fb/manifest.rs:152` `osv` may list more than one file | fails `a_manifest_that_breaks_a_rule_is_refused` |
| A9 | `Dockerfile:91` the cosign binary is checked against its own sum | fails `the_image_and_the_gate_pin_the_same_cosign` |
| A9b | `Dockerfile:94` no `cosign version` | fails `the_image_and_the_gate_pin_the_same_cosign` |
| G11 | `fb/sources/records.rs:207` fleet OSV without a record gets the Unix epoch | fails `a_fleet_scope_without_a_record_carries_an_empty_zip` |
| G14 | `fb/create.rs:235` the report prints `0 bytes` | fails `the_manifest_is_signed_and_the_printed_command_verifies` |
| K9 | `fb/create.rs:262` a SIGHUP handler | fails `a_hangup_that_the_caller_ignores_does_not_stop_create` |
| M1 | `fb/manifest.rs:104` a path may be listed two times | fails `a_manifest_that_breaks_a_rule_is_refused` |
| M2 | `fb/manifest.rs:90` the scope checksum format is not read | fails `a_manifest_that_breaks_a_rule_is_refused` |
| S5 | `fb/create.rs:241` the printed command names the signing key | fails `relative_key_paths_sign_and_the_printed_command_verifies` |
| S11 | `signing/mod.rs:70` the signature file stays as cosign wrote it | fails `a_spaced_signature_from_cosign_is_written_compact` |
| SC10 | `fb/scope.rs:179` no cap on packages | fails `a_scope_lists_at_most_250000_packages_and_ids` |
| SC11 | `fb/create.rs:153` no size cap on the scope file | fails `a_scope_file_is_at_most_64_mib` |
| SC14 | `fb/scope.rs:176` `created_at` of a scope is not read as a time | fails `a_scope_that_breaks_a_rule_is_refused` |
| X2 | `fb/manifest.rs:88` `created_by` is not checked | fails `a_manifest_that_breaks_a_rule_is_refused` |
| P1 | `fb/create.rs:175` `kept` is set before the write | fails the unit test of A2 |
| P2 | `Dockerfile:84` the cosign stage without `set -eu` | fails `the_image_and_the_gate_pin_the_same_cosign` |
| P3 | `Dockerfile:91-94` cosign runs before its checksum check | fails `the_image_and_the_gate_pin_the_same_cosign` |
| N1 | `Dockerfile:92` `sha256sum -c ... \|\| true` | fails `the_image_and_the_gate_pin_the_same_cosign` |
| N2 | `fb/create.rs:240` any extension of the key becomes `.pub` | fails `relative_key_paths_sign_and_the_printed_command_verifies` |
| N3 | `fb/sources/records.rs:208` fleet OSV without a record: `published` is the epoch | fails `a_fleet_scope_without_a_record_carries_an_empty_zip` |
| N5 | `fb/verify.rs:147` each header may carry its own time | fails `a_changed_header_padding_or_end_fails` |
| N6 | `signing/mod.rs:189` no hint check | fails `any_changed_byte_fails_verification` and `a_byte_that_cosign_does_not_check_is_refused` |
| N7 | `signing/mod.rs:185` no compact-form check in `verify` | fails `a_byte_that_cosign_does_not_check_is_refused` and `a_spaced_signature_is_written_back_compact` |
| N8 | `signing/mod.rs:210` no media type check | fails 3 tests |
| N9 | `signing/mod.rs:224` no canonical base64 check | fails `a_byte_that_cosign_does_not_check_is_refused` |
| N10 | `fb/manifest.rs:183` a delta need not be from the scope's base | fails `a_manifest_that_breaks_a_rule_is_refused` |
| N11 | `fb/manifest.rs:185` a bundle without a scope need not be complete | fails `a_manifest_that_breaks_a_rule_is_refused` |
| N12 | `fb/manifest.rs:142` a delta version before its base | fails `a_manifest_that_breaks_a_rule_is_refused` |
| N13 | `fb/manifest.rs:164` a file outside its component folder | fails `a_manifest_that_breaks_a_rule_is_refused` |
| N14 | `fb/manifest.rs:167` a file checksum format is not read | fails `a_manifest_that_breaks_a_rule_is_refused` |
| N15 | `fb/sources/records.rs:180` an unsafe listed OSV ID is fetched | fails `a_failed_source_leaves_no_bundle` |
| N16 | `fb/sources/records.rs:260` `all.zip` may list a record two times | fails `a_failed_source_leaves_no_bundle` |
| N19 | `fb/sources/mod.rs:78` `published` is the retrieval time | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` (the KEV value) |
| Q1a | `fb/sources/mod.rs:157` EPSS `published` is the Unix epoch | **40 of 40 pass** (TR17) |
| Q1b | `fb/sources/mod.rs:111` Grype DB `published` is the Unix epoch | **40 of 40 pass** (TR17) |
| Q1c | `fb/sources/records.rs:277` full OSV `published` is `created_at` | **40 of 40 pass** (TR17) |
| Q1d | `fb/sources/records.rs:69` CVE List delta `published` is the midnight of the base | **40 of 40 pass** (TR17) |
| Q2a | `fb/create.rs:227` the header mode is 0640 | **40 of 40 pass** (TR18) |
| Q2b | `fb/create.rs:224` a GNU header | **40 of 40 pass** (TR18) |
| Q3 | `enrichment/osv/fleet.rs:15` 64 OSV requests at a time | **40 of 40 pass** (TR22) |
| Q4 | `fb/sources/records.rs:178` a log line with the scope's IDs | **40 of 40 pass** (TR19) |
| Q5a | `fb/manifest.rs:125` `source` is not checked as text | **40 of 40 pass** (TR20) |
| Q5b | `fb/manifest.rs:136` a component with no file | **40 of 40 pass** (TR20) |
| Q5c | `fb/scope.rs:185` a full-mode scope with IDs only | **40 of 40 pass** (TR20) |
| Q5d | `fb/manifest.rs:225` a date in another form | **40 of 40 pass** (TR20) |
| R1a | `fb/verify.rs:92` the first zero block is `block[0] == 0` | **40 of 40 pass** (TR16) |
| R1b | `fb/verify.rs:149` only bytes 0 to 155 of a header are compared | **40 of 40 pass** (TR16) |
| R1b2 | `fb/verify.rs:149` only the name, mode, size, time and type fields are compared | **40 of 40 pass** (TR16) |
| R1c | `fb/verify.rs:175` only the first padding byte is checked | **40 of 40 pass** (TR16) |
| R2 | `signing/mod.rs:132` a failed cosign run prints its password | **40 of 40 pass** (TR19) |
| R4 | `Dockerfile:93` a second download after the checksum check | **40 of 40 pass** (TR22) |
| R5 | `main.rs:94` the program name `cosign3` | **40 of 40 pass** (TR22) |

Totals: 59 mutations; 40 fail a test; 19 keep every test green. The 19 are the mutations that the two AC auditors named; each was confirmed by its run before it became a finding.

Repeat runs: the 40 tests passed 200 of 200 with `--stress-count 5`. The three `bundle_operator` tests and `bundle_signature_form` passed 60 of 60 with `--stress-count 15`.

## Best Practices Found

### 1. The guard, the write and the rename in one function that the test calls

`control-plane/src/feeds/bundle/tests/mod.rs:61-92` calls `create::publish`, the function that `build` calls, with a write that fails after it began. The test then holds the real guard and not a copy of it. Its control shows that a write that completes becomes the bundle.

### 2. A wrapper that works with each form of the tool

`control-plane/tests/bundle_signature_form.rs:33`: `sed 's/, */, /g'` gives the spaced form from the compact form and from the spaced form. The test then passes with the darwin and the Linux build of cosign, and it keeps the spaced file to show that the wrapper ran.

### 3. Whole lines in order for a build recipe

`control-plane/tests/bundle_signing.rs:271-286` requires each line of the cosign stage by equality and in order. A `contains` check passed on the same text in another stage in the first run.

## Test File Analysis

### Reviewed Files

`control-plane/tests/`: `bundle_create.rs` (244 lines, 4 tests), `bundle_create_plans.rs` (180, 6), `bundle_create_preconditions.rs` (166, 3), `bundle_create_refusals.rs` (232, 1), `bundle_operator.rs` (234, 3), `bundle_scope.rs` (207, 1), `bundle_signature_form.rs` (67, 1), `bundle_signing.rs` (292, 3), `bundle_verify.rs` (195, 3), `bundle_verify_tar.rs` (246, 3); helpers `blackbox/bundle/mod.rs` (296), `sources.rs` (176), `archive.rs` (263). `control-plane/src/`: `feeds/bundle/tests/mod.rs` (92, 2 tests), `tests/manifest.rs` (165, 2), `tests/scope.rs` (119, 4), `signing/tests.rs` (85, 5).

Read as context, not scored: the product files of the story, `control-plane/Dockerfile`, and `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept`.

### Assertions Analysis

Std `assert!` and `assert_eq!` with a message, `TestResult` and `?` in the black-box files; `.unwrap()` in the four unit files, each uniform. No assertion is conditional or unreachable. Loops run over fixed tables, and a count guards each loop that could be empty.

### Test levels

The black-box level is right for the commands, the tar bytes and cosign. The unit level holds the manifest and scope rules, the `.partial` guard and the strict signature check. TR16 (the stronger form), TR18 and TR20 belong at the unit level.

## Context and Integration

### What the Context Said

The spec's five ACs, the Always and Never lists, the I/O matrix, the `## AC-to-test` table and the first run's findings TR1 to TR14; architecture "Offline feed bundles", items 1 to 8. Each table row is true: all 41 tests of the story and the DW-152 parser test are named, each exists as a `fn` in the named file, and `tests/standalone.rs:5-13`, `tests/database.rs:23`, `feeds/bundle/mod.rs:127` and `signing/mod.rs:251` declare their files. Row 1 is a manual check of the architecture document.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`

### Excluded From Review Set

None. `control-plane/tests/standalone.rs` and `database.rs` hold no test.

### Test runs of this session

All on the tree of `ourokrwq` (`e96243eea069`), in the copy; the review change `snyuwnrm` holds documents only.

- The 40 standalone and unit tests of the story: 40 of 40 (`cargo nextest run -p armoury --locked --no-fail-fast -E 'test(/^bundle_/) | test(/feeds::bundle::tests|signing::tests/)'`), then 200 of 200 with `--stress-count 5` (0 failed).
- `bundle_operator` and `bundle_signature_form`: 60 of 60 with `--stress-count 15` (0 failed).
- The 59 mutation runs above.
- Not run here: `bundle_scope` (the database test; its file did not change, and Build's `check:test-db` run of record on this tree is 226 of 226), the full `mise run check` (Build's run of record on this tree: all steps passed, `test-rust` 395 of 395), `mise run check:codeql` and `mise run e2e` (close stage).

### Dev environment

`localhost:8080/readyz` answered 200. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `feeds/bundle/create.rs`, `verify.rs`, `manifest.rs`, `scope.rs`, `sources/records.rs` and `signing/mod.rs`; `armoury` started at 02:42:03 UTC, after the last product edit (02:41:06 UTC).

In the Pod (x86_64, `ARMOURY_OSV_MODE=fleet`, not air-gapped):

- `armoury bundle scope --out`: exit 0, nothing on stderr; the seven fields; `fleet`, base `2026-12-13`, 2,110 packages, 812 IDs; no `?` and no `#`.
- The Pod's image has no cosign, so `cosign-linux-amd64` 3.1.6 went into the Pod's `/tmp` and matched the pinned SHA-256. With a folder at `out/fleet.tar.partial`, `create --scope` against the real sources gave exit 1 after 43 s with `armoury bundle: out/fleet.tar: writing the bundle failed: Is a directory (os error 21)`, and `out/` held only that folder (TR4). Without the folder: exit 0 in 43 s, `Created out/fleet.tar (227452928 bytes)`, the size of the file (TR10); one WARN line on stderr for the test-only cosign path. The printed `armoury bundle verify --key keys/operator.pub out/fleet.tar` printed `out/fleet.tar verifies`, exit 0.
- One changed byte, each with its exit code: the last byte of the file (exit 1, `exactly two zero blocks must end it`; TR2); bytes 0 and 1 of the first zero block; the owner field, the magic, the user name and the last byte of the KEV header; the last padding byte of the OSV zip; a data byte of the Grype DB; a manifest byte; a signature byte. Each gave exit 1 and one reason line. Another public key gave exit 1. The unchanged bundle then verified again.
- A tar file with the entry name `x\nout/fleet.tar verifies\x1b[2K`: exit 1, an empty stdout, and the name on stderr with its new line and its escape sequence (TR15).
- A wrong `COSIGN_PASSWORD`: exit 1, one `sign: ` reason line, the password not in the output, and no new file in `out/`.
- The probe files of this session were removed.
- After these checks (09:22 to 09:28 UTC, `/readyz` 200 before and after), `okteto up` ended by itself at 09:38:40 UTC with `k8s unauthorized error` on its Deployment watch. At the end of this session `/readyz` does not answer. Build starts `mise run dev` again before it writes code.

## Knowledge Base References

`criteria-registry.md`, `test-quality.md`, `test-levels-framework.md`, `timing-debugging.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Build fixes TR15: the test first, then the check in `read_entries`.
2. Build adds the cases of TR16.
3. Build fixes TR17 to TR21 where the change is small. A product change is allowed only where a new test shows a defect; then fix the code, never the expectation.
4. Run `mise run check` (and `mise run check:test-db` if a helper of `bundle_scope` changes), then run the test review again.

### Optional

1. TR22 and the registry structure rows.
2. The advisory observations.

## Decision

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`: two medium findings are open).

The fixes of the first run are complete, and each one holds its rule against a mutation. Two items are open at medium. TR15 is a product defect in the command that tells the operator whether a bundle is unchanged: the entry name of a changed bundle reaches the terminal as it is. TR16 is the rest of the "no byte is free" rule: three header regions, the later padding bytes and the first zero block have no case, and a comparison of header fields in place of the whole block keeps every test green.

Model note: the four registry workers and the two AC auditors ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session read the product and test files, ran the mutations, the repeat runs and the dev checks, and confirmed each auditor claim by a run before it became a finding. TR15 comes from this session's own check on the dev deployment.
