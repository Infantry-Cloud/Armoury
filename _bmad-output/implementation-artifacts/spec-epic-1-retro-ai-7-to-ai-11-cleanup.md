---
title: 'Epic 1 retro cleanup: AI-7 to AI-11'
type: 'chore'
created: '2026-12-04'
status: 'done'
baseline_commit: '115ba803ffc64ed843e03b1ea090c21b51776c60'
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
- [x] `.github/workflows/ci.yml` -- add `concurrency: ci-${{ github.event.pull_request.number || github.ref }}`, `cancel-in-progress` for pull requests only -- DW-07.
- [x] `deferred-work.md` DW-02 -- set `accepted` with the decision as its Resolution -- DW-02.
- [x] `mise-tasks/check/lob`, `lob.test.mjs` -- R2 also matches `expect(...)`; R8 path test with a separator; skip only `web/build` and `target`; report a skipped file of 2 MB or more; `GENERATED` adds `control-plane/src/auth/generated/`; new R29 fails on a `*.log` under `_bmad-output/` or `docs/` -- DW-12, DW-39, AI-9.
- [x] `.pi/readiness.rules.json`, `readiness-rules.test.mjs` -- R20 adds `control-plane/src/auth/generated` -- DW-39.
- [x] `okteto.yaml`, `.stignore`, `mise-tasks/dev` -- `ARMOURY_WEB_ROOT` points at the synced `web/build`; `dev` builds the web app, then runs `vite build --watch` next to `okteto up`; new `mise-tasks/dev-migrate` (`dev:migrate`) runs `okteto deploy` with the explicit context and namespace -- DW-45.
- [x] `AGENTS.md` -- layout (`auth/`, `preferences/`, `lib/auth/`, `lib/messages/`, `web/README.md`), generated paths (`operations.json`), generated-code exemption from R2, CodeQL sentence per SD-21 -- DW-03, DW-32.
- [x] `docs/agent-readiness.md`, `SECURITY.md` -- stale CodeQL rows and text, R20 and R29 rows, evidence links point at jj history -- DW-16.
- [x] `architecture.md`, `DESIGN.md`, `EXPERIENCE.md` -- source tree; lime logo exception (P1); item 13 confirmed (P2); four shadcn rows (P4).
- [x] `web/src/lib/theme/theme.css` -- define `--sidebar-accent-foreground`, `--destructive-foreground`, `--chart-4`, `--chart-5` in both themes and `@theme inline` -- DW-44.
- [x] `deferred-work.md` -- one entry for the D1, D2, D4 `epics.md` wording, owner `retro AI-5` -- AI-8.
- [x] Remove the evidence files listed in the Code Map -- AI-9.
- [x] `_bmad/custom/bmad-build.toml` -- a Step 2 register line: the spec-size target is 900 to 4,000 tokens; ask to split only above 4,000 -- AI-10.
- [x] Linear Reconcile for 1.1, 1.2, 2.12, 3.2, 10.1, after the push -- AI-10.
- [x] `deferred-work.md` -- DW-57 onward for C3, C4, C5, C6, C8, F5 with owners (C3 2.2, C4 2.9, C5 and C6 next touch, C8 2.1, F5 items 2.11, 2.9, 2.2, 10.3, AI-5); re-own DW-28 to Story 2.1; close the entries above; DW-35 stays open with owner Daniel (helm rule) -- AI-11.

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
| AC1 | `mise run check:workflows` (actionlint) and a manual read of the next PR run | config | pass: `check:workflows`; `workflows.test.mjs` allowed form "concurrency that cancels older pull request runs". `develop` push run 47412106935 on `3eb1dfa5` completed, not cancelled, `ci-gate` green. PR cancel read: pending, owned by DW-70 |
| AC2 | `mise-tasks/check/lob.test.mjs` DEFECTS rows R2, R8, R29, GENERATED; `readiness-rules.test.mjs` R20 case | task | pass: DEFECTS `R2 expect`, `R6 in a product build folder`, `R29 docs`, `R29 _bmad-output`, `R29 upper case`; R8 excluded-crate path row; ALLOWED `GENERATED auth policy code`, `web/build output`, `R8 sibling crate named control-plane-*`; 2 MB warning test; R20 `auth/generated/operations.json` refused. The new rows fail against the baseline `check/lob` |
| AC3 | manual: edit a `.svelte` file during `mise run dev`, fetch the page; run `mise run dev:migrate`, check the migration Job; `cluster-context.test.mjs` case for `dev:migrate` flags | dev env, task | `cluster-context.test.mjs` `dev` case: build before `okteto up` and the watcher (each mutant fails); `dev:migrate` case pass (fails without `--namespace`); `mise run dev:migrate` ran the migrate Job (Complete, "migration finished", version 3). `.svelte` check pass: after a restart of `mise run dev` the pod logs `web_root: /usr/src/armoury/web/build`; a marker in `sign-in/+page.svelte` reached the served `nodes/15.*.js` in under 40 s, and the revert removed it, with no copy. No new migration exists to apply; the hook ran on each deploy (Job Complete, version 3) |
| AC4 | `mise run check`; `lob.test.mjs` real-repo run | gate | pass after the review patches: `mise run check` "all steps passed"; `check:test-tasks` 59 pass; `mise run e2e` 40 passed on `localhost:8080`; `rg --files -u -g '*.log' _bmad-output docs` empty |
| AC5 | manual read of `deferred-work.md` | doc | done: owned entries resolved, accepted or re-owned; DW-57 to DW-67 added |
| AC6 | Linear helper `plan --check` exit 0 | tool | pass: after the push, the 5 managed blocks (INF-23, INF-24, INF-42, INF-45, INF-87) were refreshed, `baseline --write` recorded 168 items, and `plan --check` exits 0. Six Story 1.1 task blocks (`restore-block`, t1, t3, t4, t7, t9, t10) are parked by Daniel |

## Implementation Notes

- `ci.yml` group is `ci-${{ github.event.pull_request.number || github.run_id }}`, not `|| github.ref`: with one group per ref, a third `develop` push would cancel the pending second run, against AC1.
- `vite build --watch` rebuilds forever: SvelteKit rewrites `.svelte-kit/generated` on each build (17 builds in 57 s with no edit). `web` `build:watch` runs `vite build` under `node --watch-path=src --watch-path=static` instead (one build per change, measured).
- `dev:migrate` lives at `mise-tasks/dev/migrate`, so `mise-tasks/dev` moved to `mise-tasks/dev/_default` (a file and a folder cannot share the name `dev`).
- `dev:migrate` also recreates the `okteto up` dev Pod; `cargo watch` rebuilds and `/readyz` answered 200 after it.
- Shadcn roles (P4): `--destructive-foreground` canvas, `--chart-4` sage, `--chart-5` text-3, `--sidebar-accent-foreground` on-ink; no severity, lime or data-quality hue.
- F5 owners: palette role-blind 2.11 (DW-62), lime count on the palette 2.9 (DW-63), envelope copy 2.2 (DW-64), `airGapped` with OIDC 10.3 (DW-65), OIDC error codes AI-5 (DW-66); the query cache item stays with AI-6 (DW-48).

## Spec Change Log

- 2026-12-04: Daniel approved the plan ("approve and stop"); status `ready-for-dev`. A new `bmad-build` session implements it.
- 2026-12-04: Implemented; deviations from the Code Map (group key, watcher, task path) in Implementation Notes, each to meet AC1 or AC3.
- 2026-12-04: Dev env: restarted the detached `mise run dev` (it ran the old `okteto.yaml`); exercised the `.svelte` rebuild on `localhost:8080` (AC3 row) and read the `armoury-migrate` Job log.
- 2026-12-04: Review patches 1-12 (Review Triage Log); DW-68 to DW-70 deferred. After the patches: `mise run check` all steps passed, `check:test-tasks` 59 pass, `mise run e2e` 40 passed against `localhost:8080` (`/readyz` 200).
- 2026-12-04: Closed: `develop` pushed at `3eb1dfa57bdc`; CI run 47412106935 `ci-gate` green (fast, cluster, codeql, e2e). Linear Reconcile done (AC6); Daniel parked the six Story 1.1 task `restore-block` items. Sprint status AI-7 to AI-11 `done`.

## Review Triage Log

Review layers on `anthropic/claude-fable-5-2` (blind, edge case, verification gap, acceptance). No `intent_gap` or `bad_spec`. The implementation subagent could not be re-engaged, so Build applied the patches.

| # | Finding (layers) | Verdict | Route | Evidence and action |
| --- | --- | --- | --- | --- |
| 1 | `dev` fails without `web/node_modules` (B, E, A) | medium | patch | `set -e` before `okteto up`; added the `mise-tasks/e2e` guard |
| 2 | Killing `dev` orphans `okteto up` after `exec` was removed (E) | medium | patch | Reproduced with `sleep` children; `okteto up` now runs as a waited child, `TERM`/`HUP`/`INT` stop both |
| 3 | No test sees the web build or watcher in `dev` (B, V, A) | medium | patch | `cluster-context.test.mjs` asserts build before `okteto up` and the watcher; both mutants fail |
| 4 | Watcher misses `svelte.config.js`, `vite.config.ts` (B, E) | low | patch | Added both `--watch-path`s; a file path triggers a rerun (measured) |
| 5 | R8 path branch has no failing fixture (A) | medium | patch | Added an excluded-crate row; the path branch is redundant (`cargo metadata --no-deps` lists path packages), so its mutant survives |
| 6 | R29 misses `RUN.LOG` (B, E) | low | patch | Case-insensitive match and a DEFECTS row; mutant fails |
| 7 | Evidence pointer names mutable `115ba803`, misses `_bmad-output` evidence (B, E, A) | low | patch | Cites `7f9f3aa4910a` (`develop@origin`), both folders; DW-22 notes the jj history |
| 8 | `.agent-profile.yml` maps the folder `mise-tasks/dev` (B, E, V, A) | low | patch | Now `mise-tasks/dev/_default` |
| 9 | DW-59, DW-60 lack an owner (B, E, A) | medium | patch | Owner lists the paths (ledger allows a path) |
| 10 | `SECURITY.md` says `mise run check` runs before a push (B) | low | patch | `mise-tasks/push` runs the fast tier; text names `check:fast` |
| 11 | `--chart-4` sage is 1.97:1 on canvas (B) | low | patch | Computed 1.97 / 1.82; DESIGN.md "Markers below 3:1" now lists it, as for `slate-dot` |
| 12 | DW-45 resolved without a new migration; `dev:migrate` restarts the Pod (B, A) | low | patch | DW-45 Resolution says what was seen; task description names the Pod restart |
| 13 | No check fails if `ci.yml` `concurrency` changes (V, A, B) | medium | defer | New `check/workflows` rule is a mechanism change for Daniel: DW-68 |
| 14 | R2 one-line match, `clippy::restriction`; R8 direct dependencies only (B, E) | low | defer | Pre-existing rest of DW-12: DW-69 |
| 15 | Cancelled PR run may leave the `pr-<n>` deploy running (E, B) | maybe-false | defer | Medium if true; settle on the first superseded PR run: DW-70 |
| 16 | Spec-size line missing in `bmad-build-auto.toml` (B) | false | reject | `bmad-flow` router starts `/skill:bmad-build`, not Build Auto |
| 17 | L13, L19 rows still `active` (B) | false | reject | The Status note (SD-18) marks the `contracts` and `readiness` loops as history |
| 18 | `check:web` races the watcher (E) | low | reject | Needs a source edit during `check:web`; a guard adds a lock |
| 19 | `web/build` empty during a rebuild (E) | low | reject | Seconds per rebuild; atomic rename adds complexity |
| 20 | `okteto up` alone serves no UI (E) | low | reject | `AGENTS.md` and `okteto.yaml` name `mise run dev` |
| 21 | R2 false positive on `.expect("clippy::unwrap_used")`; rotated `.log.1` (E, B) | low | reject | Unlikely; fixes add patterns |
| 22 | Other SKIP_DIRS names stay skipped (E) | low | reject | Tool folders, not product names |
| 23 | Spec text says `github.ref`, `vite build --watch`, `dev-migrate` (E, A) | low | reject | Fix edits this spec; Implementation Notes record the deviations |
| 24 | DW-02 Resolution misses the merge-ref difference (B) | low | reject | Daniel's decision text |
| 25 | AC1 PR read, AC6 pending (A) | n/a | close stage | Done after the push |

## Verification

**Commands:**
- `mise run check:lob`, `mise run check:workflows`, `mise run check:test-tasks`, `mise run check:web` -- expected: pass.
- `mise run check` -- expected: pass.
- `rg --files -u -g '*.log' _bmad-output docs` -- expected: no output.

**Manual checks:**
- With `mise run dev` running, change a `.svelte` file and confirm that `localhost:8080` serves it.
