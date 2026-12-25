# Story lifecycle

The lean lifecycle for every Armoury story. It replaced the Acceptance Contract standard on
2026-12-03 (`_bmad-output/planning-artifacts/sprint-change-proposal-2026-12-03-lean-reset.md`).

The acceptance criteria (ACs) in `epics.md` are the source of truth. The Build spec
(`spec-<story_key>.md`) copies them and adds a plan. A spec has no Acceptance Contract, no VAL
table, no digest, no approval change and no locked tests.

Portfolio owns the status of each story. `portfolio-tracker.md` "A story, step by step" names the MCP
call for each step below.

## Steps

1. **Plan** (`bmad-build`, steps 1 and 2). Build writes the stock spec: intent, ACs, code map and
   tasks, an `## AC-to-test` table (one row per AC: the planned test, its level, the result) and
   the open deferred items for the story ("Deferred work"). Daniel approves the plan in Portfolio at
   CHECKPOINT 1.
2. **ATDD, high-risk stories only** (`bmad-testarch-atdd`). A separate session writes failing
   acceptance tests from the ACs before the code, then Build resumes with the spec path.
3. **Build** (`bmad-build`, steps 3 to 5). Write the code and its tests together. Build runs its
   review layers on the diff, including the Acceptance Auditor, which also checks the `AC-to-test`
   table, and fixes the findings. Then run `mise run check` and verify the behaviour against
   `mise run dev`. Record the gate result and submit the story for review in Portfolio.
4. **Code review, high-risk stories only** (`bmad-code-review`). A fresh session reviews the full
   story range against the ACs. Fix the findings and run `mise run check` again.
5. **TEA test review, high-risk stories only** (`bmad-testarch-test-review`). A fresh session checks
   that each test can fail and that the `AC-to-test` table is true. It records `test_review` in the
   spec; on `changes-requested`, Build fixes the tests and the test review runs again.
6. **Done.** A high-risk story runs `mise run check:codeql` and fixes each result first. Push
   `develop` with `jj push --bookmark develop`, one time and without a question
   (`jj-vcs.md` "Pushing"). Do not push during the earlier steps. When the CI `ci-gate` job (CodeQL
   included) is green for that commit, record it and close the story in Portfolio, then run `export`.
   Then run `mise run clean`: it keeps only the latest build on the disk.

For a story that is not high risk, the Build review layers are the story's one code review.
Daniel can ask for `bmad-code-review`, `bmad-testarch-test-review` or `bmad-testarch-trace` on any
story.

## Deferred work

Deferred work, bugs and retro actions are items in Portfolio. Follow `portfolio-tracker.md` "Items":
list the open items at the plan, search before you add one, and leave no open item on a closed story.
A high or medium item never stays without an owner (a story, a file or Daniel). At the epic end, the trace report lists the
open items of the epic.

`_bmad-output/implementation-artifacts/deferred-work.md` was the ledger until 2026-12-24. It is read-only
history; its open entries are in Portfolio with their `DW-<n>` number.

## Unattended loop

When `.pi/extensions/bmad-flow/flow.json` has `"unattended": true`, the loop runs without Daniel
until the end of the epic. Each kickoff message then says "Unattended run". This is Daniel's
standing approval (2026-12-04), so in that session:

- At every checkpoint, menu, HALT or question, take the recommended option. If no option is marked,
  take the option that the workflow lists first. Plan approval at CHECKPOINT 1 is included: send the
  plan with `ask_daniel` (kind `approval`). The extension approves it at once in Portfolio as the actor
  `bmad-loop`, so the history shows that Daniel did not read it. An agent never calls the web API itself.
- Do not ask Daniel and do not wait. Record each such decision in the spec Change Log as
  `Unattended: <decision>`, and also with `record_decision` when later work depends on it.
- A `decision-needed` review finding takes the recommended fix; if it has none, add it to Portfolio as
  a deferred item.
- Send a real blocker, for example a missing credential, with `ask_daniel` (kind `blocker`), and do all
  work that does not need the answer.
- The rule never allows a skipped check, a weaker test, a push of `main`, or `done` on a red result.
  It never allows a status override or the closure of an epic.
  When a stage cannot finish without breaking a check, stop the stage and report the blocker.

The extension blocks `ask_user_question` and Portfolio questions in the loop session, sends up to `maxNudgesPerStage`
continue messages to a stage that waits, and stops after the epic end (`stopAtEpicEnd: true`, Daniel,
2026-12-25). Daniel starts the next epic with `/bmad-loop`. When the disk has less than `cleanBelowGiB` free,
it runs `mise run clean` and continues. It stops only when less than `stopBelowGiB` is free after the cleanup.

## Epic end

When the last story of an epic is `done`, the epic end runs one time (in the loop: the `trace`
stage, on the review model):

1. The loop writes `_bmad-output/implementation-artifacts/epic-<n>-unattended-decisions.md`: every
   `Unattended:` decision in the specs of the epic, for Daniel (retro DD-2).
   `/bmad-decisions <n>` writes it again at any time.
2. `bmad-testarch-trace` maps each AC of the epic to its tests and CI result and writes PASS,
   CONCERNS or FAIL to `_bmad-output/test-artifacts/traceability/epic-<n>-trace.md`, with a
   "For Daniel" section from the decision report and from the decisions and open items of the epic in
   Portfolio.
3. Push `develop` one more time, wait for a green `ci-gate` (CodeQL included), then write the commands
   that move `main` and tag that commit under "For Daniel" (`jj-vcs.md` "Epic end"). On FAIL or a red
   `ci-gate`, write no commands and report the reason.
4. The report has `epic_end: 'pending'` in its frontmatter from the first write. Set `'complete'` last,
   after the green `ci-gate`: the loop then stops, also after a FAIL.

Only Daniel moves `main` and pushes the tag, and only at an epic end. He also closes the epic in
Portfolio. The retrospective is optional and does not block `main`.

## High-risk stories

A story is high risk when it implements authentication, authorisation, cryptographic identity or
signing, or tamper evidence. Known now: 1.3 (bootstrap-admin sign-in), 1.4 (OIDC and roles), 2.1
(evidence ledger), 3.1 (agent mTLS), 4.11 (signed ledger checkpoints); `.pi/extensions/bmad-flow/flow.json`
lists them for the loop.
For any other story that the rule can cover, ask Daniel at CHECKPOINT 1 and record the answer in
the spec frontmatter (`risk: 'high'`).

## The BMAD loop (Pi)

`/bmad-loop` runs these steps one after the other, each in a new Pi session
(`.pi/extensions/bmad-flow/README.md`). It reads the sprint status and the spec frontmatter:

| Frontmatter field | Written by | Values |
| --- | --- | --- |
| `status` | Build | `draft`, `ready-for-dev`, `in-progress`, `in-review`, `done` |
| `risk` | Build, at the plan | `high`, `normal` |
| `code_review` | Code Review | `passed`, `changes-requested` |
| `test_review` | TEA test review | `passed`, `changes-requested` |

Code Review, `bmad-review`, every `bmad-testarch-*` workflow (ATDD included) and the Build review
layers run on `anthropic/claude-fable-5-2`. All other work runs on `anthropic/claude-opus-5-6`. The loop waits when the agent asks a question, for example the plan
approval. `/bmad-stop` stops it. Each step also works without the loop.

## Tests

- Follow `project-context.md`: one runnable check for each piece of non-trivial logic, at the
  cheapest level that can fail. Do not write a test for a trivial line.
- Tests are ordinary code. Correct a wrong test, including an ATDD test, and record the reason in
  the spec Change Log. Never delete or weaken a test only to make it pass.
- Do not add VAL IDs, test-name conventions or evidence files for a story.

## Changes after plan approval

- A change inside the story's ACs or plan: edit the spec and add one line to its Change Log.
- A change to scope, to the ACs in `epics.md`, or to the PRD, architecture or UX: run
  `bmad-correct-course` first. The higher-level artifact changes before the story does.

## Gate and CI

- `mise run check` is the handoff gate. It needs the Okteto context for its `api` step only.
- CI (`ci.yml`) runs `ci:fast`, `ci:cluster`, `ci:codeql` and `ci:e2e`; `ci-gate` needs all four
  (retro DD-4, SD-21). No story is `done` on a red CodeQL result. Run `mise run check:<step>`
  yourself when a story changes that area, for example `check:test-db`; a high-risk story runs
  `mise run check:codeql` before its push.
- **`develop` must pass every job.** `cluster` and `e2e` run only after a push to `develop`, on our own
  runners (SD-23). A pull request skips them and can still have a green `ci-gate`, so that run does not prove
  a story. Before you close one, check that both have the result `success`, not `skipped`, for its commit on
  `develop`. On the workstation, `check:api`, `check:test-db`, `check:test-tasks-cluster` and
  `ci:e2e` give the same checks without a push; `ci:cluster` itself works only on the runners.
- A red check is a defect to fix. Never skip a step or weaken a check to finish a story.

## Dev environment

The `mise run dev` deployment (Okteto, `localhost:8080`) is where agents observe a change. A green
gate does not show that the running system behaves as the ACs say.

- Build, ATDD, Code Review, `bmad-review`, the TEA test review and the close stage all use it.
  Each one exercises the changed flows there (API calls, the UI, `mise run e2e`) and records what
  it saw in the spec Change Log or the review findings.
- Before you trust a result, confirm that the deployment serves your patch. `cargo watch` rebuilds
  Rust code, and `mise run dev` rebuilds `web/build`, which the container serves. A new migration
  needs `mise run dev:migrate` (retro AI-7).
- The close stage runs `mise run e2e` against the deployment on the final patch, before the push.
- When `localhost:8080/readyz` does not answer 200, stop the stage and report it. Never mark a
  dev-environment check as passed when it did not run.

## Specs written before 2026-12-03

The Story 1.1 and 1.2 specs keep their Acceptance Contract, Contract Approval and Delivery
Evidence sections as history. Nothing validates them. Their tests are ordinary tests now.
