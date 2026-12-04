# Sprint Change Proposal 2026-12-03: lean delivery reset

- Status: approved by Daniel, 2026-12-03 (scope: minor for the product; process reset)
- Trigger: Daniel, 2026-12-03: "development is far too slow ... so much time is spent on tests etc and I have hardly made any actual progress"
- Mode: batch
- Change class: process change. No story contract, PRD, architecture or UX intent changes.
- Decisions by Daniel: lean reset; keep full Linear tracking (activity notes and reconcile); keep the epic plan;
  ATDD before high-risk stories only, without locked tests; Armoury stops the `bmad-customisations` sync.

## 1. Issue summary

After about 4 weeks (2026-11-05 to 2026-12-03), 1 of 79 stories is done and 1 is in review. No
user can see a feature yet: there is no sign-in, no UI, no registry connection and no scan.

| Measure | Value |
| --- | --- |
| Hand-written product code | 1,161 lines of Rust, 39 lines of web code |
| Rust test code | 1,362 lines |
| `mise-tasks/` (gate and CI scripts and their tests) | 3,949 lines |
| BMAD customisation (`_bmad/custom`, `.pi`) | about 11,200 lines |
| Process Markdown (`_bmad`, `_bmad-output`, `docs`) | about 21,000 lines |
| Sprint change proposals | 7 proposals, about 6,000 lines |
| Commits by scope | story-1.1: 32, ar: 19, story-1.2: 12 |
| Contract revisions | Story 1.1: r3, Story 1.2: r2 |

The cause is the per-story lifecycle, not the product plan. Each story goes through Build planning,
TEA ATDD, a sealed jj approval change with a digest, locked tests behind an edit guard,
implementation, TEA test review, code review with a delivery-evidence ledger, Vera RV, CI contract
binding and Linear reconcile. A defect in a locked test forces a new revision and a new approval
cycle. The 2026-12-03 Story 1.2 r2 proposal is an example: a wrong CLI flag in a locked test
needed a full revision.

`project-context.md` already asks for "ONE runnable check" and "the best work is the work never
done". The current process does not follow that rule.

## 2. Impact analysis

| Area | Impact |
| --- | --- |
| Epics and stories | The plan stays the same. Future stories use a lean spec (section 4, P1). |
| Story 1.1 (done) | No change. Its spec stays as history. |
| Story 1.2 (review) | Finish the open code review in the working copy under the lean rules (P7). |
| PRD, architecture, UX | No change. NFRs stay, and the code still enforces them through the gate. |
| Process files | `_bmad/custom/*`, `project-context.md`, `AGENTS.md`, `docs/agent-readiness.md`, `.pi/extensions/` |
| Gate and CI | `mise-tasks/check/*`, `mise-tasks/ci/*`, `.github/workflows/ci.yml` |
| Linear | Kept in full. Contract gates in `linear-workflow.md` change to plan approval and Done (P5). |

## 3. Recommended approach

**Direct adjustment of the process.** Keep the guardrails that catch real defects cheaply. Remove
the guardrails that only protect the process itself.

Keep:

- jj rules, exact pins, LoB rules, clippy denies, no generated-code edits (`readiness-enforce.ts`)
- tests for non-trivial logic, written with the code (not locked)
- ATDD (`bmad-testarch-atdd`) before the code for high-risk stories only, without locked tests (P1)
- `mise run check` as the handoff gate, made fast (P3)
- CI with the cluster tier, CodeQL and e2e, and `ci-gate` on `main`
- one independent code review for each story
- full Linear tracking, with activity notes and reconcile

Remove:

- Acceptance Contracts, VAL design, digests and sealed approval changes
- locked ATDD tests and the contract edit guard
- mandatory TEA steps for every story (ATDD, test review, trace). ATDD stays for high-risk stories;
  test review and trace stay available on request.
- delivery-evidence ledger, delivery provenance and session IDs, VAL IDs in test names
- Vera RV after each review, and the readiness gate before each Build
- `check:contracts`, `ci:contracts`, `ci:junit-contract`, `ci:readiness`, `ci:ruleset` and their tests

Effort: one session to apply. Risk: low to medium. Less mechanical proof exists that each AC has a
test. The code review checks the ACs instead, and the tests and CI still run. Timeline: positive.
The target is one story per session for normal stories.

## 4. Detailed change proposals

### P1 Story lifecycle: replace `_bmad/custom/story-contract.md`

OLD: 544 lines. Seven lifecycle steps, frozen contract block, approval change, locked tests,
delivery evidence, CI results, edit guard.

NEW: a short `_bmad/custom/story-lifecycle.md` (about 40 lines):

1. **Plan** (`bmad-build`): the spec holds Intent, the ACs from `epics.md`, a Code Map and Tasks.
   It has no frozen block and no VAL table. Daniel approves at CHECKPOINT 1. Linear: In Progress.
2. **ATDD, high-risk stories only** (`bmad-testarch-atdd`): a separate agent writes failing acceptance
   tests from the ACs before the code. The tests are not locked: the developer agent corrects a wrong
   test and records the reason in the spec Change Log.
3. **Build**: write the code and tests together. Build runs its review layers on the diff, with an
   Acceptance Auditor layer that checks the ACs. Run `mise run check` and verify with `mise run dev`.
4. **Code review, high-risk stories only** (`bmad-code-review`): a fresh session reviews the story
   against the ACs. For other stories, the Build review layers are the one code review (section 6).
5. **Done**: push the bookmark. Mark the story done when CI `ci-gate` is green.
   Linear: Done, with an activity note (CI run link, review summary).

A story is high risk when it implements authentication, authorisation, cryptographic identity or
signing, or tamper evidence. Known now: 1.3 (bootstrap-admin sign-in), 1.4 (OIDC and roles), 2.1
(evidence ledger), 3.1 (agent mTLS). For any other story, Daniel decides at CHECKPOINT 1.

Changes after approval: edit the spec and add one line to its Change Log. Use Correct Course only
for a change to scope or to a higher-level artifact.

Rationale: the ACs in `epics.md` are already the contract. The extra layers repeat them.

### P2 BMAD customisation (`_bmad/custom/*.toml`)

| File | OLD | NEW |
| --- | --- | --- |
| `bmad-build.toml` | 13.5 KB: readiness gate, TEA check, contract planning, validator runs, approval and provenance | Persistent facts (project-context, jj-vcs, story-lifecycle, linear-workflow), jj stages, Linear steps. Acceptance Auditor layer reads the ACs. |
| `bmad-build-auto.toml` | 7.8 KB of contract rules | The same lean rules. Stop when a decision is needed. |
| `bmad-code-review.toml` | 12.9 KB: rerun validator, residual assurance, evidence ledger, Vera handover | Run `mise run check`, review against the ACs, record the findings in the spec, Linear note. |
| `bmad-agent-dev.toml` | Contract developer rules | Point to `story-lifecycle.md`. |
| `bmad-correct-course.toml` | Contract revision, reapproval, locked tests, edit guard | Remove those entries. Keep Linear Correct Course. |
| `bmad-testarch-atdd.toml` | Contract validation, approval change, locked tests | Write failing tests from the spec ACs for a high-risk story. No lock, no approval change. |
| Other `bmad-testarch-*.toml`, `bmad-tea.toml` | Required in each story | Remove the "required for contracts" rules. Use only on request. |
| Other tomls that load `story-contract.md` | Load the contract standard | Load `story-lifecycle.md`. |
| `instructions/implementation.md` | Approved-implementation procedure | Delete. `story-lifecycle.md` replaces it. |

### P3 Gate and CI

`mise-tasks/check/_default`:

```text
OLD: pins workflows lob secrets rust test-rust web chart test-tasks api test-db test-tasks-cluster codeql contracts
NEW: pins workflows lob secrets rust test-rust web chart api
```

- The cluster steps (`test-db`, `test-tasks-cluster`), `codeql` and `test-tasks` run only in CI.
  You can still run each one with `mise run check:<step>` when a story touches that area.
- `check:fast` stays for iteration but does not run `contracts`.
- `.github/workflows/ci.yml`: remove the `readiness`, `ruleset` and `contracts` jobs. Keep `fast`,
  `cluster`, `codeql`, `e2e` and `ci-gate`. Keep `ci:cluster` running `test-tasks` and the cluster
  steps.
- Delete `check/contracts`, `ci/contracts`, `ci/junit-contract`, `ci/readiness`, `ci/ruleset`,
  their `*.test.mjs` files, and the JUnit artifact uploads that only fed `ci:contracts`.

Rationale: the handoff gate must take minutes, not the 18-minute CI budget. CI is the backstop.

### P4 Pi extensions and scripts

- Delete `.pi/extensions/contract-guard.ts`. Move `patchPaths` and `resolveToolPath` into
  `readiness-enforce.ts`, which imports them now.
- Keep `readiness-enforce.ts` and `.pi/readiness.rules.json` (R1, R20, AGENTS). They are cheap
  and catch real mistakes.
- Delete from `_bmad/custom/scripts/`: `validate_story_contract.py`, `render_stage_guidance.py`,
  `steward_scan.py` and their tests. Keep `jj_wiring.py` and `linear_reconcile.py` with their
  tests, after a usage check.

### P5 Rules and docs

- `project-context.md`: replace "Story contracts" with two lines that point to
  `story-lifecycle.md`. Replace "Guardrail Steward" and "Agent readiness" with one line: "Vera and
  AR run only on request." Remove the matching rows from the load-on-demand table.
- `AGENTS.md`: "`mise run check` is the handoff gate (fast, no cluster). CI runs the cluster tier,
  CodeQL and e2e." Remove the reference to `docs/agent-readiness.md` decisions as the gate design.
- `docs/agent-readiness.md`: add `SD-18: Lean delivery reset (2026-12-03)` with the decision and
  this proposal as source. Mark the "Contract CI Wiring" section superseded. Do not rewrite the
  history.
- `_bmad/custom/linear-workflow.md` and `docs/linear-integration.md`: replace "approved contract"
  and "delivered-phase validation" gates with "plan approved at CHECKPOINT 1" and "review done and
  CI green". Keep activity notes and reconcile.
- `_bmad/custom/agent-readiness-workflow.md` and `project-guidance.md`: keep, but load only when
  Daniel asks for AR.
- Sync: `_bmad/custom/`, `project-context.md` and `contract-guard.ts` came from the shared
  `bmad-customisations` repository. Armoury stops running `sync.sh`, because a sync restores the
  removed files. Record this in `docs/linear-integration.md` and `AGENTS.md`.

### P6 Planning documents

- `epics.md`, PRD, architecture, UX: no change.
- `sprint-status.yaml`: no change to the order. Story 1.2 moves to `done` after P7.

### P7 Story 1.2 close-out

The working copy holds the open code-review fixes (spec, chart, `blob`, `migrate`, `grants.rs`).

1. Finish the review fixes and run `mise run check` (new lean gate).
2. Push the bookmark and wait for a green `ci-gate`.
3. Record the review result in the spec. Do not fill the Delivery Evidence ledger or run Vera RV.
4. Mark Story 1.2 done in `sprint-status.yaml` and in Linear, with an activity note.

## 5. Implementation handoff

- Scope: **minor** for the product (no backlog change). The process files change a lot, but one
  developer session can apply the change.
- Owner: Developer agent (this session), then Daniel reviews the diff.
- Order:
  1. Apply P4 and P3 as one jj change (guard, scripts, gate, CI).
  2. Apply P1, P2 and P5 as one jj change (lifecycle, overrides, rules and docs). Run `mise run check`.
  3. Apply P7.
  4. Run Linear Correct Course: add a note to Story 1.2 and to the Epic 1 issue about the new
     lifecycle. No ticket is cancelled or renumbered.
- Success criteria:
  - `mise run check` passes, and it finishes without the cluster, CodeQL and contracts steps.
  - CI `ci-gate` is green with the reduced job list.
  - `rg -l story-contract _bmad/custom .pi AGENTS.md project-context.md` returns no live reference.
  - Story 1.3 (bootstrap-admin sign-in, high risk) goes from plan through ATDD to Done without a
    contract revision. Story 1.5 (not high risk) goes from plan to Done in one session.

## 6. Changes made during implementation

- **One review.** Stock `bmad-build` already reviews the diff with three context-free reviewers.
  A mandatory `bmad-code-review` after it is a second review of the same diff (Story 1.2 had both,
  plus a TEA test review). The Build review layers are now the one review for a normal story.
  High-risk stories also get `bmad-code-review` in a fresh session.
- **Scripts.** The usage check found no user of `jj_wiring.py` or `install_linear.py` (both serve
  `sync.sh`), so they are deleted. `linear_reconcile.py` and its tests stay.
- **Vera.** Her skill ran `steward_scan.py` at activation. The scan and the HC, RV and BG menu
  items are removed. AR, FA and SK stay, on request.
- **Test comments.** The line "ATDD red phase: locked at contract approval" is removed from 20 test
  files, because the tests are ordinary code now.
- **Ruleset copy.** `.github/rulesets/main.json` stays as a copy of the GitHub `main` ruleset. No
  job compares them now.
- **CodeQL (2026-12-04, Daniel).** CodeQL took 16.5 of the 18 CI minutes. It now runs on pushes to
  `develop` and `main` only, in `codeql.yml`, outside `ci-gate`. `ci:cluster` no longer repeats the
  fast tier. `ci:publish` waits for CodeQL. See SD-19 in `docs/agent-readiness.md`.
- **BMAD loop (2026-12-04, Daniel).** `.pi/extensions/bmad-flow/` is a fork of `pi-bmad-flow` 0.1.6.
  `/bmad-loop` runs each stage of the story lifecycle in a new Pi session: Code Review and the Build
  review layers on `anthropic/claude-fable-5-2`, all other stages on `anthropic/claude-opus-5-5`.
  `.pi-recipe` loads it and no longer lists the removed `contract-guard.ts`.
- **Push rules (2026-12-04, Daniel).** The agent pushes `develop` one time at the close of each
  story, without a question, and not during a story. `main` moves only at the end of an epic (last
  story done, `ci-gate` and `codeql` green), and only Daniel moves it. The rules are in
  `_bmad/custom/jj-vcs.md` ("Pushing"); the loop extension only points to them.
