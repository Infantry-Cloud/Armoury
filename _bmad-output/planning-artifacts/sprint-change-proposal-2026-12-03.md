# Sprint Change Proposal 2026-12-03: STORY-1.2 revision 2

- Status: approved by Daniel, 2026-12-03 (scope: minor)
- Trigger story: Story 1.2, `_bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md` (STORY-1.2 r1, approved 2026-12-03T18:59:46Z)
- Change: jj `ulmvnors` (`docs(story-1.2): revise acceptance contract r2`)
- Mode: batch (two small proposals)

## 1. Issue summary

Build implementation (change `zlurskkq`) stopped on two defects in locked ATDD tests:

- **B1, VAL-6 names a flag that does not exist.** VAL-6 and `mise-tasks/check/chart.test.mjs:182`
  require `-telemetry=false` on the SeaweedFS container. `weed mini` 4.56 has no such flag. The
  upstream source (`weed/command/mini.go` at tag `4.56`) defines `master.telemetry`: "report
  anonymous cluster statistics to master.telemetry.url, use -master.telemetry=false to opt out".
  The implementation agent saw `weed mini` reject `-telemetry` ("flag provided but not defined").
  The chart uses `-master.telemetry=false`. Every other VAL-6 assertion passed in a temporary copy
  with the flag corrected.
- **B3, CodeQL fails the gate on the test harness.** `mise run check` reports
  `rust/hard-coded-cryptographic-value` twice, in `control-plane/tests/blackbox/mod.rs:23-24`
  (`OWNER_PASSWORD`, `APP_PASSWORD`). The config allows only a rule-wide dismissal, which also hides
  the rule in product code. Daniel chose to fix the harness instead (2026-12-03).

A third blocker (B2, the `pre-upgrade` deadlock in `danielboothcloud`) needs no contract change.
Daniel resets the namespace once; the residual risk is in `deferred-work.md`.

## 2. Impact analysis

| Checklist area | Result |
| --- | --- |
| 1 Trigger and evidence | Done: B1 upstream source and the Build log; B3 `evidence/1-2/check-gate.log` |
| 2 Epic impact | N/A: Epic 1 and later epics are unchanged; no story moves |
| 3.1 PRD | N/A: NFR4 (no phone-home) is served by the correct flag; AC-4 ("telemetry off") is unchanged |
| 3.2 Architecture | N/A: no component, pattern or technology change |
| 3.3 UX | N/A |
| 3.4 Other artifacts | Action: three locked test files and one chart test line; CI and the gate unchanged |
| 4 Path forward | Direct adjustment inside Story 1.2. Low effort, low risk. No rollback, no MVP change |

Change class: **semantic**. B1 changes the VAL-6 expected evidence, and the Correct Course rule
counts a change to an oracle or required evidence as semantic. Accepted behaviour does not change.
B3 alone is validation-mechanism-only (no contract text names the harness passwords), but it changes
locked tests, so it needs Test Architect reapproval in the same revision.

Evidence invalidated by r2:

- VAL-6: never passed (stays skipped until r2).
- VAL-2, VAL-3, VAL-4, VAL-9, VAL-12: the shared harness changes, so rerun them. VAL-5 does not use
  the harness, but the whole `check:test-db` run repeats anyway.
- Not affected: VAL-1, VAL-7, VAL-8, VAL-10, VAL-11, VAL-13, VAL-16, VAL-17, VAL-14, VAL-15.

## 3. Recommended approach

Direct adjustment: Revision 2 of STORY-1.2 with the two edits below. Build re-plans (CHECKPOINT 1,
"Approve and stop"), TEA ATDD changes the locked tests and records the r2 approval change, then
Build resumes implementation. The implementation in `zlurskkq` stays; only VAL-6 activation and
reruns follow.

## 4. Detailed change proposals

### P1 (B1): VAL-6 checks the real SeaweedFS telemetry flag

Story: STORY-1.2. Section: Acceptance Contract, Validation Design, VAL-6 "Expected evidence".

```
OLD: ... every `image:` has `@sha256:`; the SeaweedFS container runs with `-telemetry=false`; both PVC templates have the default sizes
NEW: ... every `image:` has `@sha256:`; the SeaweedFS container runs with `-master.telemetry=false`; both PVC templates have the default sizes
```

Section: Acceptance Contract, Decisions (user, 2026-12-03, TEA ATDD), "Chart oracles".

```
OLD: The bundled SeaweedFS runs with `-telemetry=false`, because `weed mini` reports telemetry by default (NFR4).
NEW: The bundled SeaweedFS runs with `-master.telemetry=false`, because `weed mini` reports telemetry by default (NFR4); `weed mini` 4.56 has no `-telemetry` flag.
```

Locked test `mise-tasks/check/chart.test.mjs:182` (TEA):

```
OLD: ....includes('-telemetry=false'), 'SeaweedFS runs with -telemetry=false');
NEW: ....includes('-master.telemetry=false'), 'SeaweedFS runs with -master.telemetry=false');
```

Rationale: the oracle named a flag that `weed mini` rejects, so no correct chart could pass VAL-6.

### P2 (B3): the test harness generates its passwords per run

Contract text: no change (VAL-3 still requires that the captured output does not contain the password).

Locked tests (TEA designs the exact code):

- `control-plane/tests/blackbox/mod.rs`: replace the literal `OWNER_PASSWORD` and `APP_PASSWORD`
  (and, for consistency, `S3_SECRET_ACCESS_KEY`) with values generated at run time, for example
  hex from `std::hash::RandomState`, with no literal part that flows into the password.
- `control-plane/tests/blackbox/database.rs` and `control-plane/tests/migrate.rs`: use the generated
  values instead of the constants.

Rationale: CodeQL stays a hard gate on all code (R12); no dismissal, no `paths-ignore`.
Check: `mise run check:codeql` reports no results, and `mise run check:test-db` passes.

## 5. Implementation handoff

Scope: **minor** (one story, test and oracle wording).

1. Daniel approves this proposal.
2. Daniel runs `/contract-unlock _bmad-output/implementation-artifacts/spec-1-2-install-the-control-plane-with-one-helm-command-durable-stor.md`.
3. Correct Course applies P1 to the contract: Revision 2, Contract Approval back to draft, digest
   cleared, Build status `draft`, Spec Change Log entry. Draft validation must pass.
4. Build (`bmad-build` with the spec path) re-runs CHECKPOINT 1: Daniel chooses "Approve and stop".
5. TEA ATDD (`bmad-testarch-atdd` with the spec path) applies the P1 and P2 test changes, shows
   VAL-6 green against the chart, reruns the database tests, and records the r2 approval change
   with re-locked tests. Then Daniel runs `/contract-lock`.
6. Daniel resets `danielboothcloud` (B2): `okteto destroy --context "$ARMOURY_OKTETO_CONTEXT" --namespace "$ARMOURY_NAMESPACE"`, then `mise run dev`.
7. Build resumes implementation: activates VAL-6, reruns `mise run check` and `mise run e2e` (VAL-14), then goes to review.

Success criteria: approved-phase validation passes for r2; `mise run check` exits 0 with CodeQL clean;
VAL-6 passes; the `mise run e2e` half of VAL-14 is recorded.
