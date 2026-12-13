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
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/data-factories.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-levels-framework.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/selective-testing.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/test-healing-patterns.md'
  - '.agents/skills/bmad-testarch-test-review/resources/knowledge/timing-debugging.md'
---

# Test Quality Review: Story 4.5 (Offline feed bundle format and creation)

**Quality Score**: 79/100 (C - Acceptable; registry rows only, see "Recommendations (Should Fix)")
**Raw Deduction Score**: 91/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 91, 79) = 79.
**Review Date**: 2026-12-13 (third run; the first and second runs each gave 79/100, C, Request Changes)
**Review Scope**: directory (the story's 19 test and test-support files at `twyuqryt`, `9b6bcf9af812`); the third run checked the fix change `twyuqryt` (`test(story-4.5): address the second TEA test review`) against each finding of the second run, and looked for new gaps
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `zwwvqvvq`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Build fixed TR15 to TR21 of the second run, and each fix can fail for its rule. The product is right in every check on the dev deployment. Two findings are open at medium: no test makes the CVE List or OSV source fail, and the spec records two test changes that are not in the code.

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`)
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (2 High). The team rule gives the same verdict for another reason: two medium findings of the AC audit are open (TR23, TR24). The two HIGH registry rows are triaged low for the team verdict (see "Recommendations (Should Fix)").

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The story has 44 test functions: 28 black-box tests of the `armoury` binary with stub sources and the pinned cosign, 1 database test, and 15 unit tests. The `## AC-to-test` table names all 44, and the Story 4.4 parser test of DW-152. Each name exists in the named file, and a runner reaches each file.

The fix change `twyuqryt` holds test code, one test-support fix (`log_path`) and one product change: `verify` refuses an entry whose path is empty or holds a byte outside visible ASCII (TR15). No assertion of the second run was weakened or removed.

This session did not rely on the records of Build. It made 50 product mutations in a copy of the repository. 27 fail a test of the story, and 23 keep every test green. Of the 21 mutations that this session aimed at the fixes of TR15 to TR21, 18 fail a test, with the one that Build did not run (a failed cosign run that prints its password). The three that stay green are edges of the TR15 rule (TR26).

No product defect was found. One product observation is low: `create` prints text of a remote record in its reason line as it is (DW-162 has a progress line).

### Key Strengths

- Each fix of the second run is a real assertion. A `printable` that takes any UTF-8 text, a zero-block check of the first byte, a header comparison of 156 or 500 bytes, and a padding check of the first byte each fail a test (F15a, F16a to F16d).
- The unit test of `feeds/bundle/tests/tar.rs` changes each of the 3,393 bytes that are not entry data, one at a time, and calls the product's `read_entries`. Its index arithmetic has its own assertion.
- The golden ustar header is built from literals and the test's own checksum sum. No product code and no `tar` call builds the expected bytes.
- The SIGHUP test has no stub delay now. The stub holds its answers until the test releases them, and the test asserts exit 0 and the bundle.
- The password check of the refusals reads the `COSIGN_PASSWORD` that each run gave to cosign. A failed cosign run that prints its password fails the wrong-password row (F19a).
- The repeat runs are stable: 215 of 215 for the 43 tests without a database, and 120 of 120 for the operator, tar, names and signature-form tests.

### Key Weaknesses

- [H1] `control-plane/tests/bundle_operator.rs:137`: a bare 200 ms sleep after SIGHUP, before the check that the process still runs.
- [H2] `control-plane/tests/blackbox/bundle/sources.rs:91`: the stubs and the binary each read the UTC date from the live clock (behind the guard of TR12).
- [M3] `control-plane/tests/bundle_scope.rs:70`: one test asserts the scope document, the `--out` file and a `bundle create` run.
- [M3] `control-plane/tests/bundle_create_refusals.rs:38`: the table of failed sources is followed by three other subjects.
- [L7] `control-plane/tests/bundle_signing.rs:221`: `.expect` in a test that returns `()`; its two siblings return `TestResult`.

### Advisory Observations

- `control-plane/tests/bundle_create_refusals.rs:114`: the fault "the baseline has fewer records than the minimum" is never turned off, although line 25 says "on and off again" (also in the first and second runs). No later case reads a baseline of today.
- `control-plane/tests/blackbox/bundle/mod.rs:29`: `Workspace::create` names its folder from the label and the clock only, with `create_dir_all`. The 28 labels are unique today. DW-80 has this site.
- `control-plane/tests/blackbox/bundle/mod.rs:157-191`: `finish` holds a bare `Child`; an early error return leaves the process and its two log files. This is an error path only.
- `control-plane/tests/bundle_verify.rs:91-108`: the changed bytes differ from run to run, because cosign makes a new key and signature each time. Put the original byte value in the failure message.
- `control-plane/src/feeds/bundle/tests/scope.rs:91-107`: the 64 MiB cap test writes and reads about 128 MiB (2.8 s). `File::set_len` gives the over-limit file without a write.
- `control-plane/src/feeds/bundle/tests/manifest.rs` and `tests/scope.rs`: the refusal tables assert `is_err()` only (also in the second run).
- The workstation's temp folder holds 10,755 `armoury-*` files and folders of earlier sessions (among them 1,221 `armoury-blackbox-serve-*` logs, 899 `armoury-blackbox-bundle-*` logs and 780 `armoury-bundle-<label>-*` workspaces; the newest from 11:29 UTC, before the runs of this session). The runs of this session left none (no `armoury-*` entry is newer than 11:36 UTC, the start of its first run). By reading, not reproduced: a test process that is killed does not run `Drop`, so its workspace and its log files stay. This session did not remove the files of other sessions.
- `control-plane/src/main.rs:116`: no test reads the line `<bundle> verifies` of a successful `verify`; every test asserts exit 0 only (G9). The spec does not require the line.

### Summary

No test is disabled, focused, tautological or without an assertion, and no stub is asserted against itself. The registry found 0 CRITICAL, 2 HIGH, 2 MEDIUM and 5 LOW rows. The AC audit found 2 medium and 7 low findings. The team verdict is `changes-requested`.

## Second run findings: status

Each line gives the fix and the mutation run of this session that now fails a test. The run IDs are in "Mutation runs".

| Finding | Fixed | Where | Runs that now fail a test |
| --- | --- | --- | --- |
| TR15 hostile entry name (medium, product defect) | yes | `src/feeds/bundle/verify.rs:108-113`, `:189-193`; `tests/bundle_verify_names.rs:13` | F15a, F15d |
| TR16 header, padding and zero-block bytes (medium) | yes | `tests/bundle_verify_tar.rs:113-175`; `src/feeds/bundle/tests/tar.rs:39` | F16a, F16b, F16c, F16d |
| TR17 `published` | yes | `tests/bundle_create.rs:76`, `:82-95`, `:105`, `:130`, `:234`, `:244` | F17a, F17c, F17d, F17e |
| TR18 golden header | yes | `src/feeds/bundle/tests/tar.rs:22` | F18a |
| TR19 password and scope content in the output | yes | `tests/bundle_create_refusals.rs:196-210`; `tests/bundle_create.rs:138-151` | F19a, F19b |
| TR20 rule cases | yes | `src/feeds/bundle/tests/manifest.rs:85-105`; `tests/scope.rs:67-73` | F20a, F20b, F20c, F20d |
| TR21 stub delay | yes | `tests/bundle_operator.rs:134-144`; `tests/blackbox/enrichment_stub.rs:159` | F21 |
| TR22 (optional) | not done | see TR31 | not applicable |

First run: TR1 to TR12 and TR14 were fixed and confirmed in the second run; TR13 (structure rows) is optional and was not done.

TR15 on the dev deployment: an entry name with control characters, a bidi override, a space, DEL or the byte 0xFF each gave exit 1, an empty stdout and the one line `armoury bundle: entry 0: its path is empty or holds a byte outside ASCII 0x21 to 0x7E`.

## AC audit findings of the third run

"Proven" means a mutation run of this session: with the product change, all 43 standalone and unit tests of the story stay green.

### Medium (open)

**TR23 (AC 2; matrix "Source fails: no bundle, exit non-zero with the source and reason"; Always "a 404 on yesterday's delta ends the list" and "Any source, validation or signing failure leaves no bundle").** No test makes the CVE List or the OSV source answer an HTTP error, and one row does not prove what its name says. `RecordsStub::fail` is never called from a bundle test; the only HTTP 500 row is KEV and EPSS. The row "an OSV record has a bad modified time" (`bundle_create_refusals.rs:123-131`) uses a scope with packages and IDs, and the fault changes every OSV answer, so the run is refused for the record of a scope ID when the listing error is lost. Proven, each run alone:

- `sources/records.rs:51` `Err(_) if day == yesterday => break,`: every test green (W1). An HTTP 500 or a timeout on yesterday's delta then ends the list, and `create` writes a bundle with exit 0.
- `sources/records.rs:108` `Err(_) if day == today => {}`: every test green (W1b). Any failure of today's baseline then falls back to yesterday's baseline.
- `sources/records.rs:175-177` `fleet::listed(...).await.unwrap_or_default()`: every test green (W2). A failed OSV querybatch then gives a fleet bundle without the records of the packages, with exit 0.

The product is right today (by reading: each error goes through `map_err(fail)?`). Smallest fix, three rows in the table of `a_failed_source_leaves_no_bundle`:

1. A fleet scope with base `day(1)`, `packages: []` and `vulnerability_ids: []` (the only request to the records stub is yesterday's delta), the fault `sources.records.fail(on)`, names `["cve_list"]`, detail `500`.
2. A fleet scope with base `today`, the fixture's packages and `vulnerability_ids: []` (the only request is the querybatch), the fault `sources.records.fail(on)`, names `["osv"]`, detail `500`.
3. The row "an OSV record has a bad modified time" as two rows: the scope of row 2 with a detail that only the listing gives, and the `ids_only` scope with the detail of the record.

W1b needs a fault for one path of the stub (HTTP 500 for today's baseline only); do it only if the stub change is small.

**TR24 (the record of the Build review of the second test review fixes; architecture item 2 "byte for byte").** The Review Triage Log says "patch" for two rows that are not in the code. Row 5: "mode `000644 \0` with its checksum made right in `tests/tar.rs` (tar reads 0o644); refused". Row 10: "the count from `files`". The Change Log says "the re-encoded mode case of `tests/tar.rs` targets it". `control-plane/src/feeds/bundle/tests/tar.rs` has 75 lines and two tests; no case writes a header again in another form, and line 74 is `assert_eq!(checked, tar.len() - 700 - 3 - BLOCK)`. None of the 13 recorded versions of the change `twyuqryt` (`jj evolog`) holds either patch. The other six patches of that review are in the code. Proven: a header reader that accepts any form of the mode field with a right checksum keeps every test green (P5, `verify.rs:152`). The product is right (it compares the raw bytes). Fix: add the case to `a_change_to_any_byte_that_is_not_entry_data_is_refused` (the mode field of one header as `000644 \0`, the checksum made right, `read_entries` refuses), take the count from `files`, and correct the two rows and the Change Log line.

### Low (open; fix them with the medium items where the change is small)

**TR25 (Always "runs `cosign verify-blob`, then checks the manifest rules"; architecture item 7).** No test holds the order. Proven: `Manifest::parse` before `verify_blob` keeps every test green (G8, `verify.rs:64`). `bundle_verify.rs:101-106` and `:140` accept any reason that holds `manifest.json`, and a rule failure starts in the same way. With that order, text of a manifest that nobody signed reaches the terminal: serde prints the name of an unknown field as it is (`manifest.rs:72`). Fix: in `any_changed_byte_fails_verification`, require `manifest.json: its signature does not verify` for the manifest and signature entries; in `bundle_verify_names.rs`, one case with a first entry whose data is `{"x\u001b[2K":1}` and the original signature, with the same stderr assertions.

**TR26 (architecture item 2 "a byte outside visible ASCII (0x21 to 0x7E)").** The two names of `bundle_verify_names.rs:19-22` hold a new line with the escape, or bytes above 0x7F. Proven green: a `printable` that also takes a space (F15b), one that also takes DEL (F15c), and one that takes every ASCII byte but the new line (F15e). With F15e an escape sequence or a carriage return alone reaches the terminal. Fix: four more names: `b"x\x1b[1A\x1b[2K"`, `b"x\rfleet.tar verifies"`, `b"fleet.tar verifies"` and `b"x\x7f"`.

**TR27 (architecture items 3, 4 and 8).** Proven green:

- "Each file holds the source's own bytes": a KEV entry with one more byte (W3, `sources/mod.rs:137`) and a delta entry with one more byte (W3b, `sources/records.rs:66`). Only the Grype DB, the baseline and one OSV record are compared with the source. Fix: compare the KEV and EPSS entries and the first delta with the bytes that the stubs serve.
- The file names of format version 1: `db.tar` (W6, `sources/mod.rs:96`) and `epss.csv.gz` (W6b, `:160`). Fix: assert the listed paths by equality in the fleet and complete bundle tests.
- `published` of a list or baseline that ends at yesterday: today's midnight (W8, `sources/records.rs:69`; W8b, `:136`). Fix: one assertion in `a_missing_delta_of_yesterday_ends_the_plan` and one in `without_todays_baseline_yesterdays_is_carried`.
- Reader rules without a case: `retrieved_at` as a time (W4, `manifest.rs:128`) and `version` as text (W5, `:126`). Fix: one unit case for each. W5 also shows that `create.rs:123` is the only check of the KEV version that `create` prints.

**TR28 (architecture item 5, scope rules).** Proven green: a purl entry with a `version` (W9, `scope.rs:126`), a purl with a control character (W10, `:129`), and a name, ecosystem or version with a control character (W10b, `:138`). Fix: three unit cases in `a_scope_that_breaks_a_rule_is_refused`. By reading, not run (the database test): no test runs a `bundle scope` that fails (W7, `scope.rs:104`); on the dev deployment `bundle scope --out missing/scope.json` gave exit 1, an empty stdout and one reason line.

**TR29 (signing and limits).** Proven green: `Material` without `deny_unknown_fields`, so `sign_blob` drops a `tlogEntries` field in place of a refusal (M3, `signing/mod.rs:150`); cosign's `HOME` and `TMPDIR` as the scratch folder and not the run folder (M4, `:114`); a manifest cap of 64 KiB (M6, `verify.rs:158`). Fix: `compacted` with the `tlogEntries` text is an error; the cosign wrapper of `bundle_signing.rs` writes `$HOME` and the test asserts an `armoury-signing-` folder; a signed manifest of exactly 1 MiB verifies.

**TR30 (registry H1, triaged low).** `bundle_operator.rs:137` sleeps 200 ms after the SIGHUP, then asserts that the process still runs. It cannot fail falsely (the stub holds the answers) and it cannot pass falsely (the exit code 0 and the bundle are asserted after). The check at line 140 alone proves nothing on a slow machine. Fix: remove the sleep and the check, or name the wait.

**TR31 (optional; no change needed).** Registry rows: H2 `blackbox/bundle/sources.rs:91` (DW-163), M3 `bundle_scope.rs:70` and `bundle_create_refusals.rs:38`, L7 `bundle_signing.rs:221`, L6 `feeds/bundle/tests/tar.rs:25`, `signing/tests.rs:58`, `bundle_create.rs:84` and `bundle_operator.rs:137`. TR22 of the second run is unchanged.

### Product observation (low; DW-162)

By reading, not run: `create` puts text of a remote archive into its reason line as it is. `sources/records.rs:262` prints the ID of an `all.zip` record (`"{} is listed twice"`), and the OSV parser prints a zip member name. An ID with a new line or an escape sequence then reaches the operator's terminal and breaks "a one-line reason". The sources are HTTPS publishers and the exit code stays 1. The sanitiser at the print site in `main.rs` that DW-162 names settles it.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | no `#[ignore]`; each file is declared to a runner |
| Explicit assertions (C3, C4, C6, H10) | PASS | 0 | the `is_err()` tables assert accept against refuse, each with a control |
| Stub asserted against itself (C5) | PASS | 0 | each stub or wrapper is read after a run of the real binary |
| Hard waits (H1) | FAIL | 1 | `bundle_operator.rs:137`; the 20 ms sleeps are polls with a deadline |
| Wall-clock fixture (H2) | FAIL | 1 | `blackbox/bundle/sources.rs:91`, behind the guard |
| Conditional assertions (H3) | PASS | 0 | `bundle_create_refusals.rs:176` and `bundle_verify.rs:101` read a column of the case table |
| Shared state (H4) | PASS | 0 | each test has its own workspace, key pair, stubs on port 0 and a cleared child environment |
| File size (H5) | PASS | 0 | largest file 296 lines (`blackbox/bundle/mod.rs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates |
| Repeated payload (M2) | PASS | 0 | no shape is built three times in one file |
| Test checks unrelated things (M3) | WARN | 2 | `bundle_scope.rs:70`, `bundle_create_refusals.rs:38` |
| No grouping (M4) | PASS | 0 | each file is a Rust module, so a failure prints with its module path |
| Unawaited async (M6) | PASS | 0 | two async tests; each future is awaited |
| Unexplained values (L6) | WARN | 4 | `tests/tar.rs:25`, `signing/tests.rs:58`, `bundle_create.rs:84`, `bundle_operator.rs:137` |
| Assertion style (L7) | WARN | 1 | Convention: assertionStyle (8 of 8 sampled); `bundle_signing.rs:221` |
| BDD naming (L5) | PASS | 0 | Convention: bddNaming (8 of 8 sampled); all 44 names state behaviour |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repository uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the packages are not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 85 Rust test files outside the review set in `control-plane/tests/`, the closest 40 scanned, 8 read (`agent_connection_states.rs`, `agent_long_poll_refusals.rs`, `agent_reconnects.rs`, `agent_transports.rs`, `enrichment_catch_up.rs`, `enrichment_record_issues.rs`, `evidence_coverage.rs`, `evidence_owner_guards.rs`). priorityMarkers 0 of 8, testIds 0 of 8, networkFirst 0 of 8, playwrightUtils 0 of 8, bddNaming 8 of 8, dataFactories 8 of 8, fixtures 8 of 8, assertionStyle 8 of 8.

## Quality Score Breakdown

```text
Starting Score:          100
Critical Violations:     -0 × 10 = -0
High Violations:         -2 × 5 = -10
Medium Violations:       -2 × 2 = -4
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

Raw Deduction Score:     91/100
Score Cap:               79
Effective Score:         79/100
Grade:                   C
```

Dimension scores of the workers (information only): determinism 80, isolation 100, maintainability 80, performance 100.

## Critical Issues (Must Fix)

No registry CRITICAL row fired. For the team verdict, Build fixes TR23 (test rows) and TR24 (a test case and the record).

## Recommendations (Should Fix)

The registry rows of this run, each at its registry severity. For the team verdict the two HIGH rows are triaged low, as in the first and second runs: neither lets a broken rule pass. That triage is an unattended decision, and Daniel can reverse it. It changes no count and no score.

### 1. [H1] A fixed wait before a check that the process still runs

`control-plane/tests/bundle_operator.rs:137`: `std::thread::sleep(Duration::from_millis(200));`, then `try_wait` and the assertion at line 140. The test's result does not depend on the wait: the stub holds KEV and EPSS until line 139, and lines 143-144 assert exit 0 and the bundle. Fix: remove the sleep and the check at line 140, or name the wait. Reference: `test-quality.md` (no hard waits). Team triage: low (TR30).

### 2. [H2] The UTC date from the live clock on both sides

`control-plane/tests/blackbox/bundle/sources.rs:91`: `today: Offset::UTC.to_datetime(Timestamp::now()).date()`; the binary reads its own date (`control-plane/src/feeds/bundle/create.rs:62`, `:98`). `clear_of_day_change` (`sources.rs:165-176`) waits past a UTC midnight closer than 5 minutes. A fixed date needs a test-only date setting in the product, which is a product decision: DW-163 has it. Reference: `timing-debugging.md` Example 4. Team triage: low.

### 3. [M3] One test that asserts three subjects of two commands

`control-plane/tests/bundle_scope.rs:70`: the `bundle scope` document for three instance states, the `--out` file, then the OSV requests and the manifest of a `bundle create` run. Fix: move the `create` leg into a second test. Reference: `test-quality.md` (one concern, counted by subject).

### 4. [M3] A failure table with three more subjects

`control-plane/tests/bundle_create_refusals.rs:38`: after the table of 11 failures, the test also holds the password check, the folder at `<out>.partial` and the second `create` to one `--out`. Fix: move the last two into their own tests.

### 5. [L7] One test in another assertion style

`control-plane/tests/bundle_signing.rs:221`: `.expect(...)` in a test that returns `()`. Convention: assertionStyle (8 of 8 sampled). Fix: return `TestResult` and use `.ok_or(...)?`.

### 6. [L6] Four bare values

`control-plane/src/feeds/bundle/tests/tar.rs:25` (the ustar field offsets and the octal time), `control-plane/src/signing/tests.rs:58` (`91`, the DER length of a P-256 public key), `control-plane/tests/bundle_create.rs:84` (the KEV release time, a copy of `blackbox/bundle/sources.rs:95`) and `control-plane/tests/bundle_operator.rs:137` (200 ms). Fix: a named constant or a one-line comment for each.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut45c`, with a clone of the build folder; removed after the runs), so the dev deployment never saw a mutated file. Each run changed one product file, ran the 43 tests of the story that need no database (28 black-box, 15 unit) and restored the file from the workstation tree. Each mutation changed its file (checked with `diff`) and compiled. A last `diff -rq` of `control-plane/src` and `control-plane/tests` showed no difference.

Baseline of the copy: 43 of 43 (17 s of test time).

Paths are under `control-plane/src/`. "fb" is `feeds/bundle`.

| ID | Mutation | Result |
| --- | --- | --- |
| F15a | `fb/verify.rs:191` `printable` takes any UTF-8 path | fails `a_hostile_entry_name_never_reaches_the_terminal`, `a_changed_header_padding_or_end_fails` |
| F15b | `fb/verify.rs:191` also a space | **43 of 43 pass** (TR26) |
| F15c | `fb/verify.rs:191` also DEL (0x7F) | **43 of 43 pass** (TR26) |
| F15d | `fb/verify.rs:191` every byte that is not an ASCII control character | fails `a_hostile_entry_name_never_reaches_the_terminal` |
| F15e | `fb/verify.rs:191` every ASCII byte but the new line | **43 of 43 pass** (TR26) |
| F16a | `fb/verify.rs:92` the first zero block is `block[0] == 0` | fails the unit test of `tests/tar.rs` and `a_changed_header_padding_or_end_fails` |
| F16b | `fb/verify.rs:152` only bytes 0 to 155 of a header are compared | fails the same two tests |
| F16c | `fb/verify.rs:178` only the first padding byte is checked | fails the same two tests |
| F16d | `fb/verify.rs:152` only bytes 0 to 499 of a header are compared | fails the unit test of `tests/tar.rs` |
| F17a | `fb/sources/mod.rs:157` EPSS `published` is the Unix epoch | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| F17c | `fb/sources/records.rs:277` full OSV `published` is `created_at` | fails `without_a_scope_the_bundle_is_complete` |
| F17d | `fb/sources/records.rs:69` a delta's `published` is the midnight of the base | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| F17e | `fb/sources/records.rs:136` a baseline's `published` is yesterday's midnight | fails `without_a_scope_the_bundle_is_complete` |
| F18a | `fb/create.rs:227` the header mode is 0640 | fails `a_bundle_header_is_the_one_ustar_header` |
| F19a | `signing/mod.rs:132` a failed cosign run prints its password | fails `a_failed_source_leaves_no_bundle` |
| F19b | `fb/sources/records.rs:180` a log line with the scope's IDs | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| F20a | `fb/manifest.rs:125` `source` is not checked as text | fails `a_manifest_that_breaks_a_rule_is_refused` |
| F20b | `fb/manifest.rs:136` a component with no file | fails `a_manifest_that_breaks_a_rule_is_refused` |
| F20c | `fb/scope.rs:185` a full-mode scope with IDs only | fails `a_scope_that_breaks_a_rule_is_refused` |
| F20d | `fb/manifest.rs:225` a date in another form | fails `a_manifest_that_breaks_a_rule_is_refused`, `a_scope_that_breaks_a_rule_is_refused` |
| F21 | `fb/create.rs:264` a SIGHUP handler | fails `a_hangup_that_the_caller_ignores_does_not_stop_create` |
| G2 | `fb/verify.rs:231` an entry that the manifest does not list is accepted | fails `an_added_removed_or_repeated_entry_fails` |
| G3 | `fb/verify.rs:241` no check of the entry order | fails `a_reordered_oversized_or_crowded_bundle_fails` |
| G5 | `fb/verify.rs:66` no check of the header time against `created_at` | fails `a_changed_header_padding_or_end_fails` |
| G8 | `fb/verify.rs:64` the manifest rules before the signature | **43 of 43 pass** (TR25) |
| G9 | `main.rs:116` no line on a successful `verify` | **43 of 43 pass** (advisory) |
| G16 | `fb/create.rs:158` the scope checksum of the manifest is the hash of nothing | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| G18 | `fb/create.rs:66` the default name without the time | fails `without_a_scope_the_bundle_is_complete` |
| G20 | `fb/sources/records.rs:179` the listed OSV IDs are not fetched | fails 3 tests |
| G22 | `fb/sources/records.rs:51` an older missing delta also ends the list | fails `a_failed_source_leaves_no_bundle` |
| G27 | `fb/create.rs:77` the staging folder in the temp folder | fails the two signal tests |
| W1 | `fb/sources/records.rs:51` any error on yesterday's delta ends the list | **43 of 43 pass** (TR23) |
| W1b | `fb/sources/records.rs:108` any error on today's baseline falls back to yesterday's | **43 of 43 pass** (TR23) |
| W2 | `fb/sources/records.rs:175` a failed OSV querybatch gives an empty list | **43 of 43 pass** (TR23) |
| W3 | `fb/sources/mod.rs:137` the KEV entry has one more byte than the source | **43 of 43 pass** (TR27) |
| W3b | `fb/sources/records.rs:66` a delta entry has one more byte than the source | **43 of 43 pass** (TR27) |
| W4 | `fb/manifest.rs:128` `retrieved_at` is not read as a time | **43 of 43 pass** (TR27) |
| W5 | `fb/manifest.rs:126` `version` is not checked as text | **43 of 43 pass** (TR27) |
| W6 | `fb/sources/mod.rs:96` the Grype DB file is `db.tar` | **43 of 43 pass** (TR27) |
| W6b | `fb/sources/mod.rs:160` the EPSS file is `epss.csv.gz` | **43 of 43 pass** (TR27) |
| W8 | `fb/sources/records.rs:69` a delta's `published` is today's midnight | **43 of 43 pass** (TR27) |
| W8b | `fb/sources/records.rs:136` a baseline's `published` is today's midnight | **43 of 43 pass** (TR27) |
| W9 | `fb/scope.rs:126` a purl entry may have a `version` | **43 of 43 pass** (TR28) |
| W10 | `fb/scope.rs:129` a purl is not checked as plain text | **43 of 43 pass** (TR28) |
| W10b | `fb/scope.rs:138` a name, ecosystem or version is only not empty | **43 of 43 pass** (TR28) |
| M3 | `signing/mod.rs:150` `Material` takes an unknown field | **43 of 43 pass** (TR29) |
| M4 | `signing/mod.rs:114` cosign's `HOME` is the scratch folder | **43 of 43 pass** (TR29) |
| M6 | `fb/verify.rs:158` a manifest cap of 64 KiB | **43 of 43 pass** (TR29) |
| M6b | `fb/verify.rs:21` at most 64 entries | fails `a_reordered_oversized_or_crowded_bundle_fails` |
| P5 | `fb/verify.rs:152` a header with the mode field in another form and a right checksum is accepted | **43 of 43 pass** (TR24) |

Totals: 50 mutations; 27 fail a test; 23 keep every test green. The two AC auditors named 20 of the 23 by reading; G8, G9, F15b and F15c were also on this session's own list, and F15e, W3b and P5 are this session's alone. Each was confirmed by its run before it became a finding. Not run: W7 (a failed `bundle scope --out`; the database test) and a cosign call without `--tlog-upload=false` (it can write to the public transparency log; `bundle_signing.rs:165` asserts the flag).

Repeat runs: the 43 tests passed 215 of 215 with `--stress-count 5`. The `bundle_operator`, `bundle_verify_tar`, `bundle_verify_names` and `bundle_signature_form` tests passed 120 of 120 with `--stress-count 15`.

## Best Practices Found

### 1. Every byte that is not data, at the unit level

`control-plane/src/feeds/bundle/tests/tar.rs:39-75` writes a small tar with the product's `write_tar`, changes each byte outside the entry data in turn and requires the product's `read_entries` to refuse each one. It asserts the count of the changed bytes, so a wrong index range fails the test.

### 2. A stub that holds its answers

`control-plane/tests/blackbox/enrichment_stub.rs:159` (`hold`) and `control-plane/tests/bundle_operator.rs:134-139`: the signal comes while the stub holds its answers, so no delay sets the order of the steps.

### 3. The secret that each run gave

`control-plane/tests/bundle_create_refusals.rs:196-210` reads the `COSIGN_PASSWORD` of each row's own environment, asserts that it is not empty, and looks for it in the output.

## Test File Analysis

### Reviewed Files

`control-plane/tests/`: `bundle_create.rs` (293 lines, 4 tests), `bundle_create_plans.rs` (180, 6), `bundle_create_preconditions.rs` (166, 3), `bundle_create_refusals.rs` (241, 1), `bundle_operator.rs` (235, 3), `bundle_scope.rs` (207, 1), `bundle_signature_form.rs` (67, 1), `bundle_signing.rs` (292, 3), `bundle_verify.rs` (195, 3), `bundle_verify_names.rs` (55, 1), `bundle_verify_tar.rs` (284, 3); helpers `blackbox/bundle/mod.rs` (296), `sources.rs` (176), `archive.rs` (263). `control-plane/src/`: `feeds/bundle/tests/mod.rs` (93, 2 tests), `tests/manifest.rs` (187, 2), `tests/scope.rs` (126, 4), `tests/tar.rs` (75, 2), `signing/tests.rs` (85, 5).

Read as context, not scored: the product files of the story, `control-plane/Dockerfile`, the changed lines of `control-plane/tests/blackbox/mod.rs` (`log_path`) and `blackbox/enrichment_stub.rs` (`hold`), and `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept`.

### Assertions Analysis

Std `assert!` and `assert_eq!` with a message, `TestResult` and `?` in the black-box files; `.unwrap()` in the five unit files, each uniform. No assertion is conditional or unreachable. Loops run over fixed tables, and a count guards each loop that could be empty.

### Test levels

The black-box level is right for the commands, the tar bytes and cosign. The unit level holds the manifest and scope rules, the `.partial` guard, the tar bytes and the strict signature check. The fixes of TR24, TR27 (reader rules) and TR28 belong at the unit level.

## Context and Integration

### What the Context Said

The spec's five ACs, the Always and Never lists, the I/O matrix, the `## AC-to-test` table and the findings TR1 to TR22; architecture "Offline feed bundles", items 1 to 8. Each table row is true: all 44 tests of the story and the DW-152 parser test are named, each exists as a `fn` in the named file, and `tests/standalone.rs:5-14`, `tests/database.rs:23`, `feeds/bundle/mod.rs:127`, `feeds/bundle/tests/mod.rs:4-6` and `signing/mod.rs:251` declare their files. Row 1 is a manual check of the architecture document. The Review Triage Log is not true for two rows (TR24).

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`

### Excluded From Review Set

None. `control-plane/tests/standalone.rs` and `database.rs` hold no test.

### Test runs of this session

All on the tree of `twyuqryt` (`9b6bcf9af812`), in the copy; the review change `zwwvqvvq` holds documents only.

- The 43 standalone and unit tests of the story: 43 of 43 (`cargo nextest run -p armoury --locked --no-fail-fast -E 'test(/^bundle_/) | test(/feeds::bundle::tests|signing::tests/)'`), then 215 of 215 with `--stress-count 5` (0 failed).
- `bundle_operator`, `bundle_verify_tar`, `bundle_verify_names` and `bundle_signature_form`: 120 of 120 with `--stress-count 15` (0 failed).
- The 50 mutation runs above.
- Not run here: `bundle_scope` (the database test; its file did not change, and Build's `check:test-db` run on this change gave 225 of 226, with `bundle_scope` passed and the DW-129 timing test red), the full `mise run check` (Build's run of record on this tree: all steps passed, `test-rust` 398 of 398), `mise run check:codeql` and `mise run e2e` (close stage).

### Dev environment

`localhost:8080/readyz` answered 200 before and after the checks. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `feeds/bundle/verify.rs`, `create.rs`, `manifest.rs`, `scope.rs`, `sources/records.rs` and `signing/mod.rs`. Its `armoury` binary was built at 11:30:23 UTC, after the last product edit (11:30:06 UTC). The image has `/usr/local/bin/cosign` with the pinned `amd64` SHA-256, and no `ARMOURY_TEST_COSIGN` was set.

In the Pod (x86_64, `ARMOURY_OSV_MODE=fleet`, not air-gapped):

- `armoury bundle scope --out`: exit 0, nothing on stderr; the seven fields; `fleet`, base `2026-12-13`, 2,110 packages, 812 IDs; no `?`, no `#`, no database password and no master key in the file. To a folder that is not there: exit 1, an empty stdout and one reason line.
- `create --scope` against the real sources: exit 0 in 46 s, `Created out/fleet.tar (227446784 bytes)`, the size of the file, nothing on stderr, the password not in the output. The printed `armoury bundle verify --key keys/operator.pub out/fleet.tar` printed `out/fleet.tar verifies`, exit 0.
- 20 changed bundles each gave exit 1, an empty stdout and exactly one reason line: six first entry names (control characters, a bidi override, a space, DEL, the byte 0xFF, and the visible name `x`); the owner byte, a user-name byte, the last byte and a checksum byte of the KEV header; the last padding byte of the OSV zip; bytes 0 and 1 of the first zero block; byte 0 and the last byte of the last zero block; one data byte each of the Grype DB, the manifest and the signature; one zero block cut; three zero blocks. Another public key gave the same. The unchanged bundle then verified again.
- A wrong `COSIGN_PASSWORD`: exit 1, an empty stdout, one `sign: ` reason line, the password not in the output, and no new file in `out/`.
- No `armoury-bundle-verify-` or `armoury-signing-` folder stayed in the Pod's `/tmp`. The probe folder of this session was removed.

## Knowledge Base References

`criteria-registry.md`, `test-quality.md`, `data-factories.md`, `test-levels-framework.md`, `selective-testing.md`, `test-healing-patterns.md`, `timing-debugging.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Build adds the rows of TR23.
2. Build adds the case of TR24 and corrects the two rows of the Review Triage Log and the Change Log line.
3. Build fixes TR25 to TR30 where the change is small. A product change is allowed only where a new test shows a defect; then fix the code, never the expectation.
4. Run `mise run check`, then run the test review again.

### Optional

1. TR31 and the advisory observations.
2. The sanitiser of DW-162 (Story 4.6).

### For Daniel

Each run of this review makes new mutations, and each run finds some that no test sees. Of the 23 of this run, three break a rule that the I/O matrix names (TR23). The other 20 break a rule of the architecture text or the Boundaries, and they are low. A fourth run checks the fixes with the same rule for medium: a rule that an AC or the I/O matrix names. You can also accept the low items in the ledger and close the loop.

## Decision

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`: two medium findings are open).

The fixes of the second run are complete, and each one holds its rule against a mutation. The product is right in every check of this session. Two items are open at medium. TR23: `create` can lose a failure of the CVE List or of the OSV listing and still write a bundle with exit 0, and every test stays green. TR24: the spec says that two test changes were made, and they are not in the code; one of them is the only case for a header in another form.

Model note: the four registry workers and the two AC auditors ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session read the product and test files, ran the mutations, the repeat runs and the dev checks, and confirmed each auditor claim by a run before it became a finding.
