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
**Raw Deduction Score**: 90/100
**Score Cap**: 79/100
**Score Override Rule**: Highest severity HIGH caps effective score at 79: min(raw deduction score 90, 79) = 79.
**Review Date**: 2026-12-13 (fourth run; the first, second and third runs each gave 79/100, C, Request Changes)
**Review Scope**: directory (the story's 19 test and test-support files at `lxpzmvms`, `5a0d2014a83c`); the fourth run checked the fix change `lxpzmvms` (`test(story-4.5): address the third TEA test review`) against each finding of the third run, and looked for new gaps
**Reviewer**: TEA Agent (unattended loop run, stage `test-review`, change `qwyxxusr`)

---

Note: This review audits existing tests; it does not generate tests.
Coverage mapping and coverage gates are out of scope here. Use `trace` for coverage decisions.

## Executive Summary

**Overall Assessment**: Build fixed TR23 to TR30 of the third run, and each fix can fail for its rule. The product is right in every check on the dev deployment. Two findings are open at medium. No test dependably needs the verdict of `cosign verify-blob` (TR32). No test has a missing CVE List delta that is not the first one of the list (TR33).

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`)
**Verdict Rule**: Critical = 0 and High > 0 => Request Changes (2 High). The team rule gives the same verdict for another reason: two medium findings of the AC audit are open (TR32, TR33). The two HIGH registry rows are triaged low for the team verdict (see "Recommendations (Should Fix)").

**Context Basis**: pr_diff

**Context Waivers Applied**: 0

**Execution Mode**: subagent

The story has 45 test functions: 28 black-box tests of the `armoury` binary with stub sources and the pinned cosign, 1 database test, and 16 unit tests. The `## AC-to-test` table names all 45, and the Story 4.4 parser test of DW-152. Each name exists in the named file, and a runner reaches each file.

The fix change `lxpzmvms` holds test code and test-support code only. No product file changed. One assertion was removed, as TR30 prescribed (the 200 ms sleep and its `try_wait` check). No other assertion was weakened or removed.

This session did not rely on the records of Build. It made 48 product mutations in a copy of the repository. 38 fail a test in each run. 9 keep every test green. One (TR32) keeps the full run green and fails one test in only 8 of 20 repeat runs. All 24 mutations of the third-run findings now fail a test, and all 6 mutations of the Build review patches fail a test.

No product defect was found.

### Key Strengths

- Each fix of the third run is a real assertion. The 22 mutations that kept every test green in the third run, the failed `--out` write of `bundle scope` (W7) and a SIGHUP handler (K9) each fail a test now.
- The new rows of `a_failed_source_leaves_no_bundle` each send only the request that the fault breaks. Each row can pass only for its own fault, because the test requires exactly one reason line with the component name and the text of that request.
- The KEV and EPSS entries and both CVE List deltas are compared with the bytes that the stubs serve. A re-compressed EPSS file and a compact re-write of the KEV document each fail the fleet test (B5, B1).
- The re-encoded mode case in `feeds/bundle/tests/tar.rs` first asserts the original field, then shows with the `tar` crate that the new form is the same mode. The golden header test holds its checksum helper.
- The repeat runs are stable: 220 of 220 for the 44 tests without a database, and 165 of 165 for the operator, verify, tar, names and signature-form tests.

### Key Weaknesses

- [H2] `control-plane/tests/blackbox/bundle/sources.rs:91`: the stubs and the binary each read the UTC date from the live clock.
- [H1] `control-plane/tests/blackbox/bundle/sources.rs:173`: one sleep of up to 301 s keeps a test away from a UTC midnight; it has no loop and no deadline.
- [M3] `control-plane/tests/bundle_scope.rs:70`: one test asserts five subjects of two commands.
- [M3] `control-plane/tests/bundle_signing.rs:126`: one test asserts the password channel, the cosign flags, the run folders and the `verify-blob` call.
- [M3] `control-plane/tests/bundle_create_refusals.rs:38`: the table of failed sources is followed by two other subjects.

### Advisory Observations

- `control-plane/tests/bundle_verify.rs:54-84`: the key pair and the signature are new in each run, so the changed bytes differ from run to run. Put the signature entry's text in the failure message (it holds no secret). TR32 removes the random result.
- `control-plane/tests/bundle_create_refusals.rs:125-129`: the fault "the baseline has fewer records than the minimum" is never turned off (also in the earlier runs). No later row reads that baseline: the stub checks its failing paths first.
- `control-plane/tests/bundle_signing.rs:191-192`: the "removed after it" check cannot fail for the two `sign-blob` folders. They are in the staging folder, which `create` removes whole. The `verify-blob` check at lines 226-228 can fail.
- `control-plane/src/feeds/bundle/tests/tar.rs:79-80`: the count assertion holds by the form of the loop. The guard of the index range is at lines 65-69.
- `control-plane/tests/blackbox/bundle/mod.rs:29`: `Workspace::create` names its folder from the label and the clock only, with `create_dir_all`. The 28 labels are unique today. DW-80 has this site.
- `control-plane/tests/bundle_signing.rs:48`, `bundle_verify.rs:40`, `blackbox/bundle/mod.rs:82`: three direct cosign calls have no time limit, and `.config/nextest.toml` sets none. The calls are offline.
- `let parts: Vec<&[u8]> = entries.iter().map(|entry| raw(&tar, entry)).collect();` is at five places in three files. This is past the third use (AGENTS.md); a helper in `blackbox/bundle/archive.rs` removes the copies.
- The Change Log line of the Build review of the second test review fixes says "8 patched". The triage count is right; six of the eight patches were applied in that change and two in `lxpzmvms` (TR24, recorded).

### Summary

No test is disabled, focused, tautological or without an assertion, and no stub is asserted against itself. The registry found 0 CRITICAL, 2 HIGH, 3 MEDIUM and 4 LOW rows. The AC audit found 2 medium and 6 low findings. The team verdict is `changes-requested`.

## Third run findings: status

Each line gives the fix and the mutation run of this session that now fails a test. The run IDs are in "Mutation runs".

| Finding | Fixed | Where | Runs that now fail a test |
| --- | --- | --- | --- |
| TR23 no HTTP error of the CVE List or OSV (medium) | yes | `tests/bundle_create_refusals.rs:136-189`; `tests/blackbox/records_stub.rs:195-203` | W1, W1b, W2, B2 |
| TR24 the re-encoded mode case and the record (medium) | yes | `src/feeds/bundle/tests/tar.rs:79-95`; Review Triage Log rows 5 and 10; the corrected Change Log line | P5 |
| TR25 the signature before the manifest rules | yes | `tests/bundle_verify.rs:100-108`; `tests/bundle_verify_names.rs:48-53` | G8 |
| TR26 more hostile names | yes | `tests/bundle_verify_names.rs:34-47` | F15b, F15c, F15e |
| TR27 the source's bytes, the paths, `published`, reader rules | yes | `tests/bundle_create.rs:66-82`, `:105-107`, `:118-119`, `:149-156`, `:269-277`; `tests/bundle_create_plans.rs:115`, `:130`; `src/feeds/bundle/tests/manifest.rs:55-66`, `:147-152` | W3, W3b, W4, W5, W6, W6b, W8, W8b, B1, B3, B4, B5, B6 |
| TR28 scope rules and a failed `scope --out` | yes | `src/feeds/bundle/tests/scope.rs:75-89`; `tests/bundle_scope.rs:164-174` | W9, W10, W10b, W7 |
| TR29 signing and limits | yes | `src/signing/tests.rs:87-110`; `tests/bundle_signing.rs:134`, `:177-192`, `:226-228`; `tests/bundle_verify.rs:167-171` | M3, M3b, M3c, M3d, M3e, M4, M6 |
| TR30 the sleep of the SIGHUP test | yes | `tests/bundle_operator.rs:133-143` | K9 |
| TR31 (optional) | not done | see TR40 | not applicable |

Earlier runs: TR1 to TR12, TR14 and TR15 to TR21 were fixed and confirmed in the second and third runs. TR13, TR22 and TR31 are optional and were not done.

The records that TR24 named are true now. Review Triage Log rows 5 and 10 say "recorded but not applied in `twyuqryt` (TR24); applied in `lxpzmvms`", and the code holds both patches.

## AC audit findings of the fourth run

"Proven" means a mutation run of this session: with the product change, all 44 standalone and unit tests of the story stay green (for TR38: the database test stays green).

Triage for the team verdict. Medium: an AC or a row of the I/O matrix names the rule, and with the break the operator gets a wrong result without a failure (a bundle that verifies when it must not, or a bundle that is written when it must not be). Low: the result stays right and a text is wrong, or only the Always text or the architecture names the rule. This is the practice of the earlier runs (TR6 and TR25 were low; TR16 and TR23 were medium).

### Medium (open)

**TR32 (AC 4 "the manifest is signed with cosign"; AC 5; matrix "Wrong key" and "Tampered").** No test dependably needs the verdict of `cosign verify-blob`. Proven: `let _ = self.run(args, None).await;` in `verify_blob` (`control-plane/src/signing/mod.rs:91`, D1a). The full run was green (44 of 44). In 20 repeat runs, `any_changed_byte_fails_verification` passed 12 times and failed 8 times, and `another_key_fails` passed 20 times. With that change, `verify` accepts a manifest that another key signed, when the signature file holds the operator's hint. The hint is the hash of the public key, so it is not secret.

Why the tests pass:

- `another_key_fails` (`control-plane/tests/bundle_verify.rs:117-145`) gives `verify` the attacker's signature with the attacker's hint. The hint check of `check_strictly` refuses it without cosign (`signing/mod.rs:189`).
- A changed manifest byte is refused by the digest check (`signing/mod.rs:214-215`).
- Only the changed middle character of the signature value needs cosign (`bundle_verify.rs:78`, `:95`). `^= 1` often gives a character outside base64 (`A` becomes `@`), and then the base64 check refuses the file without cosign. The signature is new in each run, so the result is random.

The product is right. On the dev deployment, a signature of another key with the operator's hint gave exit 1 with cosign's own reason. Smallest fix, two test changes:

1. In `another_key_fails`: in the attacker's signature, replace the hint text with the hint of `entries[1]`. Assert the refusal with one reason that starts with `manifest.json: its signature does not verify`. Keep the present case.
2. In `positions` and `any_changed_byte_fails_verification`: change the middle character of the signature value to another character of the base64 alphabet (for example `B`, or `C` when it is `B`), not `^= 1`.

**TR33 (AC 2; matrix "Source fails: ... old delta 404: no bundle, exit non-zero with the source and reason"; Always "a 404 on an older one fails `create`").** The only older missing delta in a test is the delta of the base day, the first of the list. Proven: `Err(enrichment::Error::NotPublished(_)) if day != base => break,` (`control-plane/src/feeds/bundle/sources/records.rs:51`, D11) keeps every test green. A missing delta after the first one then ends the list, and `create` writes a bundle with exit 0 whose CVE List stops before the gap. The two 404 cases of the tests are the base day's own delta (`control-plane/tests/bundle_create_refusals.rs:105-113`, base `day(3)`, never published) and yesterday's delta (`control-plane/tests/bundle_create_plans.rs:104-118`).

The product is right today. Smallest fix, one row in the table of `a_failed_source_leaves_no_bundle`: "a delta between the base and yesterday is missing". Fault on: `publish_delta(day(3), ...)` with an empty delta and `withdraw_delta(day(2))`. Fault off: publish the delta of `day(2)` again and withdraw the one of `day(3)`. Scope `stale`, names `["cve_list"]`, detail: the date of `day(2)`. DW-160 holds the product question about this rule (Story 4.6); the test holds the rule of the spec as it is now.

### Low (open; fix them with the medium items where the change is small)

**TR34 (matrix "KEV 500 ... exit non-zero with the source and reason").** Proven: `failed("epss", error)` in `kev()` (`control-plane/src/feeds/bundle/sources/mod.rs:127`, D12) keeps every test green. A KEV failure then has the name `epss`. The only KEV failure of the tests is the row where KEV and EPSS fail together, and it takes either name (`bundle_create_refusals.rs:74-82`). The exit code and the URL in the reason stay right. Fix: one row with `sources.enrichment.tamper(on.then_some(Document::CountMismatch))`, names `["kev"]`, detail `its count`.

**TR35 (AC 2 "each component's source").** The `source` of the CVE List deltas and of fleet OSV is compared by its start only (`control-plane/tests/bundle_create.rs:134`, `:163`). Proven green: `format!("{api}v1/querybatch")` (D13, `sources/records.rs:206`) and `format!("{}{base}", source.cve_list)` (D13b, `:72`). The other components, the baseline and the mirror are compared by equality. Fix: `assert_eq!` with the value of `sources.records.env()`.

**TR36 (AC 4 "adds the pinned cosign binary to the control-plane image").** The pin test counts two `COPY --from=cosign` lines in the file (`control-plane/tests/bundle_signing.rs:307-310`). Proven green: both lines in the `dev` stage, so that the final image has no cosign (D1b). The image then fails at the first bundle command, so the break cannot stay hidden; DW-158 (Story 4.6) runs a bundle command in a built image. Fix: require one line between `FROM chef AS dev` and the next `FROM`, and one after the last `FROM`. The Syft and Grype pin tests have the same form.

**TR37 (architecture items 4 and 8 "Each file holds the source's own bytes"; Always "The raw JSON of each record goes into a zip").** Two stubs serve bytes that a serialiser writes again in the same form. Proven green: each fleet OSV record parsed and written again as compact JSON (X1, `sources/records.rs:200`; the stub serves `to_string()`, `control-plane/tests/blackbox/records_stub.rs:329`), and the KEV document written again by `manifest::written` (X6, `sources/mod.rs:137`; the stub serves the pretty form with a final new line, `control-plane/tests/blackbox/enrichment_stub.rs:95-97`). The compact KEV re-write fails a test (B1). Fix in the stubs: serve a form that no serialiser writes, for example two spaces before the final new line of the KEV document, and a space after the first `{` of an OSV record.

**TR38 (architecture item 5, the scope manifest).** Proven green with the database test: `created_at` of the export as the Unix epoch (D22, `control-plane/src/feeds/bundle/scope.rs:90`), and `records::uncovered_aliases` in place of `records::fleet_aliases` (D21, `scope.rs:72`: the export then leaves out each ID that a stored OSV record covers). The test only parses `created_at` (`control-plane/tests/bundle_scope.rs:52-53`), and its database holds no OSV record. Fix: assert `created_at` between the start of the test and now plus 1 s; insert one `enrichment.osv_records` row whose keys hold `GO-2026-0001` before the export, with the same expected IDs.

**TR39 (registry H2 and H1, triaged low).** `control-plane/tests/blackbox/bundle/sources.rs:91` reads the UTC date from the live clock, and the binary reads its own. `clear_of_day_change` (`:166-176`) keeps a test away from a UTC midnight with one sleep of up to 301 s (`:173`). Neither lets a broken rule pass. A test that starts more than 5 minutes before midnight and is still running at midnight fails falsely; the longest test of the story takes 11 s. A pinned date needs a test-only date setting in the product, which is a product decision: DW-163 has it. Smaller fix without the product: a loop that reads the UTC date again, with a deadline.

**TR40 (optional; no change needed).** Registry rows: M3 `bundle_scope.rs:70`, `bundle_signing.rs:126` and `bundle_create_refusals.rs:38`; L6 `bundle_create.rs:103`, `feeds/bundle/tests/tar.rs:32` and `signing/tests.rs:58`; L7 `bundle_signing.rs:240`. The advisory observations above. TR22 and TR31 are unchanged.

## Quality Criteria Assessment

| Criterion | Status | Violations | Notes |
| --- | --- | --- | --- |
| Disabled or focused tests (C1, C2) | PASS | 0 | no `#[ignore]`; each file is declared to a runner |
| Explicit assertions (C3, C4, C6, H10) | PASS | 0 | the `is_err()` tables assert accept against refuse, each with a control |
| Stub asserted against itself (C5) | PASS | 0 | each stub or wrapper is read after a run of the real binary |
| Hard waits (H1) | FAIL | 1 | `blackbox/bundle/sources.rs:173`; the three 20 ms sleeps are polls with a deadline |
| Wall-clock fixture (H2) | FAIL | 1 | `blackbox/bundle/sources.rs:91` |
| Conditional assertions (H3) | PASS | 0 | `bundle_create_refusals.rs:234` and `bundle_verify.rs:101` read a constant of the case table |
| Shared state (H4) | PASS | 0 | each test has its own workspace, key pair, stubs on port 0 and a cleared child environment |
| File size (H5) | PASS | 0 | largest file 334 lines (`bundle_create.rs`) |
| Network-first (M1) | PASS (n/a) | 0 | no file navigates |
| Repeated payload (M2) | PASS | 0 | no shape is built three times in one file |
| Test checks unrelated things (M3) | WARN | 3 | `bundle_scope.rs:70`, `bundle_signing.rs:126`, `bundle_create_refusals.rs:38` |
| No grouping (M4) | PASS | 0 | each file is a Rust module, so a failure prints with its module path |
| Unawaited async (M6) | PASS | 0 | two async tests; each future is awaited |
| Unexplained values (L6) | WARN | 3 | `bundle_create.rs:103`, `tests/tar.rs:32`, `signing/tests.rs:58` |
| Assertion style (L7) | WARN | 1 | Convention: assertionStyle (8 of 8 sampled); `bundle_signing.rs:240` |
| BDD naming (L5) | PASS | 0 | Convention: bddNaming (8 of 8 sampled); all 45 names state behaviour |
| Priority markers (L2), test IDs (L3) | PASS (n/a) | 0 | the repository uses no such convention (0 of 8 sampled) |
| Playwright Utils (M9, L9), Pact.js Utils (M10) | n/a | 0 | the flag is on, the packages are not installed: run `framework` if the utilities are wanted |
| Mobile and Pact rows (C7, H6-H9, M8, L4, L8) | PASS (n/a) | 0 | no Maestro flow, no Pact file |

Convention baseline: 85 Rust test files outside the review set in `control-plane/tests/`, the closest 40 scanned, 8 read (`agent_connection_states.rs`, `agent_long_poll_refusals.rs`, `agent_reconnects.rs`, `agent_transports.rs`, `enrichment_catch_up.rs`, `enrichment_record_issues.rs`, `evidence_coverage.rs`, `evidence_owner_guards.rs`). priorityMarkers 0 of 8, testIds 0 of 8, networkFirst 0 of 8, playwrightUtils 0 of 8, bddNaming 8 of 8, dataFactories 8 of 8, fixtures 8 of 8, assertionStyle 8 of 8.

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

No registry CRITICAL row fired. For the team verdict, Build fixes TR32 (two test changes) and TR33 (one table row).

## Recommendations (Should Fix)

The registry rows of this run, each at its registry severity. For the team verdict the two HIGH rows are triaged low, as in the earlier runs: neither lets a broken rule pass. That triage is an unattended decision, and Daniel can reverse it. It changes no count and no score.

### 1. [H2] The UTC date from the live clock on both sides

`control-plane/tests/blackbox/bundle/sources.rs:91`: `today: Offset::UTC.to_datetime(Timestamp::now()).date()`; the binary reads its own date (`control-plane/src/feeds/bundle/create.rs:62`, `:98`). The value sets the day boundary of the CVE List and the 30-day rule of the base. A fixed date needs a test-only date setting in the product: DW-163 has it. Reference: `timing-debugging.md`. Team triage: low (TR39).

### 2. [H1] One sleep that keeps a test away from midnight

`control-plane/tests/blackbox/bundle/sources.rs:173`: `std::thread::sleep(left + Duration::from_secs(1));`, with no loop, no deadline and no second read of the clock. The first run asked for this guard (TR12). The earlier runs gave this row to a sleep of the SIGHUP test, which is removed now (TR30). Fix: the H2 fix removes the wait; without it, a loop on the UTC date with a deadline. Reference: `test-quality.md` (no hard waits). Team triage: low (TR39).

### 3. [M3] One test that asserts five subjects of two commands

`control-plane/tests/bundle_scope.rs:70`: the `bundle scope` document, the `--out` file, the failed `--out`, the full mode, and a `bundle create` run. Fix: keep the document under the present name and move the other subjects into their own tests; share the seed data, not the assertions. Reference: `test-quality.md` (one concern, counted by subject).

### 4. [M3] The password test also holds the cosign flags and the run folders

`control-plane/tests/bundle_signing.rs:126`: the password channel, the flags of the two `sign-blob` calls, the life of cosign's folders, and the `verify-blob` call. Fix: one test for the cosign calls and one for the folders; the wrapper becomes a helper of the file.

### 5. [M3] A failure table with two more subjects

`control-plane/tests/bundle_create_refusals.rs:38`: after the table of 16 failures, the test also holds the password check and the second `create` to one `--out`. Fix: move those two into their own tests.

### 6. [L6] Three bare values

`control-plane/tests/bundle_create.rs:103` (the KEV release time, a copy of `blackbox/bundle/sources.rs:95`), `control-plane/src/feeds/bundle/tests/tar.rs:32` (the ustar field offsets and the octal time) and `control-plane/src/signing/tests.rs:58` (`91`, the DER length of a P-256 public key). Fix: a named constant or a one-line comment for each.

### 7. [L7] One test in another assertion style

`control-plane/tests/bundle_signing.rs:240`: `.expect(...)` in a test that returns `()`. Convention: assertionStyle (8 of 8 sampled). Fix: return `TestResult` and use `.ok_or(...)?`.

## Mutation runs

Run in a copy of the repository outside the synced folder (`/tmp/armoury-mut45d`, with a clone of the build folder; removed after the runs), so the dev deployment never saw a mutated file. Each run changed one product file (D1b: `control-plane/Dockerfile`), ran the 44 tests of the story that need no database (28 black-box, 16 unit) and wrote the file back from the workstation tree. A script checked that each mutation changed its file, and each one compiled. A last `diff -rq` of `control-plane` showed no difference. The three database runs used the same copy and a database Pod of this session.

Baseline of the copy: 44 of 44 (17 s of test time); `bundle_scope` 1 of 1 (43 s).

Paths are under `control-plane/src/`. "fb" is `feeds/bundle`.

| ID | Mutation | Result |
| --- | --- | --- |
| W1 | `fb/sources/records.rs:51` any error on yesterday's delta ends the list | fails `a_failed_source_leaves_no_bundle` |
| W1b | `fb/sources/records.rs:108` any error on today's baseline falls back to yesterday's | fails `a_failed_source_leaves_no_bundle` |
| W2 | `fb/sources/records.rs:175` a failed OSV querybatch gives an empty list | fails `a_failed_source_leaves_no_bundle` |
| W3 | `fb/sources/mod.rs:137` the KEV entry has one more byte than the source | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| W3b | `fb/sources/records.rs:66` a delta entry has one more byte than the source | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| W4 | `fb/manifest.rs:128` `retrieved_at` is not read as a time | fails `a_manifest_that_breaks_a_rule_is_refused` |
| W5 | `fb/manifest.rs:126` `version` is not checked as text | fails `a_manifest_that_breaks_a_rule_is_refused` |
| W6 | `fb/sources/mod.rs:96` the Grype DB file is `db.tar` | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| W6b | `fb/sources/mod.rs:160` the EPSS file is `epss.csv.gz` | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| W8 | `fb/sources/records.rs:69` a delta's `published` is today's midnight | fails `a_missing_delta_of_yesterday_ends_the_plan` |
| W8b | `fb/sources/records.rs:136` a baseline's `published` is today's midnight | fails `without_todays_baseline_yesterdays_is_carried` |
| W9 | `fb/scope.rs:126` a purl entry may have a `version` | fails `a_scope_that_breaks_a_rule_is_refused` |
| W10 | `fb/scope.rs:129` a purl is not checked as plain text | fails `a_scope_that_breaks_a_rule_is_refused` |
| W10b | `fb/scope.rs:138` a name, ecosystem or version is only not empty | fails `a_scope_that_breaks_a_rule_is_refused` |
| M3 | `signing/mod.rs:150` `Material` takes an unknown field | fails `a_signature_with_a_field_that_cosign_does_not_write_is_refused_when_signing` |
| M3b | `signing/mod.rs:156` `Hint` takes an unknown field | fails the same test |
| M3c | `signing/mod.rs:162` `MessageSignature` takes an unknown field | fails the same test |
| M3d | `signing/mod.rs:169` `MessageDigest` takes an unknown field | fails the same test |
| M3e | `signing/mod.rs:142` `SigstoreBundle` takes an unknown field | fails the same test |
| M4 | `signing/mod.rs:114` cosign's `HOME` is the scratch folder | fails `the_key_password_reaches_cosign_only_through_its_environment` |
| M6 | `fb/verify.rs:158` a manifest cap of 64 KiB | fails `a_signed_manifest_that_breaks_a_rule_fails` |
| P5 | `fb/verify.rs:152` a header with the mode field in another form and a right checksum is accepted | fails `a_change_to_any_byte_that_is_not_entry_data_is_refused` |
| G8 | `fb/verify.rs:54` the manifest rules before the signature | fails `any_changed_byte_fails_verification`, `hostile_names_and_unsigned_text_never_reach_the_terminal` |
| F15b | `fb/verify.rs:191` `printable` also takes a space | fails `hostile_names_and_unsigned_text_never_reach_the_terminal` |
| F15c | `fb/verify.rs:191` also DEL (0x7F) | fails the same test |
| F15e | `fb/verify.rs:191` every ASCII byte but the new line | fails the same test |
| K9 | `fb/create.rs:262` a SIGHUP handler | fails `a_hangup_that_the_caller_ignores_does_not_stop_create` |
| B1 | `fb/sources/mod.rs:137` the KEV document staged as compact JSON, written again | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| B2 | `enrichment/osv/fleet.rs:125` any error of a record GET is a miss | fails `a_failed_source_leaves_no_bundle` |
| B3 | `fb/manifest.rs:252` `plain` without `trim` | fails `a_manifest_that_breaks_a_rule_is_refused` |
| B4 | `fb/manifest.rs:252` `MAX_TEXT + 1` | fails `a_manifest_that_breaks_a_rule_is_refused` |
| B5 | `fb/sources/mod.rs:160` the EPSS file compressed again | fails `a_fleet_bundle_holds_every_feed_with_its_manifest` |
| B6 | `fb/manifest.rs:87` `created_at` of a manifest is not read as a time | fails `a_manifest_that_breaks_a_rule_is_refused` |
| X2 | `fb/sources/mod.rs:59` a staged file's checksum is the hash of nothing | fails 21 tests |
| X3 | `signing/mod.rs:214` no check of the digest algorithm | fails `a_signature_of_another_key_type_is_refused_when_signing` |
| X4 | `signing/mod.rs:215` no check of the digest value | fails `a_byte_that_cosign_does_not_check_is_refused`, `a_signature_of_another_key_type_is_refused_when_signing` |
| X5 | `fb/verify.rs:221` a listed file that is not in the tar is accepted | fails `an_added_removed_or_repeated_entry_fails` |
| W7 | `fb/scope.rs:104` a failed `--out` write of `bundle scope` exits 0 | fails `the_scope_lists_only_vulnerability_ids_and_package_coordinates` (database run) |
| D1a | `signing/mod.rs:91` `verify_blob` ignores the result of `cosign verify-blob` | **44 of 44 pass** in the full run; 8 of 20 repeat runs of `any_changed_byte_fails_verification` fail (TR32) |
| D11 | `fb/sources/records.rs:51` a missing delta after the first one ends the list | **44 of 44 pass** (TR33) |
| D12 | `fb/sources/mod.rs:127` a KEV failure has the name `epss` | **44 of 44 pass** (TR34) |
| D13 | `fb/sources/records.rs:206` the fleet OSV `source` is the API URL with `v1/querybatch` | **44 of 44 pass** (TR35) |
| D13b | `fb/sources/records.rs:72` the delta `source` is the releases URL with the base date | **44 of 44 pass** (TR35) |
| D1b | `Dockerfile:102`, `:112` both cosign copies in the `dev` stage | **44 of 44 pass** (TR36) |
| X1 | `fb/sources/records.rs:200` each fleet OSV record written again as compact JSON | **44 of 44 pass** (TR37) |
| X6 | `fb/sources/mod.rs:137` the KEV document written again by `manifest::written` | **44 of 44 pass** (TR37) |
| D22 | `fb/scope.rs:90` the export's `created_at` is the Unix epoch | **`bundle_scope` passes** (TR38; database run) |
| D21 | `fb/scope.rs:72` the export uses `records::uncovered_aliases` | **`bundle_scope` passes** (TR38; database run) |

Totals: 48 mutations; 38 fail a test in each run; 9 keep every test green; 1 (D1a) keeps the full run green and fails a test in 8 of 20 repeat runs. The two AC auditors named D1a, D11, D12, D13, D1b, X6, D22 and D21 by reading; X1 is this session's own. Each was confirmed by its run before it became a finding. Not run: a cosign call without `--tlog-upload=false` (it can write to the public transparency log; `bundle_signing.rs:165` asserts the flag).

Repeat runs on the unchanged tree: the 44 tests passed 220 of 220 with `--stress-count 5`. The `bundle_operator`, `bundle_verify`, `bundle_verify_tar`, `bundle_verify_names` and `bundle_signature_form` tests passed 165 of 165 with `--stress-count 15`.

## Best Practices Found

### 1. A table row that can pass only for its own fault

`control-plane/tests/bundle_create_refusals.rs:57-68` and `:136-189`: each new row has a scope that sends one kind of request, and the test requires exactly one reason line with the component name and the text of that request.

### 2. The source's bytes from the stub's own state

`control-plane/tests/blackbox/enrichment_stub.rs:125-139` and `records_stub.rs:145-151`: the expected bytes come from the stub, not from a value of the product, and the stubs serve forms that a default re-write does not give (a gzip file name and the best level).

### 3. A control beside each new refusal

`control-plane/src/feeds/bundle/tests/manifest.rs:55-56` accepts a version of 2048 bytes before it refuses 2049 bytes, and `control-plane/tests/bundle_verify.rs:167-171` verifies a signed manifest of exactly 1 MiB beside the refusal of one more byte.

## Test File Analysis

### Reviewed Files

`control-plane/tests/`: `bundle_create.rs` (334 lines, 4 tests), `bundle_create_plans.rs` (196, 6), `bundle_create_preconditions.rs` (166, 3), `bundle_create_refusals.rs` (299, 1), `bundle_operator.rs` (233, 3), `bundle_scope.rs` (218, 1), `bundle_signature_form.rs` (67, 1), `bundle_signing.rs` (311, 3), `bundle_verify.rs` (202, 3), `bundle_verify_names.rs` (83, 1), `bundle_verify_tar.rs` (284, 3); helpers `blackbox/bundle/mod.rs` (296), `sources.rs` (176), `archive.rs` (263). `control-plane/src/`: `feeds/bundle/tests/mod.rs` (93, 2 tests), `tests/manifest.rs` (204, 2), `tests/scope.rs` (141, 4), `tests/tar.rs` (96, 2), `signing/tests.rs` (110, 6).

Read as context, not scored: the product files of the story, `control-plane/Dockerfile`, `control-plane/tests/blackbox/mod.rs`, `blackbox/enrichment_stub.rs`, `blackbox/records_stub.rs`, and `enrichment/osv/tests.rs::a_severity_without_a_type_is_dropped_and_the_record_kept`.

### Assertions Analysis

Std `assert!` and `assert_eq!` with a message, `TestResult` and `?` in the black-box files; `.unwrap()` in the five unit files, each uniform. No assertion is conditional or unreachable. Loops run over fixed tables, and a count guards each loop that could be empty.

### Test levels

The black-box level is right for the commands, the tar bytes and cosign. The unit level holds the manifest and scope rules, the `.partial` guard, the tar bytes and the strict signature check. The fixes of TR32 and TR33 belong at the black-box level: TR32 needs the real cosign, and TR33 needs the download loop.

## Context and Integration

### What the Context Said

The spec's five ACs, the Always and Never lists, the I/O matrix, the `## AC-to-test` table and the findings TR1 to TR31; architecture "Offline feed bundles", items 1 to 8. Each table row is true: all 45 tests of the story and the DW-152 parser test are named, each exists as a `fn` in the named file, and `tests/standalone.rs:5-14`, `tests/database.rs:23`, `feeds/bundle/mod.rs:126-127`, `feeds/bundle/tests/mod.rs:4-6` and `signing/mod.rs:250-251` declare their files. Row 1 is a manual check of the architecture document.

### Related Artifacts

- Spec: `_bmad-output/implementation-artifacts/spec-4-5-offline-feed-bundle-format-and-creation.md`
- ATDD checklist: `_bmad-output/test-artifacts/atdd-checklist-4-5-offline-feed-bundle-format-and-creation.md`

### Excluded From Review Set

None. `control-plane/tests/standalone.rs` and `database.rs` hold no test.

### Test runs of this session

All on the tree of `lxpzmvms` (`5a0d2014a83c`), in the copy; the review change `qwyxxusr` holds documents only.

- The 44 standalone and unit tests of the story: 44 of 44 (`cargo nextest run -p armoury --locked --no-fail-fast -E 'test(/^bundle_/) | test(/feeds::bundle::tests|signing::tests/)'`), then 220 of 220 with `--stress-count 5` (0 failed).
- `bundle_operator`, `bundle_verify`, `bundle_verify_tar`, `bundle_verify_names` and `bundle_signature_form`: 165 of 165 with `--stress-count 15` (0 failed).
- `bundle_scope`: 1 of 1 with `--profile ci-db` against the database Pod of this session (`armoury-test-db-tea45d-1797172500`, deleted by name after the runs).
- The 48 mutation runs above.
- Not run here: the full `mise run check` and `mise run check:test-db` (Build's runs of record on this tree: all steps passed, `test-rust` 399 of 399; `check:test-db` 225 of 226 with the DW-129 timing test red), `mise run check:codeql` and `mise run e2e` (close stage).

### Dev environment

`localhost:8080/readyz` answered 200 before and after the checks. The control-plane Pod holds the workstation's files: equal SHA-256 sums for `feeds/bundle/mod.rs`, `create.rs`, `verify.rs`, `manifest.rs`, `scope.rs`, `sources/mod.rs`, `sources/records.rs`, `signing/mod.rs`, `enrichment/osv/fleet.rs` and `main.rs`. Its `armoury` binary was built at 13:11:30 UTC, after the last product file time (13:11:11 UTC). The image has `/usr/local/bin/cosign` with the pinned `amd64` SHA-256, and no `ARMOURY_TEST_COSIGN` was set.

In the Pod (x86_64, `ARMOURY_OSV_MODE=fleet`, not air-gapped):

- `armoury bundle scope --out`: exit 0, nothing on stdout or stderr; `fleet`, base `2026-12-13`, 2,110 packages, 812 IDs; no `?`, no `#`, no database password and no master key in the file. To a folder that is not there: exit 1, an empty stdout, the one line `armoury bundle: missing/scope.json: No such file or directory (os error 2)`, and no new folder.
- `create --scope` against the real sources: exit 0 in 46 s, `Created out/fleet.tar (227460096 bytes)`, the size of the file, nothing on stderr, the password not in the output. The printed `armoury bundle verify --key keys/operator.pub out/fleet.tar` printed `out/fleet.tar verifies`, exit 0.
- 15 changed bundles each gave exit 1, an empty stdout, exactly one reason line and no byte outside printable ASCII on stderr. One data byte of the manifest and of the signature: `manifest.json: its signature does not verify with keys/operator.pub: ...`. One data byte of the Grype DB, the KEV file, the EPSS file and the OSV zip: `<path>: its size or SHA-256 is not the manifest's`. The KEV header mode as `000644 ` with its checksum made right: `<path>: its tar header is not the one ...`. Five first entry names (cursor-up and erase, a carriage return, a space, DEL, a new line with an erase): `entry 0: its path is empty or holds a byte outside ASCII 0x21 to 0x7E`. Manifest text that nobody signed, with an escape in a field name: the signature reason. Byte 1 of the first zero block: `entry 6: ...`. The last byte of the file: `exactly two zero blocks must end it`. The bundle had its first SHA-256 again after the changes and verified again.
- TR32 on the product: another public key gave exit 1. A signature of the manifest by another key gave exit 1 with the attacker's hint and also with the operator's hint, each time with cosign's own reason (`cosign: the tool exited with status 1`). The control: the attacker's bundle verified with the attacker's key.
- A source that fails: with the OSV API on a closed port, `create` gave exit 1 in 1 s, an empty stdout, the one reason line `osv: the download: error sending request` and an empty output folder. With the CVE List on a closed port and a base of yesterday: the same with `cve_list:`. A wrong `COSIGN_PASSWORD` gave exit 1 with one `sign:` reason line before any download, and an empty output folder.
- SIGHUP: `create` started with SIGHUP ignored got SIGHUP after 8 s, ran on, and ended with exit 0, an empty stderr and only `fleet.tar` in its folder; that bundle verified.
- No `armoury-bundle-verify-` or `armoury-signing-` folder stayed in the Pod's `/tmp`. The probe folder of this session was removed.

## Knowledge Base References

`criteria-registry.md`, `test-quality.md`, `data-factories.md`, `test-levels-framework.md`, `selective-testing.md`, `test-healing-patterns.md`, `timing-debugging.md`.

## Next Steps

### Immediate Actions (Before Merge)

1. Build makes the two test changes of TR32.
2. Build adds the row of TR33.
3. Build fixes TR34 to TR38 where the change is small. A product change is allowed only where a new test shows a defect; then fix the code, never the expectation.
4. Run `mise run check` and `mise run check:test-db` (the stubs and `bundle_scope` change), then run the test review again.

### Optional

1. TR39, TR40 and the advisory observations.
2. DW-163 (a test-only date setting) and DW-158 (a bundle command in a built image), both with Story 4.6.

### For Daniel

- This is the fourth run, and it has two medium findings again. Both are in rules that an AC or the I/O matrix names, and both are small test changes. TR32 is the more important one: the proof that the signature check of cosign is necessary was random.
- Each run makes new mutations, and each run finds some that no test sees. The counts fall: 23 green of 60 in the first run, 19 of 59 in the second, 23 of 50 in the third, and 9 of 48 in this run (with one random result).
- The spec records 11 stage sessions for this story (the plan, ATDD, Build, the Code Review, four test reviews and three Build sessions for their fixes). `maxLaunchesPerStory` in `.pi/extensions/bmad-flow/flow.json` is 12, so the loop can stop after the next Build session, before a fifth test review. You can then start the test review yourself, or accept the low items in the ledger and close the story after the fixes of TR32 and TR33.

## Decision

**Recommendation**: Request Changes (team verdict `test_review: 'changes-requested'`: two medium findings are open).

The fixes of the third run are complete, and each one holds its rule against a mutation. The product is right in every check of this session. Two items are open at medium. TR32: when `verify` ignores the result of `cosign verify-blob`, the full test run is green, and the one test that can see the change fails in only 8 of 20 repeat runs. TR33: a missing CVE List delta that is not the first of the list can end the list in place of a failure, and every test stays green.

Model note: the four registry workers and the two AC auditors ran on `anthropic/claude-fable-5-2`, the model that the team policy names. No launch failed. This session read the product and test files, ran the mutations, the repeat runs and the dev checks, and confirmed each auditor claim by a run before it became a finding.
