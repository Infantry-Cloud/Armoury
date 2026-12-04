---
title: 'Epic 1 retro cleanup: AI-7 to AI-11'
type: 'chore'
created: '2026-12-04'
status: 'ready-for-dev'
route: 'dispatch'
risk: 'normal'
review_loop_iteration: 0
context:
  - '{project-root}/project-context.md'
  - '{project-root}/_bmad/custom/story-lifecycle.md'
  - '{project-root}/_bmad-output/implementation-artifacts/epic-1-retro-2026-12-04.md'
---

<frozen-after-approval reason="human-owned intent — do not modify unless human renegotiates">

## Intent

**Problem:** The Epic 1 retrospective left five action items (AI-7 to AI-11) that must land before
Story 2.1: CI and dev-loop gaps, stale documents and guards, committed evidence logs, an unused
spec-size target with stale Linear blocks, and code-quality findings without an owner story.

**Approach:** One cleanup change (Daniel, 2026-12-04: "two cleanup changes"; AI-6 is the other).
Each item uses the retro text and the open `deferred-work.md` entries that name it as the owner.

## Boundaries & Constraints

**Always:** Each mechanism change (lob, readiness rules, CI) gets a test row in its existing test
file. Every `okteto` and `kubectl` call passes the explicit context and namespace (AGENTS.md D3).
Close or re-own each `deferred-work.md` entry that this change owns.

**Never:** No AI-6 web fixes. No change to product behaviour except the shadcn variable values.
No edit of generated code. No rewrite of history records (old specs, test reviews, change
proposals) that name the removed evidence files: jj history keeps the files.

**Decisions (Daniel, 2026-12-04):**
- DW-02: close as `accepted`; the `concurrency` group cancels an older run, so no run reports on
  code that it did not test. `ci:e2e` does not change.
- DW-45: a `mise run dev:migrate` task runs `okteto deploy` again, which fires the chart migration
  hook; verify it against the namespace.
- The `epics.md` wording fixes (D1, D2, D4) move to the Correct Course for the rest of AI-5.
- The spec-size target is 4,000 tokens, set in `_bmad/custom/bmad-build.toml`.

</frozen-after-approval>

## Code Map

- `.github/workflows/ci.yml:13-16` -- top-level `concurrency` goes between `permissions` and `jobs`.
- `mise-tasks/check/workflows`, `workflows.test.mjs:28-84` -- actionlint and R13; inline `ci()` fixture.
- `mise-tasks/ci/gate:15` -- counts `cancelled` as failed; a superseded PR run shows red, which is expected.
- `mise-tasks/check/lob` -- `SKIP_DIRS` :12, `GENERATED` :13, R2 regex :45, R8 :66-83 (`:78` lacks `+ sep`), 2 MB skip :86, rule list :2 and :97.
- `mise-tasks/check/lob.test.mjs` -- `DEFECTS` table :20-35; the real-repo run must stay at exit 0.
- `okteto.yaml:36-62`, `mise-tasks/dev`, `.stignore` -- dev command, sync; `web/build` is not synced today.
- `control-plane/src/main.rs:23,71-72` -- `ARMOURY_WEB_ROOT`; `ServeDir` reads from disk per request.
- `mise-tasks/cluster-context.test.mjs:110-121` -- context-flag shim for `dev` and `ci:e2e`.
- `.pi/readiness.rules.json:9-11` (R20), `mise-tasks/check/readiness-rules.test.mjs:23-26`.
- `AGENTS.md` L14, L21-23 layout; L44 unwrap rule; L70-71 stale CodeQL sentence.
- `docs/agent-readiness.md` -- tier table :161, leftover text near :633, R20 row :229, evidence links :133,286,287,493,575,594,602,617.
- `SECURITY.md:17-18` -- "Every change runs `mise run check` ... CodeQL" is wrong.
- `_bmad-output/planning-artifacts/architecture.md:396-475` -- source tree.
- `_bmad-output/planning-artifacts/ux-designs/ux-Armoury-2026-11-06/DESIGN.md` :570 (lime exceptions), :601-618 (shadcn table); `EXPERIENCE.md` :292,298,299,497 (item 13).
- `web/src/lib/theme/theme.css:110-139,143,207-215` -- shadcn mapping and `@theme inline`.
- `_bmad-output/implementation-artifacts/evidence/` (136 files) and `docs/agent-readiness-evidence/*.log` (10 files) -- remove.
- `_bmad/linear/projects/armoury.json`, `_bmad/custom/linear-workflow.md:332-470` -- Reconcile.

## Tasks & Acceptance

**Execution:**
- [ ] `.github/workflows/ci.yml` -- add `concurrency: ci-${{ github.event.pull_request.number || github.ref }}`, `cancel-in-progress` for pull requests only -- DW-07.
- [ ] `deferred-work.md` DW-02 -- set `accepted` with the decision as its Resolution -- DW-02.
- [ ] `mise-tasks/check/lob`, `lob.test.mjs` -- R2 also matches `expect(...)`; R8 path test with a separator; skip only `web/build` and `target`; report a skipped file of 2 MB or more; `GENERATED` adds `control-plane/src/auth/generated/`; new R29 fails on a `*.log` under `_bmad-output/` or `docs/` -- DW-12, DW-39, AI-9.
- [ ] `.pi/readiness.rules.json`, `readiness-rules.test.mjs` -- R20 adds `control-plane/src/auth/generated` -- DW-39.
- [ ] `okteto.yaml`, `.stignore`, `mise-tasks/dev` -- `ARMOURY_WEB_ROOT` points at the synced `web/build`; `dev` builds the web app, then runs `vite build --watch` next to `okteto up`; new `mise-tasks/dev-migrate` (`dev:migrate`) runs `okteto deploy` with the explicit context and namespace -- DW-45.
- [ ] `AGENTS.md` -- layout (`auth/`, `preferences/`, `lib/auth/`, `lib/messages/`, `web/README.md`), generated paths (`operations.json`), generated-code exemption from R2, CodeQL sentence per SD-21 -- DW-03, DW-32.
- [ ] `docs/agent-readiness.md`, `SECURITY.md` -- stale CodeQL rows and text, R20 and R29 rows, evidence links point at jj history -- DW-16.
- [ ] `architecture.md`, `DESIGN.md`, `EXPERIENCE.md` -- source tree; lime logo exception (P1); item 13 confirmed (P2); four shadcn rows (P4).
- [ ] `web/src/lib/theme/theme.css` -- define `--sidebar-accent-foreground`, `--destructive-foreground`, `--chart-4`, `--chart-5` in both themes and `@theme inline` -- DW-44.
- [ ] `deferred-work.md` -- one entry for the D1, D2, D4 `epics.md` wording, owner `retro AI-5` -- AI-8.
- [ ] Remove the evidence files listed in the Code Map -- AI-9.
- [ ] `_bmad/custom/bmad-build.toml` -- a Step 2 register line: the spec-size target is 900 to 4,000 tokens; ask to split only above 4,000 -- AI-10.
- [ ] Linear Reconcile for 1.1, 1.2, 2.12, 3.2, 10.1, after the push -- AI-10.
- [ ] `deferred-work.md` -- DW-57 onward for C3, C4, C5, C6, C8, F5 with owners (C3 2.2, C4 2.9, C5 and C6 next touch, C8 2.1, F5 items 2.11, 2.9, 2.2, 10.3, AI-5); re-own DW-28 to Story 2.1; close the entries above; DW-35 stays open with owner Daniel (helm rule) -- AI-11.

**Deferred-work entries owned:** DW-02, DW-03, DW-07, DW-12, DW-16, DW-28, DW-32, DW-35, DW-39, DW-44, DW-45.

**Acceptance Criteria:**
- AC1: Given a new push to a pull request, when its `ci.yml` run starts, then the older run of that pull request is cancelled; a `develop` push run is never cancelled.
- AC2: Given a lob fixture with `#[expect(clippy::unwrap_used)]`, an agent path dependency without a separator match, a `*.log` under `docs/` or `_bmad-output/`, or a hand edit under `control-plane/src/auth/generated/`, when `check/lob` or the readiness extension runs, then it names the rule and fails.
- AC3: Given `mise run dev`, when a `.svelte` file changes, then `localhost:8080` serves the new build without a manual copy; when `mise run dev:migrate` runs, then the chart migration hook applies a new migration.
- AC4: Given the repository, when `mise run check` runs, then it passes, and no `*.log` file exists under `_bmad-output/` or `docs/`.
- AC5: Given `deferred-work.md`, when this change closes, then each owned entry is resolved, accepted or re-owned, and C3 to C8 and F5 each have an entry with an owner story.
- AC6: Given the Linear helper, when Reconcile ends, then `plan --check` exits 0.

## AC-to-test

| AC | Test | Level | Result |
| --- | --- | --- | --- |
| AC1 | `mise run check:workflows` (actionlint) and a manual read of the next PR run | config | |
| AC2 | `mise-tasks/check/lob.test.mjs` DEFECTS rows R2, R8, R29, GENERATED; `readiness-rules.test.mjs` R20 case | task | |
| AC3 | manual: edit a `.svelte` file during `mise run dev`, fetch the page; run `mise run dev:migrate`, check the migration Job; `cluster-context.test.mjs` case for `dev:migrate` flags | dev env, task | |
| AC4 | `mise run check`; `lob.test.mjs` real-repo run | gate | |
| AC5 | manual read of `deferred-work.md` | doc | |
| AC6 | Linear helper `plan --check` exit 0 | tool | |

## Implementation Notes

## Spec Change Log

- 2026-12-04: Daniel approved the plan ("approve and stop"); status `ready-for-dev`. A new `bmad-build` session implements it.

## Review Triage Log

## Verification

**Commands:**
- `mise run check:lob`, `mise run check:workflows`, `mise run check:test-tasks`, `mise run check:web` -- expected: pass.
- `mise run check` -- expected: pass.
- `rg --files -u -g '*.log' _bmad-output docs` -- expected: no output.

**Manual checks:**
- With `mise run dev` running, change a `.svelte` file and confirm that `localhost:8080` serves it.
